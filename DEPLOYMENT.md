# Deployment

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Docker](DOCKER.md), [Security](SECURITY.md), [Architecture](ARCHITECTURE.md), [API](API.md).

PantryPulse is designed to run as a self-hosted Docker Compose stack. A k3s/Kubernetes manifest is also available for homelab or small-cluster deployments with PostgreSQL, backend API, frontend reverse proxy, and Traefik ingress.

## Production Checklist

- Set a long random `JWT_SECRET`.
- Set a base64-encoded 32-byte `DATA_ENCRYPTION_KEY` and back it up securely.
- Replace the default PostgreSQL password.
- Set `APP_MODE=production`.
- Keep `FEDERATION_ENABLED=false` unless federation is explicitly configured.
- Terminate public TLS at Traefik and route to the frontend service over HTTP port `80`.
- Confirm the external Docker network or k3s ingress class used by Traefik exists before deploying.
- Back up the PostgreSQL volume.
- Keep `.env` out of source control.
- Keep `AI_ASSIST_ENABLED=false` unless an approved local or custom provider is configured.
- Set `RECIPE_PROVIDERS_ENABLED=false` if the deployment should not call external recipe APIs. Use `THEMEALDB_API_KEY=1` only for development/testing; use a provider key for public deployments.

Generate the data encryption key with:

```sh
openssl rand -base64 32
```

