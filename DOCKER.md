# Docker

## Compose Services

- `postgres`: PostgreSQL 16 with persistent volume `postgres_data`
- `backend`: Rust/Axum API, SQLx migrations, OpenAPI JSON
- `frontend`: Nginx-served React build with `/api` proxy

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
- `OCR_ENABLED`
- `AI_ASSIST_ENABLED`
- `AI_PROVIDER_MODE`
- `AI_PROVIDER_ENDPOINT`

The Compose default `DATA_ENCRYPTION_KEY` is development-only. Production mode rejects it; generate a real key with `openssl rand -base64 32` and keep it backed up outside the repository.

## Build

The backend image uses `rust:1.88-bookworm` for compatibility with current Rust dependency editions.

```sh
docker compose build
```

## Run

```sh
docker compose up
```

## Logs

```sh
docker compose logs -f backend
docker compose logs -f frontend
docker compose logs -f postgres
```
