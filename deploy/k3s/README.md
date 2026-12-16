# PantryPulse k3s Deployment

This directory contains a single k3s-friendly manifest for running PantryPulse with:

- PostgreSQL 16 as a `StatefulSet` with one persistent volume claim
- Rust backend as a one-replica `Deployment`
- React/nginx frontend as a one-replica `Deployment`
- Traefik-compatible `Ingress`
- Kubernetes `Secret` and `ConfigMap` objects for runtime configuration

The manifest does not build images. Build and push the backend/frontend images first, or import them into the k3s node image store for a single-node homelab.

## Files

- [pantrypulse.yaml](pantrypulse.yaml) - namespace, secrets, config, Postgres, backend, frontend, services, and ingress.

## Env And Deploy Helper

Use [scripts/create-env-and-k3s.sh](../../scripts/create-env-and-k3s.sh) when the backend and frontend images are already available to the cluster. The helper creates or updates `.env.k3s`, generates missing production secrets, keeps invite-only registration defaults, renders this manifest with the configured host/images/Traefik cert resolver, applies it with `kubectl`, waits for rollout, and lists the resulting resources.

Registry image example:

```sh
./scripts/create-env-and-k3s.sh \
  --host pantrypulse.example.com \
  --backend-image ghcr.io/your-org/pantrypulse-backend:beta \
  --frontend-image ghcr.io/your-org/pantrypulse-frontend:beta
```

Single-node imported-image example:

```sh
./scripts/create-env-and-k3s.sh \
  --host pantrypulse.local \
  --backend-image pantrypulse-backend:beta \
  --frontend-image pantrypulse-frontend:beta
```

The helper does not install k3s/kubectl and does not build or push images. Use `--render-only /path/to/pantrypulse-rendered.yaml` to inspect the rendered manifest without applying it.

## Required Edits

Before applying the manifest, edit [pantrypulse.yaml](pantrypulse.yaml):

- Replace `ghcr.io/your-org/pantrypulse-backend:latest`.
- Replace `ghcr.io/your-org/pantrypulse-frontend:latest`.
- Replace every value in `pantrypulse-secrets`.
- Replace `pantrypulse.example.com` in `NGINX_SERVER_NAME` and `Ingress.spec.rules.host`.
- Replace `letsencrypt` if your Traefik cert resolver has a different name.
- Increase the PostgreSQL PVC size if `10Gi` is too small.

Generate strong secrets:

```sh
openssl rand -hex 32
openssl rand -base64 32
```

Use the base64 value for `DATA_ENCRYPTION_KEY`. Back it up outside the cluster. Losing it makes encrypted user data unrecoverable.

## Build Images

Example registry workflow:

```sh
docker build -t ghcr.io/your-org/pantrypulse-backend:beta backend
docker build --build-arg VITE_API_BASE_URL=/api -t ghcr.io/your-org/pantrypulse-frontend:beta frontend
docker push ghcr.io/your-org/pantrypulse-backend:beta
docker push ghcr.io/your-org/pantrypulse-frontend:beta
```

Then update the image values in the manifest.

For a single-node k3s install without a registry:

```sh
docker build -t pantrypulse-backend:beta backend
docker build --build-arg VITE_API_BASE_URL=/api -t pantrypulse-frontend:beta frontend
docker save pantrypulse-backend:beta -o /tmp/pantrypulse-backend.tar
docker save pantrypulse-frontend:beta -o /tmp/pantrypulse-frontend.tar
sudo k3s ctr images import /tmp/pantrypulse-backend.tar
sudo k3s ctr images import /tmp/pantrypulse-frontend.tar
```

Use `pantrypulse-backend:beta` and `pantrypulse-frontend:beta` as the image values when importing locally.

## TLS

k3s usually ships with Traefik. The manifest expects TLS to terminate at Traefik, route `/api` to the backend service, and route the remaining host traffic to the frontend service.

The default ingress annotations use the `websecure` entrypoint and the Traefik cert resolver named `letsencrypt`:

```yaml
traefik.ingress.kubernetes.io/router.entrypoints: websecure
traefik.ingress.kubernetes.io/router.tls: "true"
traefik.ingress.kubernetes.io/router.tls.certresolver: letsencrypt
```

Change the cert resolver in the manifest or pass `--traefik-certresolver NAME` to the helper if your Traefik instance uses a different resolver.

To require TLS 1.3, which the post-quantum key exchange needs, add the option first and then use it. With an option that doesn't exist, the site is unreachable.

```sh
kubectl apply -f deploy/k3s/tls13.yaml
kubectl -n pantrypulse annotate ingress pantrypulse \
  traefik.ingress.kubernetes.io/router.tls.options=pantrypulse-tls13@kubernetescrd
```

Applying the manifest again keeps this setting. With another namespace, change it in `tls13.yaml` and in the option name (`<namespace>-tls13@kubernetescrd`). To undo it, run the `annotate` command with `traefik.ingress.kubernetes.io/router.tls.options-`.

Traffic between the nodes of a k3s cluster is not encrypted by default. With more than one node, start k3s with `--flannel-backend=wireguard-native`.

The manifest mounts an nginx template into the frontend container so the frontend serves HTTP behind Traefik and still supports local frontend port-forward testing.

## Deploy

```sh
kubectl apply -f deploy/k3s/pantrypulse.yaml
kubectl -n pantrypulse rollout status statefulset/postgres
kubectl -n pantrypulse rollout status deployment/backend
kubectl -n pantrypulse rollout status deployment/frontend
kubectl -n pantrypulse get pods,svc,ingress
```

Check backend health:

```sh
kubectl -n pantrypulse port-forward svc/backend 8080:8080
curl http://127.0.0.1:8080/api/health/live
```

For local frontend testing without DNS:

```sh
kubectl -n pantrypulse port-forward svc/frontend 8088:80
```

Then open `http://127.0.0.1:8088`.

## Operational Notes

- Keep `backend.spec.replicas: 1` unless migrations are moved to a separate Job or disabled after rollout.
- Registration is invite-only by default after first-user bootstrap: `REGISTRATION_MODE=first_user_then_invite` and `ALLOW_PUBLIC_REGISTRATION=false`.
- `AI_ASSIST_ENABLED=false` keeps AI optional for beta.
- The default k3s `local-path` storage class is fine for a single-node test instance. Use managed storage for multi-node clusters.
- Back up both `DATA_ENCRYPTION_KEY` and PostgreSQL, in different places.
- The backend upgrades stored data before it answers requests. The startup probe allows 30 minutes. If that is not enough, the pod restarts and continues where it stopped.
- To replace `DATA_ENCRYPTION_KEY`, add the old value to the secret as `DATA_ENCRYPTION_KEY_PREVIOUS`, set the new `DATA_ENCRYPTION_KEY`, and restart the backend. Remove the old value after the log says that stored keys use the new one.

## Backup And Restore

```sh
PANTRYPULSE_RUNTIME=k3s scripts/backup.sh
PANTRYPULSE_RUNTIME=k3s scripts/restore.sh backups/pantrypulse-20261216T020000Z-data.sql.gz
```

The backup has separate files for the data and the keys. Key files are deleted after 30 days, so deleted accounts can't be read from a backup after that. See [Backups](../../DEPLOYMENT.md#backups) for what to keep, and for how long. Volume snapshots contain the keys too; keep them for 30 days at most.

The volume `backend-erasures` lists the deleted accounts. Keep it when you recreate the database, so a restored backup can't bring them back.

For account-level portability, use the app's Settings > Data export/import flow.