Losing `DATA_ENCRYPTION_KEY` makes encrypted user data unrecoverable. To replace it, see [Replacing the encryption key](DOCKER.md#replacing-the-encryption-key).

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

When `.env` does not exist, the scripts copy `.env.example`, generate local production secrets, keep registration invite-only, and set `NGINX_SERVER_NAME`/`TRAEFIK_HOST` from `--host` or `-HostName`. Existing `.env` files are reused and secrets are not rotated.

## Env And Compose Helper

Use [scripts/create-env-and-compose.sh](scripts/create-env-and-compose.sh) when Docker is already installed and the repository is already checked out. This helper is separate from the full deployment scripts: it does not install dependencies, clone from GitHub, or run `git pull`.

```sh
./scripts/create-env-and-compose.sh
```

Set the public host while creating or updating `.env`:

```sh
./scripts/create-env-and-compose.sh --host pantrypulse.gramzon.no
```

The helper copies `.env.example` when the env file is missing, replaces default placeholder secrets with generated values, keeps invite-only registration defaults, runs `docker compose up --build -d`, and checks the local backend/frontend health endpoints. Existing non-placeholder secrets are preserved. Use `--env-only` when you only want to create or update the env file.

## Docker Compose Deployment

Create a production env file without starting containers:

```sh
scripts/create-env-and-compose.sh \
  --env-file .env.production \
  --host pantrypulse.gramzon.no \
  --env-only
```

Review `.env.production` before starting:

- Confirm `APP_MODE=production`.
- Confirm `JWT_SECRET` is a long random value.
- Confirm `DATA_ENCRYPTION_KEY` is a base64-encoded 32-byte key.
- Confirm the PostgreSQL password is not the default.
- Confirm `NGINX_SERVER_NAME` and `TRAEFIK_HOST` are `pantrypulse.gramzon.no`.
- Keep `PANTRYPULSE_BIND=127.0.0.1`, `PANTRYPULSE_HTTP_PORT=3000` and `PANTRYPULSE_HTTPS_PORT=3443` for local-only host access. The older names `LOCAL_FRONTEND_BIND` and `LOCAL_FRONTEND_PORT` still work.
- Confirm `COMPOSE_FILE` names the variant you want. The helper sets it to the Traefik variant when you pass `--host`, and otherwise to the build-from-source variant.
- Set `TRAEFIK_CERTRESOLVER=letsencrypt` unless your Traefik instance uses a different resolver name.
- Keep `ALLOW_PUBLIC_REGISTRATION=false` and `REGISTRATION_MODE=first_user_then_invite` for invite-only beta.
- Set `CORS_ALLOWED_ORIGINS` only when a separate browser origin must call the API directly. Same-origin Traefik deployments can leave it empty.

Build and start:

```sh
docker network create traefik 2>/dev/null || true
docker compose --env-file .env.production build
docker compose --env-file .env.production up --build -d
docker compose --env-file .env.production ps
```

Check health:

```sh
curl http://127.0.0.1:3000/api/health/live
curl http://127.0.0.1:3000/
```

Open the local app at `http://localhost:3000`. Public access should be through Traefik at `https://$TRAEFIK_HOST`.

## GitHub Repository Secrets

The public mirror at `github.com/lazaraus-light/PantryPulse` can deploy without a local `.env` file in the repository checkout. GitHub Actions reads repository secrets, writes a runtime env file on the target host outside the repo, pulls the public GitHub mirror, and runs the deployment there.

Secrets page:

```text
https://github.com/lazaraus-light/PantryPulse/settings/secrets/actions
```

Required GitHub Actions secrets:

- `DEPLOY_HOST`: production host or IP reachable over SSH.
- `DEPLOY_USER`: SSH user on the production host.
- `DEPLOY_SSH_KEY`: private SSH key authorized for `DEPLOY_USER`.
- `POSTGRES_PASSWORD`
- `JWT_SECRET`
- `DATA_ENCRYPTION_KEY`
- `ALTCHA_HMAC_SECRET`
- `ALTCHA_HMAC_KEY_SECRET`

Optional GitHub Actions secrets:

- `DEPLOY_PORT`: SSH port. Defaults to `22`.
- `DEPLOY_PATH`: target base directory. Defaults to `/opt/pantrypulse`.
- `DEPLOY_KNOWN_HOSTS`: pinned SSH known_hosts entry for the production host. If unset, the workflow falls back to `ssh-keyscan`.
- `THEMEALDB_API_KEY`
- `AI_PROVIDER_ENDPOINT`

Optional GitHub Actions repository variables can be set at `https://github.com/lazaraus-light/PantryPulse/settings/variables/actions`:

- `TRAEFIK_HOST`: defaults to `pantrypulse.gramzon.no`.
- `TRAEFIK_CERTRESOLVER`: defaults to `letsencrypt`.
- `POSTGRES_DB`: defaults to `pantrypulse`.
- `POSTGRES_USER`: defaults to `pantrypulse`.
- `ALLOW_PUBLIC_REGISTRATION`: defaults to `false`.
- `REGISTRATION_MODE`: defaults to `first_user_then_invite`.
- `CORS_ALLOWED_ORIGINS`: defaults to empty.

The Compose workflow lives at [.github/workflows/deploy-compose.yml](.github/workflows/deploy-compose.yml). It runs on pushes to `main` in the GitHub mirror and can also be started manually from GitHub Actions. On the server it uses:

```text
/opt/pantrypulse/source    # public GitHub mirror checkout
/opt/pantrypulse/runtime   # generated env files, outside the repo
```

The k3s workflow lives at [.github/workflows/deploy-k3s.yml](.github/workflows/deploy-k3s.yml) and is manual-only. It builds backend/frontend images on the target host, imports them into k3s, then applies the rendered manifest. The deploy user must be able to run Docker and `k3s ctr`/`k3s kubectl`, or have passwordless `sudo` for those k3s commands.

To set secrets from a local env file as a one-time migration, authenticate GitHub CLI and run:

```sh
gh auth login -h github.com

scripts/sync-github-secrets.sh \
  --repo lazaraus-light/PantryPulse \
  --env-file .env.production
```

If you do not want any local env file, add the required secrets manually on the GitHub secrets page instead.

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

The frontend listens on HTTP port `80` inside the container and is published on `PANTRYPULSE_BIND` and `PANTRYPULSE_HTTP_PORT`; the setup scripts use `127.0.0.1:3000`. In Docker Compose, the backend listens on the internal service port `8080` and is not bound to a host port. Production Traefik routes `https://$TRAEFIK_HOST/api` directly to the backend and all other `https://$TRAEFIK_HOST` traffic to the frontend over the external Docker network named `traefik`.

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
- Replace `letsencrypt` if your Traefik cert resolver has a different name.
- Keep backend replicas at `1` while `RUN_MIGRATIONS=true`.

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

The frontend nginx container serves HTTP only. Traefik should own public TLS, certificate renewal, and HTTPS entrypoints.

For Docker Compose, the backend and frontend services include labels equivalent to:

```sh
NGINX_SERVER_NAME=pantrypulse.example.com
TRAEFIK_HOST=pantrypulse.example.com
TRAEFIK_CERTRESOLVER=letsencrypt
```

Traefik must be attached to an external Docker network named `traefik`. The Compose labels pin `traefik.docker.network=traefik`, route `websecure` `/api` traffic for `TRAEFIK_HOST` to backend port `8080`, and route the remaining host traffic to frontend port `80`. The frontend container keeps a local `/api` fallback proxy so `http://localhost:3000` works without a local Traefik instance.

### Post-quantum key exchange and TLS 1.3

Current Traefik versions use post-quantum key exchange without any settings (tested: 3.7, 3.5 and 2.11.66). Versions 3.0 and 3.3 don't support it, so update those.

Traefik still allows TLS 1.2, which has no post-quantum key exchange. To require TLS 1.3 for PantryPulse:

1. Copy [deploy/traefik/pantrypulse-tls.yml](deploy/traefik/pantrypulse-tls.yml) into the directory of Traefik's file provider (`--providers.file.directory`).
2. Set `TRAEFIK_TLS_OPTIONS=pantrypulse@file` in `.env` and run `docker compose up -d`.

Keep this order. With options that Traefik doesn't know, the site is unreachable. To undo it, set `TRAEFIK_TLS_OPTIONS=default`.

For k3s, see [TLS](deploy/k3s/README.md#tls).

## Raspberry Pi Notes

The Dockerfiles use standard Debian/Alpine base images that support multi-architecture builds. For production Pi deployments, build on the target device or use Docker Buildx for the correct architecture.

## Backups

Run the backup script in the directory with `docker-compose.yml`, for example every night from cron:

```sh
scripts/backup.sh
```

If you only downloaded `docker-compose.yml`, download `backup.sh` and `restore.sh` from the same release into that folder and run them with `sh backup.sh`. On Windows, run them in WSL. They write to and read from `backups/`:

| File | Contents | Kept |
| --- | --- | --- |
| `pantrypulse-*-data.sql.gz` | The database, without the keys of users and households | Until you delete it |
| `pantrypulse-*-keys.txt` | Those keys, protected with `DATA_ENCRYPTION_KEY` | 30 days, then the script deletes it |
| `erased-users` | Which accounts were deleted, as one-way hashes | Always |

Also back up `DATA_ENCRYPTION_KEY`, but not in the same place. Without it, no backup can be read. It is in `.env`, or in the `pantrypulse_secrets` volume: `docker compose exec backend cat /secrets/pantrypulse.env`.

### Deleted accounts in backups

Deleting an account deletes its key, and a backup is readable only with the key. Key files are therefore kept for 30 days at most. You can keep data files as long as you like: an old data file can be restored with a newer key file, and accounts deleted in between stay unreadable.

These copies contain the keys too. Keep them for 30 days at most:

- copies of the key files, for example in off-site storage
- a plain `pg_dump`, a copy of the `postgres_data` volume, and disk or VM snapshots
- archived PostgreSQL write-ahead logs (WAL). PantryPulse doesn't turn archiving on. The database also keeps recent WAL in its own volume, where a deleted key can remain until PostgreSQL reuses the file.

Backups from versions without a key per user (before December 2026) can be read in full with `DATA_ENCRYPTION_KEY`. Delete them within 30 days after upgrading.

### Restore

```sh
scripts/restore.sh backups/pantrypulse-20261216T020000Z-data.sql.gz
```

This replaces all data on the server. It uses the newest key file in the same directory; to use another one, add it as the second argument. The script also accepts a plain `pg_dump` file. If the restore fails, the database stays as it was.

Accounts deleted after the backup was made are erased again before the server accepts logins. The server knows them from the `pantrypulse_erasures` volume and from `erased-users` in the backup directory. To restore on a new computer, first start PantryPulse there with the old `DATA_ENCRYPTION_KEY`, and copy the whole backup directory.

If you restore the database in another way, restart the backend afterwards. Only then are deleted accounts erased again at once; otherwise it can take an hour.
