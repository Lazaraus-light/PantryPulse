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

## Automated Docker Deployment

Use the deployment scripts when you want the host to check/install Docker deployment prerequisites, prepare `.env`, build images, and start the Compose stack in one pass.

On macOS or Linux:

```sh
chmod +x scripts/deploy-docker.sh
./scripts/deploy-docker.sh --yes
```

On Windows PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\deploy-docker.ps1 -Yes
```

If the project is not already present next to the script, provide a GitHub URL and a target directory. The scripts clone the repository when missing and run `git pull --ff-only` for an existing checkout unless `--no-pull` or `-NoPull` is used.

macOS/Linux clone-and-deploy example:

```sh
./scripts/deploy-docker.sh \
  --repo-url https://github.com/OWNER/PantryPulse.git \
  --project-dir "$HOME/PantryPulse" \
  --branch main \
  --host pantrypulse.example.com \
  --yes
```

Windows clone-and-deploy example:

```powershell
.\scripts\deploy-docker.cmd `
  -RepoUrl https://github.com/OWNER/PantryPulse.git `
  -ProjectDir "$env:USERPROFILE\PantryPulse" `
  -Branch main `
  -HostName pantrypulse.example.com `
  -Yes
```

The scripts check for Git and Docker Compose. On macOS they use Homebrew and Docker Desktop; on Linux they use the system package manager plus Docker's official installer when Docker is missing; on Windows they use `winget` or Chocolatey and Docker Desktop. Docker Desktop may still require a manual first launch, license acceptance, WSL setup, or reboot before the deployment can complete.

When `.env` does not exist, the scripts copy `.env.example`, generate local production secrets, keep registration invite-only, and set `NGINX_SERVER_NAME` from `--host` or `-HostName`. Existing `.env` files are reused and secrets are not rotated.

## Env And Compose Helper

Use [scripts/create-env-and-compose.sh](scripts/create-env-and-compose.sh) when Docker is already installed and the repository is already checked out. This helper is separate from the full deployment scripts: it does not install dependencies, clone from GitHub, or run `git pull`.

```sh
./scripts/create-env-and-compose.sh
```

Set the public host while creating or updating `.env`:

```sh
./scripts/create-env-and-compose.sh --host pantrypulse.example.com
```

The helper copies `.env.example` when `.env` is missing, replaces default placeholder secrets with generated values, keeps invite-only registration defaults, runs `docker compose up --build -d`, and checks the local backend/frontend health endpoints. Existing non-placeholder secrets are preserved.

## Docker Compose Deployment

```sh
cp .env.example .env
openssl rand -base64 32
openssl rand -hex 32
```

Edit `.env` before starting:

- Set `APP_MODE=production`.
- Set `JWT_SECRET` to a long random value.
- Set `DATA_ENCRYPTION_KEY` to the `openssl rand -base64 32` output.
- Replace the PostgreSQL password.
- Set `NGINX_SERVER_NAME` and `NGINX_HTTPS_REDIRECT_PORT` for the public host.
- Keep `ALLOW_PUBLIC_REGISTRATION=false` and `REGISTRATION_MODE=first_user_then_invite` for invite-only beta.
- Set `CORS_ALLOWED_ORIGINS` only when a separate browser origin must call the API directly. Same-origin nginx proxy deployments can leave it empty.

Build and start:

```sh
docker compose build
docker compose up --build -d
docker compose ps
```

Check health:

```sh
curl -k https://127.0.0.1:3443/api/health/live
curl -k https://127.0.0.1:3443/
```

Open the app at `https://localhost:3443`. Docker Desktop may show the port as `3443` without the scheme; if it opens `http://localhost:3443`, switch it to `https://localhost:3443`.

View logs:

```sh
docker compose logs -f backend
docker compose logs -f frontend
docker compose logs -f postgres
```

Stop the stack:

```sh
docker compose down
```

The frontend listens on HTTPS port `3443`; HTTP port `3000` redirects to HTTPS. In Docker Compose, the backend listens on the internal service port `8080` and is reached through the frontend `/api` proxy rather than a host port binding.

