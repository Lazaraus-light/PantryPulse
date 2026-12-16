#!/usr/bin/env bash
set -Eeuo pipefail

APP_DIR="${PANTRYPULSE_DEPLOY_PATH:-/opt/pantrypulse}"
REPO_URL="${PANTRYPULSE_REPO_URL:-https://github.com/lazaraus-light/PantryPulse.git}"
BRANCH="${PANTRYPULSE_BRANCH:-main}"
SOURCE_DIR="$APP_DIR/source"
RUNTIME_DIR="$APP_DIR/runtime"
ENV_FILE="$RUNTIME_DIR/pantrypulse.env"

log() {
  printf '\n==> %s\n' "$*"
}

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

have() {
  command -v "$1" >/dev/null 2>&1
}

# Traefik owns ports 80/443 on this host, so publish the frontend only on
# localhost (used by the health check below).
export PANTRYPULSE_BIND="${PANTRYPULSE_BIND:-127.0.0.1}"
export PANTRYPULSE_HTTP_PORT="${PANTRYPULSE_HTTP_PORT:-3000}"
export PANTRYPULSE_HTTPS_PORT="${PANTRYPULSE_HTTPS_PORT:-3443}"

compose() {
  local files=(-f "$SOURCE_DIR/docker-compose.yml" -f "$SOURCE_DIR/docker-compose.traefik.yml")
  if docker compose version >/dev/null 2>&1; then
    docker compose --env-file "$ENV_FILE" "${files[@]}" "$@"
  else
    die "Docker Compose v2 (docker compose) is not available on the target host."
  fi
}

require_commands() {
  have git || die "git is required on the target host."
  have docker || die "docker is required on the target host."
  [[ -f "$ENV_FILE" ]] || die "Missing runtime env file: $ENV_FILE"
}

sync_source() {
  install -d -m 755 "$APP_DIR"

  if [[ -d "$SOURCE_DIR/.git" ]]; then
    log "Updating source checkout from $REPO_URL ($BRANCH)."
    git -C "$SOURCE_DIR" remote set-url origin "$REPO_URL"
    git -C "$SOURCE_DIR" fetch --depth 1 origin "$BRANCH"
    git -C "$SOURCE_DIR" checkout -B "$BRANCH" FETCH_HEAD
  else
    log "Cloning source checkout from $REPO_URL ($BRANCH)."
    rm -rf "$SOURCE_DIR"
    git clone --depth 1 --branch "$BRANCH" "$REPO_URL" "$SOURCE_DIR"
  fi
}

ensure_traefik_network() {
  if docker network inspect traefik >/dev/null 2>&1; then
    return 0
  fi
  log "Creating Docker network 'traefik'."
  docker network create traefik >/dev/null
}

deploy_stack() {
  log "Building and starting Docker Compose stack."
  compose build
  compose up --build -d --remove-orphans
  compose ps
}

check_health() {
  if ! have curl; then
    log "curl is unavailable; skipping local health check."
    return 0
  fi

  log "Checking local frontend/API health."
  for _ in $(seq 1 30); do
    if curl -fsS "http://127.0.0.1:${PANTRYPULSE_HTTP_PORT}/api/health/live" >/dev/null 2>&1; then
      curl -fsS "http://127.0.0.1:${PANTRYPULSE_HTTP_PORT}/api/health/live"
      return 0
    fi
    sleep 2
  done

  die "Health check failed at http://127.0.0.1:${PANTRYPULSE_HTTP_PORT}/api/health/live"
}

require_commands
sync_source
ensure_traefik_network
deploy_stack
check_health

log "Compose deployment finished."
