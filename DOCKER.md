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
- `backend`: Rust/Axum API, SQLx migrations, and OpenAPI JSON. Secrets come from the environment first, then from `pantrypulse_secrets`. The volume `pantrypulse_erasures` records which accounts were deleted, so a restored backup can't bring them back.
- `frontend`: Nginx-served React build with the `/api` proxy. It serves HTTPS with the self-signed certificate when one is mounted (`PANTRYPULSE_TLS=auto`) and redirects HTTP to HTTPS. With `PANTRYPULSE_TLS=off` (Traefik, k3s) it serves plain HTTP only.

The certificate key is kept when the certificate is renewed, so the public key pin (`/.well-known/pantrypulse-tls-pin`, also printed in `docker compose logs init`) stays stable for the Android app.

## Health Data Removal

When a user withdraws consent to health data processing, their health data is deleted 48 hours later by the backend, which checks every 15 minutes. To run the removal immediately for every user whose 48 hours have passed:

```sh
docker compose exec backend pantrypulse-entrypoint pantrypulse-backend purge-health-data
```

## Deleted Accounts

Deleting an account makes its data unreadable at once. Every 30 days, the backend deletes the unreadable rows that are left. To do that now, for accounts deleted more than 48 hours ago:

```sh
docker compose exec backend pantrypulse-entrypoint pantrypulse-backend purge-erased-users
```

See [Account Deletion](SECURITY.md#account-deletion).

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
- `DATA_ENCRYPTION_KEY_PREVIOUS` (only when [replacing the key](#replacing-the-encryption-key))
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

The `DATA_ENCRYPTION_KEY` in `.env.example` is a public placeholder. Compose replaces it with a generated key in the `pantrypulse_secrets` volume; outside Compose, production mode rejects it. To manage the key yourself, generate one with `openssl rand -base64 32` and keep it backed up outside the repository.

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
| Set up before 19 June 2026 without a `.env` file, or with the placeholder `DATA_ENCRYPTION_KEY` | It used a public key that does not protect the data. `init` generates a new one into the `pantrypulse_secrets` volume and the backend moves the data to it. Back up that volume from now on. |

HTTPS now requires TLS 1.3. Android 10, iOS 12.2 and browsers from 2020 or later support it. The certificate key stays the same, so phones that are already connected keep working. The web app no longer sends health data over plain HTTP, so with `PANTRYPULSE_TLS=off` it needs a proxy with HTTPS in front.

The first start after upgrading from a version without per-user keys re-encrypts all stored data before the server answers. This takes seconds for a household (about half a minute for 200,000 records) and needs no configuration. If it is interrupted, it continues at the next start. If `DATA_ENCRYPTION_KEY` doesn't match the data, the backend stops with an error and changes nothing.

Get the new `docker-compose.yml` as well, not only the new images. Without its `pantrypulse_erasures` volume the server works, but restoring an old backup can bring deleted accounts back. The backend log warns about this.

Older versions can't read the upgraded data. To go back, restore the backup you made before upgrading.

Users who already have health data are asked for consent before they can see it again. Nothing is deleted while they decide.

Servers set up without a `.env` file before 19 June 2026 were at `http://localhost:3000`. The current defaults are ports 80 and 443 on every network interface. To keep the old address, put this in `.env` before you upgrade:

```sh
PANTRYPULSE_BIND=127.0.0.1
PANTRYPULSE_HTTP_PORT=3000
PANTRYPULSE_HTTPS_PORT=3443
```

### Replacing the encryption key

`DATA_ENCRYPTION_KEY` protects the keys that encrypt the data, so it can be replaced without re-encrypting everything:

1. Back up the database and the current key, in different places. The key is in `.env`, or in the `pantrypulse_secrets` volume: `docker compose exec backend cat /secrets/pantrypulse.env`.
2. In `.env`, set `DATA_ENCRYPTION_KEY_PREVIOUS` to the current key and `DATA_ENCRYPTION_KEY` to a new one from `openssl rand -base64 32`.
3. Run `docker compose up -d`. The backend log says "stored keys now use the new DATA_ENCRYPTION_KEY".
4. Remove `DATA_ENCRYPTION_KEY_PREVIOUS` from `.env`. Keep `DATA_ENCRYPTION_KEY` there.

Backups from before the change still need the old key.

For k3s/Kubernetes, use the same backend and frontend images but apply the manifests in [deploy/k3s](deploy/k3s/README.md). TLS terminates at Traefik and forwards plain HTTP to the backend and frontend services.

## Logs

```sh
docker compose logs -f backend
docker compose logs -f frontend
docker compose logs -f postgres
```
