# Docker

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Deployment](DEPLOYMENT.md), [Security](SECURITY.md), [Architecture](ARCHITECTURE.md).

## Compose Services

- `postgres`: PostgreSQL 16 with persistent volume `postgres_data`
- `backend`: Rust/Axum API, SQLx migrations, OpenAPI JSON
- `frontend`: HTTP Nginx-served React build with local `/api` fallback proxy and Traefik labels for public HTTPS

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
- `LOCAL_FRONTEND_BIND`
- `LOCAL_FRONTEND_PORT`
- `NGINX_SERVER_NAME`
- `TRAEFIK_HOST`
- `TRAEFIK_CERTRESOLVER`

The Compose default `DATA_ENCRYPTION_KEY` is development-only. Production mode rejects it; generate a real key with `openssl rand -base64 32` and keep it backed up outside the repository.

Compose defaults registration to `REGISTRATION_MODE=first_user_then_invite` and `ALLOW_PUBLIC_REGISTRATION=false`. The first active account can bootstrap without an invite and becomes admin; later registrations become normal users and require invitation codes from Settings > Profile.

The backend container is not published directly on the host in Compose. Access the API through the frontend proxy at `http://localhost:3000/api`; containers still reach the backend internally at `backend:8080`.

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

The frontend is available locally at `http://localhost:3000`. For public HTTPS, attach Traefik to the external Docker network named `traefik`; Compose labels route `https://$TRAEFIK_HOST/api` to the backend container on port `8080` and all other `https://$TRAEFIK_HOST` traffic to the frontend container on port `80`.

For k3s/Kubernetes, use the same backend and frontend images but apply the manifests in [deploy/k3s](deploy/k3s/README.md). TLS terminates at Traefik and forwards plain HTTP to the backend and frontend services.

## Logs

```sh
docker compose logs -f backend
docker compose logs -f frontend
docker compose logs -f postgres
```
