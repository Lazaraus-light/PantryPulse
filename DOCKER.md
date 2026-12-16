# Docker

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Deployment](DEPLOYMENT.md), [Security](SECURITY.md), [Architecture](ARCHITECTURE.md).

## Compose Files

| File | Use |
| --- | --- |
| `docker-compose.yml` | Self-hosted stack. Pulls release images from GHCR, generates secrets and a self-signed certificate on first start, and serves HTTPS on ports 80/443. |
| `docker-compose.build.yml` | Override that builds images from this checkout: `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`. |
| `docker-compose.traefik.yml` | Override for the public deployment: builds from the Git repository, requires secrets from the env file, adds Traefik labels, and serves plain HTTP behind Traefik. Used by [scripts/remote-deploy-compose.sh](scripts/remote-deploy-compose.sh). |

## Compose Services

- `init`: one-shot setup that runs before every start. It generates missing secrets into the `pantrypulse_secrets` volume and a self-signed TLS certificate into `pantrypulse_tls`, and it never replaces existing values. It refuses to start if the database exists but `DATA_ENCRYPTION_KEY` or `POSTGRES_PASSWORD` is missing.
- `postgres`: PostgreSQL 16 with persistent volume `postgres_data`.
- `backend`: Rust/Axum API, SQLx migrations, and OpenAPI JSON. Secrets come from the environment first, then from `pantrypulse_secrets`.
- `frontend`: Nginx-served React build with the `/api` proxy. It serves HTTPS with the self-signed certificate when one is mounted (`PANTRYPULSE_TLS=auto`) and redirects HTTP to HTTPS. With `PANTRYPULSE_TLS=off` (Traefik, k3s) it serves plain HTTP only.

The certificate key is kept when the certificate is renewed, so the public key pin (`/.well-known/pantrypulse-tls-pin`, also printed in `docker compose logs init`) stays stable for the Android app.

## Health Data Removal

When a user withdraws consent to health data processing, their health data is deleted 48 hours later by the backend, which checks every 15 minutes. To run the removal immediately for every user whose 48 hours have passed:

```sh
docker compose exec backend pantrypulse-entrypoint pantrypulse-backend purge-health-data
```

## Self-Hosted Options

The self-hosted stack needs no `.env`. Optional values in a `.env` next to `docker-compose.yml`:

- `PANTRYPULSE_VERSION`: release to run (default `latest`)
- `PANTRYPULSE_HTTP_PORT`, `PANTRYPULSE_HTTPS_PORT`, `PANTRYPULSE_BIND`: published ports and bind address (defaults `80`, `443`, `0.0.0.0`)
- `PANTRYPULSE_TLS_HOSTNAMES`: extra comma-separated hostnames or IPs for the certificate
- `PANTRYPULSE_TLS`: `auto` (default) or `off`
- Any secret below. A secret set here is used instead of the generated one.

## Environment

For the Traefik deployment and other manual setups, an env file controls the stack. Start from `.env.example`.

Important values:

- `APP_MODE`
- `DATABASE_URL`
- `JWT_SECRET`
- `DATA_ENCRYPTION_KEY`
- `FEDERATION_ENABLED`
- `ALLOW_PUBLIC_REGISTRATION`
- `REGISTRATION_MODE`
- `HEALTH_CONNECT_ENABLED`
- `SAMSUNG_HEALTH_ENABLED`
- `APPLE_HEALTH_ENABLED`
- `GARMIN_ENABLED`
- `OCR_ENABLED`
- `AI_ASSIST_ENABLED`
- `RECIPE_PROVIDERS_ENABLED`
- `THEMEALDB_API_KEY`
- `AUTH_RATE_LIMIT_WINDOW_SECONDS`
- `AUTH_REGISTER_RATE_LIMIT_ATTEMPTS`
- `AUTH_LOGIN_RATE_LIMIT_ATTEMPTS`
- `AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS`
- `AUTH_INVITATION_RATE_LIMIT_ATTEMPTS`
- `BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS`
- `OCR_DRAFT_RATE_LIMIT_ATTEMPTS`
- `AI_DRAFT_RATE_LIMIT_ATTEMPTS`
- `EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS`
- `HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS`
- `HEALTH_SYNC_RATE_LIMIT_ATTEMPTS`
- `ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS`
- `ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS`
- `JWT_EXPIRATION_SECONDS`
- `CORS_ALLOWED_ORIGINS`
- `MAX_REQUEST_BODY_BYTES`
- `AI_PROVIDER_MODE`
- `AI_PROVIDER_ENDPOINT`
- `NGINX_SERVER_NAME`
- `TRAEFIK_HOST`
- `TRAEFIK_CERTRESOLVER`

