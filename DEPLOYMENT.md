# Deployment

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Docker](DOCKER.md), [Security](SECURITY.md), [Architecture](ARCHITECTURE.md), [API](API.md).

PantryPulse is designed to run as a self-hosted Docker Compose stack. A k3s/Kubernetes manifest is also available for homelab or small-cluster deployments with PostgreSQL, backend API, frontend reverse proxy, and Traefik ingress.

## Production Checklist

- Set a long random `JWT_SECRET`.
- Set a base64-encoded 32-byte `DATA_ENCRYPTION_KEY` and back it up securely.
- Replace the default PostgreSQL password.
- Set `APP_MODE=production`.
- Keep `FEDERATION_ENABLED=false` unless federation is explicitly configured.
- Use TLS for the frontend, either with the built-in nginx HTTPS listener or an external TLS reverse proxy.
- Replace the frontend container's local self-signed fallback certificate with a real certificate.
- Back up the PostgreSQL volume.
- Keep `.env` out of source control.
- Keep `AI_ASSIST_ENABLED=false` unless an approved local or custom provider is configured.
- Set `RECIPE_PROVIDERS_ENABLED=false` if the deployment should not call external recipe APIs. Use `THEMEALDB_API_KEY=1` only for development/testing; use a provider key for public deployments.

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

The frontend listens on HTTPS port `3443`; HTTP port `3000` redirects to HTTPS. The backend listens on port `8080`.

## TLS And Reverse Proxy

The frontend nginx image generates a self-signed localhost certificate for local testing. For production, mount a real certificate over:

```text
/etc/nginx/certs/fullchain.pem
/etc/nginx/certs/privkey.pem
```

Set these environment values for public deployments:

```sh
NGINX_SERVER_NAME=pantrypulse.example.com
NGINX_HTTPS_REDIRECT_PORT=443
```

If you terminate TLS at an external reverse proxy instead, forward HTTPS traffic to `frontend:443` or host port `3443`. The frontend container proxies `/api/*` to the backend service.

## Raspberry Pi Notes

The Dockerfiles use standard Debian/Alpine base images that support multi-architecture builds. For production Pi deployments, build on the target device or use Docker Buildx for the correct architecture.

## k3s

k3s manifests live in [deploy/k3s](deploy/k3s/README.md). The manifest expects prebuilt backend and frontend images, creates a PostgreSQL `StatefulSet` with a PVC, runs backend/frontend deployments, and exposes the frontend through a Traefik-compatible `Ingress`.

Before applying it, replace image names, hostnames, TLS secret names, and all secret values. Keep the backend at one replica unless migrations are moved to a separate Job or disabled after rollout.

## Backups

The `postgres_data` volume contains application data. A basic backup can be created with:

```sh
docker compose exec postgres pg_dump -U pantrypulse pantrypulse > pantrypulse.sql
```

Restore into a clean database with:

```sh
cat pantrypulse.sql | docker compose exec -T postgres psql -U pantrypulse pantrypulse
```
