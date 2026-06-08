# Docker

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Deployment](DEPLOYMENT.md), [Security](SECURITY.md), [Architecture](ARCHITECTURE.md).

## Compose Services

- `postgres`: PostgreSQL 16 with persistent volume `postgres_data`
- `backend`: Rust/Axum API, SQLx migrations, OpenAPI JSON
- `frontend`: HTTPS Nginx-served React build with HTTP redirect and `/api` proxy

## Environment

The root `.env` file controls the stack. Start from `.env.example`.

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
- `NGINX_HTTPS_REDIRECT_PORT`

The Compose default `DATA_ENCRYPTION_KEY` is development-only. Production mode rejects it; generate a real key with `openssl rand -base64 32` and keep it backed up outside the repository.

Compose defaults registration to `REGISTRATION_MODE=first_user_then_invite` and `ALLOW_PUBLIC_REGISTRATION=false`. The first active account can bootstrap without an invite and becomes admin; later registrations become normal users and require invitation codes from Settings > Profile.

The backend container is not published directly on the host in Compose. Access the API through the frontend proxy at `https://localhost:3443/api`; containers still reach the backend internally at `backend:8080`.

## Build

For a cross-platform script that installs/checks host prerequisites, prepares `.env`, builds images, and starts the stack, see [Automated Docker Deployment](DEPLOYMENT.md#automated-docker-deployment).

For an already prepared host and checkout, [scripts/create-env-and-compose.sh](scripts/create-env-and-compose.sh) creates/populates `.env` and runs Docker Compose without dependency installation or Git operations.

Manual build:

The backend image uses `rust:bookworm` for compatibility with current Rust dependency editions.

```sh
docker compose build
```

## Run

```sh
docker compose up
```

The frontend is available at `https://localhost:3443`; `http://localhost:3000` redirects to HTTPS. The image includes a self-signed localhost certificate for development. Mount a real certificate at `/etc/nginx/certs/fullchain.pem` and `/etc/nginx/certs/privkey.pem` for production.

For k3s/Kubernetes, use the same backend and frontend images but apply the manifests in [deploy/k3s](deploy/k3s/README.md). The k3s manifest mounts a Kubernetes-specific nginx template so TLS can terminate at Traefik without the Compose HTTPS redirect.

## Logs

```sh
docker compose logs -f backend
docker compose logs -f frontend
docker compose logs -f postgres
```
