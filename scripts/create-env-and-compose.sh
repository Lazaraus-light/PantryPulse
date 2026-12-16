#!/usr/bin/env bash
set -Eeuo pipefail

APP_MODE_VALUE="${PANTRYPULSE_APP_MODE:-production}"
ENV_FILE="${PANTRYPULSE_ENV_FILE:-.env}"
HOST_NAME="${PANTRYPULSE_HOST_NAME:-_}"
HOST_SUPPLIED=false
DETACHED=true
BUILD=true
SKIP_HEALTH=false
ENV_ONLY=false

usage() {
  cat <<'USAGE'
Usage: scripts/create-env-and-compose.sh [options]

Creates or populates PantryPulse .env from .env.example, generates missing
secrets, then runs Docker Compose for this checkout.

This script does not install dependencies and does not clone or pull Git.

Options:
  --env-file PATH      Environment file to create/update. Defaults to .env.
  --app-mode MODE      APP_MODE for a newly created .env. Defaults to production.
  --host HOSTNAME      Set NGINX_SERVER_NAME and TRAEFIK_HOST.
  --foreground         Run docker compose in the foreground instead of detached.
  --no-build           Run compose without --build.
  --skip-health        Skip HTTP health checks after detached startup.
  --env-only           Create/update the env file without running Docker Compose.
  -h, --help           Show this help.

Examples:
  ./scripts/create-env-and-compose.sh
  ./scripts/create-env-and-compose.sh --host pantrypulse.example.com
  PANTRYPULSE_APP_MODE=local ./scripts/create-env-and-compose.sh --foreground
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --env-file)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --env-file" >&2; usage; exit 2; }
      ENV_FILE="$2"
      shift 2
      ;;
    --app-mode)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --app-mode" >&2; usage; exit 2; }
      APP_MODE_VALUE="$2"
      shift 2
      ;;
    --host)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --host" >&2; usage; exit 2; }
      HOST_NAME="$2"
      HOST_SUPPLIED=true
      shift 2
      ;;
    --foreground)
      DETACHED=false
      shift
      ;;
    --no-build)
      BUILD=false
      shift
      ;;
    --skip-health)
      SKIP_HEALTH=true
      shift
      ;;
    --env-only)
      ENV_ONLY=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage
      exit 2
      ;;
  esac
done

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ENV_EXAMPLE="$PROJECT_ROOT/.env.example"

