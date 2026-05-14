# Deployment

PantryPulse is designed to run as a self-hosted Docker Compose stack. The initial deployment target is a single host with PostgreSQL, backend API, and frontend reverse proxy.

## Production Checklist

- Set a long random `JWT_SECRET`.
- Set a base64-encoded 32-byte `DATA_ENCRYPTION_KEY` and back it up securely.
- Replace the default PostgreSQL password.
- Set `APP_MODE=production`.
- Keep `FEDERATION_ENABLED=false` unless federation is explicitly configured.
- Put the frontend behind a TLS reverse proxy.
- Back up the PostgreSQL volume.
- Keep `.env` out of source control.
- Keep `AI_ASSIST_ENABLED=false` unless an approved local or custom provider is configured.

Generate the data encryption key with:

```sh
openssl rand -base64 32
```

Losing `DATA_ENCRYPTION_KEY` makes encrypted user data unrecoverable.

## Start

```sh
cp .env.example .env
docker compose up --build -d
```

The frontend listens on port `3000`, and the backend listens on port `8080`.

## Reverse Proxy

Terminate TLS at your proxy and forward traffic to `frontend:80` or host port `3000`. The frontend container proxies `/api/*` to the backend service.

## Raspberry Pi Notes

The Dockerfiles use standard Debian/Alpine base images that support multi-architecture builds. For production Pi deployments, build on the target device or use Docker Buildx for the correct architecture.

## Backups

The `postgres_data` volume contains application data. A basic backup can be created with:

```sh
docker compose exec postgres pg_dump -U pantrypulse pantrypulse > pantrypulse.sql
```

Restore into a clean database with:

```sh
cat pantrypulse.sql | docker compose exec -T postgres psql -U pantrypulse pantrypulse
```