## k3s Deployment

k3s manifests live in [deploy/k3s](deploy/k3s/README.md). The manifest expects prebuilt backend and frontend images, creates a PostgreSQL `StatefulSet` with a PVC, runs backend/frontend deployments, and exposes the frontend through a Traefik-compatible `Ingress`.

For an existing k3s/Kubernetes cluster with backend/frontend images already built and pushed or imported, use the env-and-apply helper:

```sh
./scripts/create-env-and-k3s.sh \
  --host pantrypulse.example.com \
  --backend-image ghcr.io/your-org/pantrypulse-backend:beta \
  --frontend-image ghcr.io/your-org/pantrypulse-frontend:beta
```

For a single-node k3s install with locally imported images:

```sh
./scripts/create-env-and-k3s.sh \
  --host pantrypulse.local \
  --backend-image pantrypulse-backend:beta \
  --frontend-image pantrypulse-frontend:beta
```

The helper creates or updates `.env.k3s`, generates missing production secrets, keeps invite-only registration defaults, renders [deploy/k3s/pantrypulse.yaml](deploy/k3s/pantrypulse.yaml), applies it with `kubectl`, waits for rollout, and lists pods/services/ingress. It does not install k3s/kubectl and does not build or push images.

Build and push images to a registry:

```sh
docker build -t ghcr.io/your-org/pantrypulse-backend:beta backend
docker build --build-arg VITE_API_BASE_URL=/api -t ghcr.io/your-org/pantrypulse-frontend:beta frontend
docker push ghcr.io/your-org/pantrypulse-backend:beta
docker push ghcr.io/your-org/pantrypulse-frontend:beta
```

For a single-node k3s install without a registry, import images into k3s instead:

```sh
docker build -t pantrypulse-backend:beta backend
docker build --build-arg VITE_API_BASE_URL=/api -t pantrypulse-frontend:beta frontend
docker save pantrypulse-backend:beta -o /tmp/pantrypulse-backend.tar
docker save pantrypulse-frontend:beta -o /tmp/pantrypulse-frontend.tar
sudo k3s ctr images import /tmp/pantrypulse-backend.tar
sudo k3s ctr images import /tmp/pantrypulse-frontend.tar
```

Edit [deploy/k3s/pantrypulse.yaml](deploy/k3s/pantrypulse.yaml):

- Replace backend and frontend image names.
- Replace all values in `pantrypulse-secrets`.
- Replace `pantrypulse.example.com`.
- Replace `pantrypulse-tls` if your TLS secret has a different name.
- Keep backend replicas at `1` while `RUN_MIGRATIONS=true`.

Create TLS secret if you are not using cert-manager:

```sh
kubectl create namespace pantrypulse
kubectl -n pantrypulse create secret tls pantrypulse-tls \
  --cert=/path/to/fullchain.pem \
  --key=/path/to/privkey.pem
```

Deploy and wait for rollout:

```sh
kubectl apply -f deploy/k3s/pantrypulse.yaml
kubectl -n pantrypulse rollout status statefulset/postgres
kubectl -n pantrypulse rollout status deployment/backend
kubectl -n pantrypulse rollout status deployment/frontend
kubectl -n pantrypulse get pods,svc,ingress
```

Check health:

```sh
kubectl -n pantrypulse port-forward svc/backend 8080:8080
curl http://127.0.0.1:8080/api/health/live
```

For local frontend testing without DNS:

```sh
kubectl -n pantrypulse port-forward svc/frontend 8088:80
```

Then open `http://127.0.0.1:8088`.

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

## Backups

The `postgres_data` volume contains application data. A basic backup can be created with:

```sh
docker compose exec postgres pg_dump -U pantrypulse pantrypulse > pantrypulse.sql
```

Restore into a clean database with:

```sh
cat pantrypulse.sql | docker compose exec -T postgres psql -U pantrypulse pantrypulse
```