case "$ENV_FILE" in
  /*) ;;
  *) ENV_FILE="$PROJECT_ROOT/$ENV_FILE" ;;
esac

log() {
  printf '\n==> %s\n' "$*"
}

warn() {
  printf 'WARN: %s\n' "$*" >&2
}

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

have() {
  command -v "$1" >/dev/null 2>&1
}

compose() {
  if have docker && docker compose version >/dev/null 2>&1; then
    docker compose --env-file "$ENV_FILE" "$@"
  elif have docker-compose; then
    docker-compose --env-file "$ENV_FILE" "$@"
  else
    die "Docker Compose is not available. Install Docker Desktop or Docker Engine with the Compose plugin."
  fi
}

ensure_traefik_network() {
  have docker || die "Docker is not available."
  if docker network inspect traefik >/dev/null 2>&1; then
    return 0
  fi

  log "Creating Docker network 'traefik' for Compose."
  docker network create traefik >/dev/null
}

random_hex() {
  local bytes="$1"
  if have openssl; then
    openssl rand -hex "$bytes"
  elif [[ -r /dev/urandom ]] && have od; then
    od -An -N "$bytes" -tx1 /dev/urandom | tr -d ' \n'
  else
    die "Cannot generate secrets. Install openssl or provide /dev/urandom and od."
  fi
}

random_base64() {
  local bytes="$1"
  if have openssl; then
    openssl rand -base64 "$bytes"
  elif [[ -r /dev/urandom ]] && have head && have base64; then
    head -c "$bytes" /dev/urandom | base64 | tr -d '\n'
  else
    die "Cannot generate base64 secrets. Install openssl or provide /dev/urandom, head, and base64."
  fi
}

get_env_value() {
  local key="$1"
  awk -F= -v key="$key" '$1 == key { sub(/^[^=]*=/, ""); print; found = 1; exit } END { if (!found) exit 1 }' "$ENV_FILE" 2>/dev/null || true
}

set_env_value() {
  local key="$1"
  local value="$2"
  local tmp
  tmp="$(mktemp)"
  awk -v key="$key" -v value="$value" '
    BEGIN { done = 0 }
    $0 ~ "^" key "=" {
      print key "=" value
      done = 1
      next
    }
    { print }
    END {
      if (done == 0) {
        print key "=" value
      }
    }
  ' "$ENV_FILE" > "$tmp"
  mv "$tmp" "$ENV_FILE"
}

set_if_missing() {
  local key="$1"
  local value="$2"
  local current
  current="$(get_env_value "$key")"
  if [[ -z "$current" ]]; then
    set_env_value "$key" "$value"
  fi
}

set_if_placeholder() {
  local key="$1"
  local value="$2"
  shift 2
  local current
  current="$(get_env_value "$key")"
  if [[ -z "$current" ]]; then
    set_env_value "$key" "$value"
    return 0
  fi
  local placeholder
  for placeholder in "$@"; do
    if [[ "$current" == "$placeholder" ]]; then
      set_env_value "$key" "$value"
      return 0
    fi
  done
}

# True when this project already has a database volume. Its encryption key and
# password must then stay as they are, even if they are placeholder values:
# new ones would make the existing data unreadable.
database_exists() {
  have docker || return 1
  local project
  # Only the base file: the Traefik variant fails to load while secrets are missing.
  project="$(cd "$PROJECT_ROOT" && compose -f docker-compose.yml config 2>/dev/null | sed -n 's/^name: //p' | head -n 1)"
  [[ -n "$project" ]] || die "Could not read docker-compose.yml, so it is unknown whether a database already exists."
  [[ -n "$(docker volume ls -q \
    --filter "label=com.docker.compose.project=$project" \
    --filter "label=com.docker.compose.volume=postgres_data" 2>/dev/null)" ]]
}

# Saves the compose variant in the env file, so later `docker compose` commands
# use it too. Older env files have no COMPOSE_FILE: back then Traefik support was
# part of docker-compose.yml, so those installs keep the Traefik variant.
select_compose_files() {
  local variant=build
  if [[ -n "$(get_env_value COMPOSE_FILE)" ]]; then
    return 0
  fi
  if [[ "$HOST_SUPPLIED" == true || -n "$(get_env_value LOCAL_FRONTEND_PORT)" ]]; then
    variant=traefik
  fi
  log "Using docker-compose.yml with docker-compose.$variant.yml (saved as COMPOSE_FILE)."
  set_env_value COMPOSE_FILE "docker-compose.yml:docker-compose.$variant.yml"
}

needs_placeholder_update() {
  local key="$1"
  shift
  local current
  current="$(get_env_value "$key")"
  if [[ -z "$current" ]]; then
    return 0
  fi
  local placeholder
  for placeholder in "$@"; do
    if [[ "$current" == "$placeholder" ]]; then
      return 0
    fi
  done
  return 1
}

create_or_populate_env() {
  [[ -f "$ENV_EXAMPLE" ]] || die "Missing $ENV_EXAMPLE"

  local created=false
  if [[ ! -f "$ENV_FILE" ]]; then
    log "Creating $ENV_FILE from .env.example."
    mkdir -p "$(dirname "$ENV_FILE")"
    cp "$ENV_EXAMPLE" "$ENV_FILE"
    created=true
  else
    log "Populating existing $ENV_FILE without rotating non-placeholder secrets."
  fi

  if [[ "$created" == true ]]; then
    set_env_value APP_MODE "$APP_MODE_VALUE"
  else
    set_if_missing APP_MODE "$APP_MODE_VALUE"
  fi

  local keep_database_secrets=false
  if database_exists; then
    keep_database_secrets=true
    if [[ -z "$(get_env_value DATA_ENCRYPTION_KEY)" || -z "$(get_env_value POSTGRES_PASSWORD)" ]]; then
      die "A database already exists, but $ENV_FILE has no DATA_ENCRYPTION_KEY or POSTGRES_PASSWORD. Add the values that database was created with; see 'Upgrading' in DOCKER.md."
    fi
  fi

  set_if_missing POSTGRES_DB pantrypulse
  set_if_missing POSTGRES_USER pantrypulse

  local postgres_password postgres_user postgres_db database_url
  postgres_password="$(get_env_value POSTGRES_PASSWORD)"
  if [[ "$keep_database_secrets" == false && ( -z "$postgres_password" || "$postgres_password" == "pantrypulse" ) ]]; then
    postgres_password="$(random_hex 24)"
    set_env_value POSTGRES_PASSWORD "$postgres_password"
  fi

  postgres_user="$(get_env_value POSTGRES_USER)"
  postgres_db="$(get_env_value POSTGRES_DB)"
  database_url="postgres://${postgres_user}:${postgres_password}@postgres:5432/${postgres_db}"
  set_if_placeholder DATABASE_URL "$database_url" "" "postgres://pantrypulse:pantrypulse@postgres:5432/pantrypulse"

  if needs_placeholder_update JWT_SECRET "change-me-to-a-long-random-secret" "dev-change-me"; then
    set_env_value JWT_SECRET "$(random_hex 32)"
  fi
  if needs_placeholder_update DATA_ENCRYPTION_KEY "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="; then
    if [[ "$keep_database_secrets" == true ]]; then
      warn "The existing database uses the placeholder encryption key. A key is generated at startup and stored in the pantrypulse_secrets volume; see 'Upgrading' in DOCKER.md."
    else
      set_env_value DATA_ENCRYPTION_KEY "$(random_base64 32)"
    fi
  fi
  if needs_placeholder_update ALTCHA_HMAC_SECRET; then
    set_env_value ALTCHA_HMAC_SECRET "$(random_hex 32)"
  fi
  if needs_placeholder_update ALTCHA_HMAC_KEY_SECRET; then
    set_env_value ALTCHA_HMAC_KEY_SECRET "$(random_hex 32)"
  fi

  set_if_missing JWT_EXPIRATION_SECONDS 86400
  set_if_missing CORS_ALLOWED_ORIGINS ""
  set_if_missing MAX_REQUEST_BODY_BYTES 5242880
  set_if_missing AUTH_RATE_LIMIT_WINDOW_SECONDS 300
  set_if_missing AUTH_REGISTER_RATE_LIMIT_ATTEMPTS 10
  set_if_missing AUTH_LOGIN_RATE_LIMIT_ATTEMPTS 10
  set_if_missing AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS 60
  set_if_missing AUTH_INVITATION_RATE_LIMIT_ATTEMPTS 10
  set_if_missing BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS 120
  set_if_missing OCR_DRAFT_RATE_LIMIT_ATTEMPTS 30
  set_if_missing AI_DRAFT_RATE_LIMIT_ATTEMPTS 20
  set_if_missing EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS 60
  set_if_missing HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS 120
  set_if_missing HEALTH_SYNC_RATE_LIMIT_ATTEMPTS 20
  set_if_missing ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS 10
  set_if_missing ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS 5
  set_if_missing RUN_MIGRATIONS true

  set_if_missing FEDERATION_ENABLED false
  set_if_missing ALLOW_PUBLIC_REGISTRATION false
  set_if_missing REGISTRATION_MODE first_user_then_invite

  set_if_missing HEALTH_CONNECT_ENABLED true
  set_if_missing SAMSUNG_HEALTH_ENABLED true
  set_if_missing APPLE_HEALTH_ENABLED true
  set_if_missing GARMIN_ENABLED false
  set_if_missing OCR_ENABLED true
  set_if_missing AI_ASSIST_ENABLED false
  set_if_missing RECIPE_PROVIDERS_ENABLED true
  set_if_missing THEMEALDB_API_KEY 1
  set_if_missing AI_PROVIDER_MODE disabled
  set_if_missing AI_PROVIDER_ENDPOINT ""
  set_if_missing VITE_API_BASE_URL /api

  select_compose_files
  local old_bind old_port
  old_bind="$(get_env_value LOCAL_FRONTEND_BIND)"
  old_port="$(get_env_value LOCAL_FRONTEND_PORT)"
  set_if_missing PANTRYPULSE_BIND "${old_bind:-127.0.0.1}"
  set_if_missing PANTRYPULSE_HTTP_PORT "${old_port:-3000}"
  set_if_missing PANTRYPULSE_HTTPS_PORT 3443
  set_if_missing TRAEFIK_CERTRESOLVER letsencrypt

  if [[ "$HOST_SUPPLIED" == true ]]; then
    set_env_value NGINX_SERVER_NAME "$HOST_NAME"
    set_env_value TRAEFIK_HOST "$HOST_NAME"
  else
    set_if_placeholder NGINX_SERVER_NAME pantrypulse.gramzon.no "" "_"
    set_if_placeholder TRAEFIK_HOST "$(get_env_value NGINX_SERVER_NAME)" "" "_"
  fi

  warn "Back up $ENV_FILE and DATA_ENCRYPTION_KEY. Losing DATA_ENCRYPTION_KEY makes encrypted data unrecoverable."
}

run_compose() {
  [[ -f "$PROJECT_ROOT/docker-compose.yml" ]] || die "Missing $PROJECT_ROOT/docker-compose.yml"
  cd "$PROJECT_ROOT"

  local args=(up)
  if [[ "$BUILD" == true ]]; then
    args+=(--build)
  fi
  if [[ "$DETACHED" == true ]]; then
    args+=(-d)
  fi

  log "Running docker compose ${args[*]}."
  compose "${args[@]}"

  if [[ "$DETACHED" == true ]]; then
    compose ps
  fi
}

check_health() {
  if [[ "$DETACHED" != true || "$SKIP_HEALTH" == true ]]; then
    return 0
  fi
  if ! have curl; then
    warn "curl is unavailable; skipping HTTP health checks."
    return 0
  fi

  log "Checking backend API proxy and frontend health."
  local local_port
  local_port="$(get_env_value PANTRYPULSE_HTTP_PORT)"
  [[ -n "$local_port" ]] || local_port=3000

  for _ in $(seq 1 30); do
    if curl -fsS "http://127.0.0.1:${local_port}/api/health/live" >/dev/null 2>&1; then
      break
    fi
    sleep 2
  done

  curl -fsS "http://127.0.0.1:${local_port}/api/health/live" >/dev/null || warn "Backend API proxy health check failed."
  curl -fsS "http://127.0.0.1:${local_port}/" >/dev/null || warn "Frontend HTTP check failed."
}

print_urls() {
  local local_port traefik_host
  local_port="$(get_env_value PANTRYPULSE_HTTP_PORT)"
  [[ -n "$local_port" ]] || local_port=3000
  traefik_host="$(get_env_value TRAEFIK_HOST)"

  printf 'Frontend: http://localhost:%s\n' "$local_port"
  printf 'API:      http://localhost:%s/api\n' "$local_port"
  if [[ -n "$traefik_host" && "$traefik_host" != "_" ]]; then
    printf 'Traefik:  https://%s\n' "$traefik_host"
  fi
}

create_or_populate_env
if [[ "$ENV_ONLY" == true ]]; then
  log "Environment file is ready: $ENV_FILE"
  exit 0
fi
ensure_traefik_network
run_compose
check_health

log "Compose startup finished."
print_urls