The Compose default `DATA_ENCRYPTION_KEY` is development-only. Production mode rejects it; generate a real key with `openssl rand -base64 32` and keep it backed up outside the repository.

Compose defaults registration to `REGISTRATION_MODE=first_user_then_invite` and `ALLOW_PUBLIC_REGISTRATION=false`. The first active account can bootstrap without an invite and becomes admin; later registrations become normal users and require invitation codes from Settings > Profile.

The backend container is not published directly on the host in Compose. Access the API through the frontend proxy at `/api`; containers still reach the backend internally at `backend:8080`.

## Build

Release images for amd64 and arm64 are published to GHCR by [.github/workflows/release.yml](.github/workflows/release.yml) when a `v*` tag is pushed to the GitHub mirror. The release also attaches a `docker-compose.yml` pinned to that version. The first time, set the `pantrypulse-backend` and `pantrypulse-frontend` packages to public in GitHub package settings so people can pull them without logging in.

To build from a checkout (the backend builds on `rust:1-trixie` and runs on `debian:trixie-slim`):

```sh
docker compose -f docker-compose.yml -f docker-compose.build.yml build
```

## Run

```sh
docker compose up -d
```

For public HTTPS behind Traefik, attach Traefik to the external Docker network named `traefik` and add `-f docker-compose.traefik.yml`. Its labels route `https://$TRAEFIK_HOST/api` to the backend container on port `8080` and all other `https://$TRAEFIK_HOST` traffic to the frontend container on port `80`. Publish the frontend on localhost only (`PANTRYPULSE_BIND=127.0.0.1 PANTRYPULSE_HTTP_PORT=3000 PANTRYPULSE_HTTPS_PORT=3443`) so it doesn't clash with Traefik.

The setup scripts ([scripts/deploy-docker.sh](scripts/deploy-docker.sh), [scripts/create-env-and-compose.sh](scripts/create-env-and-compose.sh) and the Windows variants) prepare a `.env` and save the compose variant in it as `COMPOSE_FILE`: Traefik when you give a host name, otherwise build from source. Plain `docker compose` commands then use the same variant.

## Upgrading

Back up the database and its encryption key first (see [Backups](DEPLOYMENT.md#backups)). Then get the new version and start it the way you did before. Database changes are applied automatically at startup, and accounts and data are kept.

| Your server | What happens |
| --- | --- |
| Set up with a `.env` file | It keeps its secrets, ports and bind address. The old names `LOCAL_FRONTEND_BIND` and `LOCAL_FRONTEND_PORT` still work. HTTPS is added on port 3443. |
| Behind Traefik | Run the setup script you used before. Traefik support moved to `docker-compose.traefik.yml`, and the script adds it to `.env` as `COMPOSE_FILE`. If you don't use the scripts, for example in Portainer, add `COMPOSE_FILE=docker-compose.yml:docker-compose.traefik.yml` yourself. |
| Set up before 19 June 2026 without a `.env` file | Startup stops with "DATA_ENCRYPTION_KEY is missing" and the data is left untouched. Follow the steps below. |

Users who already have health data are asked for consent before they can see it again. Nothing is deleted while they decide.

### Servers set up without a `.env` file

Versions before 19 June 2026 used built-in values when no `.env` file existed. To open that data, create `.env` next to `docker-compose.yml` with those values:

```sh
APP_MODE=local
POSTGRES_PASSWORD=pantrypulse
DATA_ENCRYPTION_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
PANTRYPULSE_BIND=127.0.0.1
PANTRYPULSE_HTTP_PORT=3000
PANTRYPULSE_HTTPS_PORT=3443
```

This key is public, so it does not protect the data. Use this only to get back in: export each account under Settings > Data, then import the exports into a new installation with generated secrets.

For k3s/Kubernetes, use the same backend and frontend images but apply the manifests in [deploy/k3s](deploy/k3s/README.md). TLS terminates at Traefik and forwards plain HTTP to the backend and frontend services.

## Logs

```sh
docker compose logs -f backend
docker compose logs -f frontend
docker compose logs -f postgres
```
