#!/usr/bin/env bash
set -Eeuo pipefail

ENV_FILE="${PANTRYPULSE_K3S_ENV_FILE:-.env.k3s}"
MANIFEST_FILE="${PANTRYPULSE_K3S_MANIFEST:-deploy/k3s/pantrypulse.yaml}"
KUBECTL_VALUE="${PANTRYPULSE_KUBECTL:-}"
KUBE_CONTEXT="${PANTRYPULSE_KUBE_CONTEXT:-}"
KUBECONFIG_PATH="${PANTRYPULSE_KUBECONFIG:-}"
HOST_VALUE="${PANTRYPULSE_HOST_NAME:-}"
BACKEND_IMAGE_VALUE="${PANTRYPULSE_K3S_BACKEND_IMAGE:-}"
FRONTEND_IMAGE_VALUE="${PANTRYPULSE_K3S_FRONTEND_IMAGE:-}"
NAMESPACE_VALUE="${PANTRYPULSE_K3S_NAMESPACE:-}"
STORAGE_SIZE_VALUE="${PANTRYPULSE_K3S_POSTGRES_STORAGE_SIZE:-}"
INGRESS_CLASS_VALUE="${PANTRYPULSE_K3S_INGRESS_CLASS:-}"
TRAEFIK_ENTRYPOINT_VALUE="${PANTRYPULSE_K3S_TRAEFIK_ENTRYPOINT:-}"
TRAEFIK_CERTRESOLVER_VALUE="${PANTRYPULSE_K3S_TRAEFIK_CERTRESOLVER:-}"
RENDER_ONLY=""
SKIP_ROLLOUT=false
SKIP_STATUS=false
ALLOW_PLACEHOLDER_IMAGES=false

usage() {
  cat <<'USAGE'
Usage: scripts/create-env-and-k3s.sh [options]

Creates or populates a k3s deployment env file, renders deploy/k3s/pantrypulse.yaml
from those values, then applies it with kubectl.

This script does not install kubectl/k3s and does not build or push images.

Options:
  --env-file PATH          k3s env file to create/update. Defaults to .env.k3s.
  --manifest PATH          Source manifest. Defaults to deploy/k3s/pantrypulse.yaml.
  --host HOSTNAME          Public ingress host and NGINX_SERVER_NAME.
  --backend-image IMAGE    Backend image already available to the cluster.
  --frontend-image IMAGE   Frontend image already available to the cluster.
  --namespace NAME         Kubernetes namespace. Defaults to pantrypulse.
  --storage-size SIZE      PostgreSQL PVC request. Defaults to 10Gi.
  --ingress-class NAME     Ingress class. Defaults to traefik.
  --traefik-entrypoint EP  Traefik router entrypoint. Defaults to websecure.
  --traefik-certresolver NAME
                           Traefik TLS cert resolver. Defaults to letsencrypt.
  --kubectl COMMAND        kubectl command. Defaults to kubectl, then k3s kubectl.
  --context NAME           kubectl context.
  --kubeconfig PATH        kubeconfig path.
  --render-only PATH|-     Write rendered manifest to PATH or stdout instead of applying.
  --skip-rollout           Skip rollout status waits.
  --skip-status            Skip final pods/services/ingress listing.
  --allow-placeholder-images
                           Allow default image placeholders to be rendered/applied.
  -h, --help               Show this help.

Examples:
  ./scripts/create-env-and-k3s.sh \
    --host pantrypulse.example.com \
    --backend-image ghcr.io/OWNER/pantrypulse-backend:beta \
    --frontend-image ghcr.io/OWNER/pantrypulse-frontend:beta

  ./scripts/create-env-and-k3s.sh \
    --host pantrypulse.local \
    --backend-image pantrypulse-backend:beta \
    --frontend-image pantrypulse-frontend:beta
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --env-file)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --env-file" >&2; usage; exit 2; }
      ENV_FILE="$2"
      shift 2
      ;;
    --manifest)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --manifest" >&2; usage; exit 2; }
      MANIFEST_FILE="$2"
      shift 2
      ;;
    --host)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --host" >&2; usage; exit 2; }
      HOST_VALUE="$2"
      shift 2
      ;;
    --backend-image)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --backend-image" >&2; usage; exit 2; }
      BACKEND_IMAGE_VALUE="$2"
      shift 2
      ;;
    --frontend-image)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --frontend-image" >&2; usage; exit 2; }
      FRONTEND_IMAGE_VALUE="$2"
      shift 2
      ;;
    --namespace)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --namespace" >&2; usage; exit 2; }
      NAMESPACE_VALUE="$2"
      shift 2
      ;;
    --storage-size)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --storage-size" >&2; usage; exit 2; }
      STORAGE_SIZE_VALUE="$2"
      shift 2
      ;;
    --ingress-class)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --ingress-class" >&2; usage; exit 2; }
      INGRESS_CLASS_VALUE="$2"
      shift 2
      ;;
    --traefik-entrypoint)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --traefik-entrypoint" >&2; usage; exit 2; }
      TRAEFIK_ENTRYPOINT_VALUE="$2"
      shift 2
      ;;
    --traefik-certresolver)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --traefik-certresolver" >&2; usage; exit 2; }
      TRAEFIK_CERTRESOLVER_VALUE="$2"
      shift 2
      ;;
    --kubectl)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --kubectl" >&2; usage; exit 2; }
      KUBECTL_VALUE="$2"
      shift 2
      ;;
    --context)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --context" >&2; usage; exit 2; }
      KUBE_CONTEXT="$2"
      shift 2
      ;;
    --kubeconfig)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --kubeconfig" >&2; usage; exit 2; }
      KUBECONFIG_PATH="$2"
      shift 2
      ;;
    --render-only)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --render-only" >&2; usage; exit 2; }
      RENDER_ONLY="$2"
      shift 2
      ;;
    --skip-rollout)
      SKIP_ROLLOUT=true
      shift
      ;;
    --skip-status)
      SKIP_STATUS=true
      shift
      ;;
    --allow-placeholder-images)
      ALLOW_PLACEHOLDER_IMAGES=true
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

case "$MANIFEST_FILE" in
  /*) ;;
  *) MANIFEST_FILE="$PROJECT_ROOT/$MANIFEST_FILE" ;;
esac

log() {
  printf '\n==> %s\n' "$*" >&2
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

require_env_value() {
  local key="$1"
  local value
  value="$(get_env_value "$key")"
  [[ -n "$value" ]] || die "$key is missing from $ENV_FILE"
  printf '%s\n' "$value"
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
    set_env_value APP_MODE production
  else
    set_if_missing APP_MODE production
  fi

  set_if_missing POSTGRES_DB pantrypulse
  set_if_missing POSTGRES_USER pantrypulse

  local postgres_password postgres_user postgres_db database_url
  postgres_password="$(get_env_value POSTGRES_PASSWORD)"
  if [[ -z "$postgres_password" || "$postgres_password" == "pantrypulse" ]]; then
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
    set_env_value DATA_ENCRYPTION_KEY "$(random_base64 32)"
  fi
  if needs_placeholder_update ALTCHA_HMAC_SECRET; then
    set_env_value ALTCHA_HMAC_SECRET "$(random_hex 32)"
  fi
  if needs_placeholder_update ALTCHA_HMAC_KEY_SECRET; then
    set_env_value ALTCHA_HMAC_KEY_SECRET "$(random_hex 32)"
  fi

  set_if_missing BACKEND_HOST 0.0.0.0
  set_if_missing BACKEND_PORT 8080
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

  if [[ -n "$HOST_VALUE" ]]; then
    set_env_value NGINX_SERVER_NAME "$HOST_VALUE"
  else
    set_if_placeholder NGINX_SERVER_NAME pantrypulse.example.com "" "_"
  fi

  [[ -n "$BACKEND_IMAGE_VALUE" ]] && set_env_value K3S_BACKEND_IMAGE "$BACKEND_IMAGE_VALUE"
  [[ -n "$FRONTEND_IMAGE_VALUE" ]] && set_env_value K3S_FRONTEND_IMAGE "$FRONTEND_IMAGE_VALUE"
  [[ -n "$NAMESPACE_VALUE" ]] && set_env_value K3S_NAMESPACE "$NAMESPACE_VALUE"
  [[ -n "$STORAGE_SIZE_VALUE" ]] && set_env_value K3S_POSTGRES_STORAGE_SIZE "$STORAGE_SIZE_VALUE"
  [[ -n "$INGRESS_CLASS_VALUE" ]] && set_env_value K3S_INGRESS_CLASS "$INGRESS_CLASS_VALUE"
  [[ -n "$TRAEFIK_ENTRYPOINT_VALUE" ]] && set_env_value K3S_TRAEFIK_ENTRYPOINT "$TRAEFIK_ENTRYPOINT_VALUE"
  [[ -n "$TRAEFIK_CERTRESOLVER_VALUE" ]] && set_env_value K3S_TRAEFIK_CERTRESOLVER "$TRAEFIK_CERTRESOLVER_VALUE"

  set_if_missing K3S_BACKEND_IMAGE ghcr.io/your-org/pantrypulse-backend:latest
  set_if_missing K3S_FRONTEND_IMAGE ghcr.io/your-org/pantrypulse-frontend:latest
  set_if_missing K3S_NAMESPACE pantrypulse
  set_if_missing K3S_POSTGRES_STORAGE_SIZE 10Gi
  set_if_missing K3S_INGRESS_CLASS traefik
  set_if_missing K3S_TRAEFIK_ENTRYPOINT websecure
  set_if_missing K3S_TRAEFIK_CERTRESOLVER letsencrypt

  warn "Back up $ENV_FILE and DATA_ENCRYPTION_KEY. Losing DATA_ENCRYPTION_KEY makes encrypted data unrecoverable."
}

validate_k3s_values() {
  local backend_image frontend_image host
  backend_image="$(require_env_value K3S_BACKEND_IMAGE)"
  frontend_image="$(require_env_value K3S_FRONTEND_IMAGE)"
  host="$(require_env_value NGINX_SERVER_NAME)"

  if [[ "$ALLOW_PLACEHOLDER_IMAGES" != true ]]; then
    [[ "$backend_image" != "ghcr.io/your-org/pantrypulse-backend:latest" ]] || die "Set --backend-image or edit K3S_BACKEND_IMAGE in $ENV_FILE."
    [[ "$frontend_image" != "ghcr.io/your-org/pantrypulse-frontend:latest" ]] || die "Set --frontend-image or edit K3S_FRONTEND_IMAGE in $ENV_FILE."
  fi

  if [[ "$host" == "pantrypulse.example.com" ]]; then
    warn "NGINX_SERVER_NAME is still pantrypulse.example.com. Pass --host or edit $ENV_FILE for a real ingress host."
  fi
}

init_kubectl() {
  KUBECTL_CMD=()
  KUBECTL_ARGS=()

  if [[ -n "$KUBECTL_VALUE" ]]; then
    read -r -a KUBECTL_CMD <<< "$KUBECTL_VALUE"
  elif have kubectl; then
    KUBECTL_CMD=(kubectl)
  elif have k3s; then
    KUBECTL_CMD=(k3s kubectl)
  else
    die "kubectl is not available. Install kubectl or run with --render-only."
  fi

  [[ -n "$KUBE_CONTEXT" ]] && KUBECTL_ARGS+=(--context "$KUBE_CONTEXT")
  [[ -n "$KUBECONFIG_PATH" ]] && KUBECTL_ARGS+=(--kubeconfig "$KUBECONFIG_PATH")
}

run_kubectl() {
  "${KUBECTL_CMD[@]}" "${KUBECTL_ARGS[@]}" "$@"
}

render_manifest() {
  [[ -f "$MANIFEST_FILE" ]] || die "Missing $MANIFEST_FILE"

  awk \
    -v K3S_NAMESPACE="$(require_env_value K3S_NAMESPACE)" \
    -v K3S_BACKEND_IMAGE="$(require_env_value K3S_BACKEND_IMAGE)" \
    -v K3S_FRONTEND_IMAGE="$(require_env_value K3S_FRONTEND_IMAGE)" \
    -v K3S_POSTGRES_STORAGE_SIZE="$(require_env_value K3S_POSTGRES_STORAGE_SIZE)" \
    -v K3S_INGRESS_CLASS="$(require_env_value K3S_INGRESS_CLASS)" \
    -v K3S_TRAEFIK_ENTRYPOINT="$(require_env_value K3S_TRAEFIK_ENTRYPOINT)" \
    -v K3S_TRAEFIK_CERTRESOLVER="$(require_env_value K3S_TRAEFIK_CERTRESOLVER)" \
    -v POSTGRES_PASSWORD="$(require_env_value POSTGRES_PASSWORD)" \
    -v JWT_SECRET="$(require_env_value JWT_SECRET)" \
    -v DATA_ENCRYPTION_KEY="$(require_env_value DATA_ENCRYPTION_KEY)" \
    -v ALTCHA_HMAC_SECRET="$(require_env_value ALTCHA_HMAC_SECRET)" \
    -v ALTCHA_HMAC_KEY_SECRET="$(require_env_value ALTCHA_HMAC_KEY_SECRET)" \
    -v POSTGRES_DB="$(require_env_value POSTGRES_DB)" \
    -v POSTGRES_USER="$(require_env_value POSTGRES_USER)" \
    -v APP_MODE="$(require_env_value APP_MODE)" \
    -v FEDERATION_ENABLED="$(require_env_value FEDERATION_ENABLED)" \
    -v ALLOW_PUBLIC_REGISTRATION="$(require_env_value ALLOW_PUBLIC_REGISTRATION)" \
    -v REGISTRATION_MODE="$(require_env_value REGISTRATION_MODE)" \
    -v HEALTH_CONNECT_ENABLED="$(require_env_value HEALTH_CONNECT_ENABLED)" \
    -v SAMSUNG_HEALTH_ENABLED="$(require_env_value SAMSUNG_HEALTH_ENABLED)" \
    -v APPLE_HEALTH_ENABLED="$(require_env_value APPLE_HEALTH_ENABLED)" \
    -v GARMIN_ENABLED="$(require_env_value GARMIN_ENABLED)" \
    -v OCR_ENABLED="$(require_env_value OCR_ENABLED)" \
    -v AI_ASSIST_ENABLED="$(require_env_value AI_ASSIST_ENABLED)" \
    -v RECIPE_PROVIDERS_ENABLED="$(require_env_value RECIPE_PROVIDERS_ENABLED)" \
    -v THEMEALDB_API_KEY="$(require_env_value THEMEALDB_API_KEY)" \
    -v AI_PROVIDER_MODE="$(require_env_value AI_PROVIDER_MODE)" \
    -v AI_PROVIDER_ENDPOINT="$(get_env_value AI_PROVIDER_ENDPOINT)" \
    -v BACKEND_HOST="$(require_env_value BACKEND_HOST)" \
    -v BACKEND_PORT="$(require_env_value BACKEND_PORT)" \
    -v JWT_EXPIRATION_SECONDS="$(require_env_value JWT_EXPIRATION_SECONDS)" \
    -v CORS_ALLOWED_ORIGINS="$(get_env_value CORS_ALLOWED_ORIGINS)" \
    -v MAX_REQUEST_BODY_BYTES="$(require_env_value MAX_REQUEST_BODY_BYTES)" \
    -v AUTH_RATE_LIMIT_WINDOW_SECONDS="$(require_env_value AUTH_RATE_LIMIT_WINDOW_SECONDS)" \
    -v AUTH_REGISTER_RATE_LIMIT_ATTEMPTS="$(require_env_value AUTH_REGISTER_RATE_LIMIT_ATTEMPTS)" \
    -v AUTH_LOGIN_RATE_LIMIT_ATTEMPTS="$(require_env_value AUTH_LOGIN_RATE_LIMIT_ATTEMPTS)" \
    -v AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS="$(require_env_value AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS)" \
    -v AUTH_INVITATION_RATE_LIMIT_ATTEMPTS="$(require_env_value AUTH_INVITATION_RATE_LIMIT_ATTEMPTS)" \
    -v BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS="$(require_env_value BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS)" \
    -v OCR_DRAFT_RATE_LIMIT_ATTEMPTS="$(require_env_value OCR_DRAFT_RATE_LIMIT_ATTEMPTS)" \
    -v AI_DRAFT_RATE_LIMIT_ATTEMPTS="$(require_env_value AI_DRAFT_RATE_LIMIT_ATTEMPTS)" \
    -v EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS="$(require_env_value EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS)" \
    -v HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS="$(require_env_value HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS)" \
    -v HEALTH_SYNC_RATE_LIMIT_ATTEMPTS="$(require_env_value HEALTH_SYNC_RATE_LIMIT_ATTEMPTS)" \
    -v ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS="$(require_env_value ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS)" \
    -v ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS="$(require_env_value ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS)" \
    -v RUN_MIGRATIONS="$(require_env_value RUN_MIGRATIONS)" \
    -v NGINX_SERVER_NAME="$(require_env_value NGINX_SERVER_NAME)" \
    '
    function q(value, copy) {
      copy = value
      gsub(/\\/, "\\\\", copy)
      gsub(/"/, "\\\"", copy)
      return "\"" copy "\""
    }
    $0 == "kind: Namespace" {
      in_namespace = 1
      print
      next
    }
    in_namespace && $0 == "metadata:" {
      in_namespace_metadata = 1
      print
      next
    }
    in_namespace && in_namespace_metadata && $0 == "  name: pantrypulse" {
      print "  name: " K3S_NAMESPACE
      in_namespace = 0
      in_namespace_metadata = 0
      next
    }
    $0 == "  namespace: pantrypulse" { print "  namespace: " K3S_NAMESPACE; next }
    /^  POSTGRES_PASSWORD:/ { print "  POSTGRES_PASSWORD: " q(POSTGRES_PASSWORD); next }
    /^  JWT_SECRET:/ { print "  JWT_SECRET: " q(JWT_SECRET); next }
    /^  DATA_ENCRYPTION_KEY:/ { print "  DATA_ENCRYPTION_KEY: " q(DATA_ENCRYPTION_KEY); next }
    /^  ALTCHA_HMAC_SECRET:/ { print "  ALTCHA_HMAC_SECRET: " q(ALTCHA_HMAC_SECRET); next }
    /^  ALTCHA_HMAC_KEY_SECRET:/ { print "  ALTCHA_HMAC_KEY_SECRET: " q(ALTCHA_HMAC_KEY_SECRET); next }
    /^  POSTGRES_DB:/ { print "  POSTGRES_DB: " q(POSTGRES_DB); next }
    /^  POSTGRES_USER:/ { print "  POSTGRES_USER: " q(POSTGRES_USER); next }
    /^  APP_MODE:/ { print "  APP_MODE: " q(APP_MODE); next }
    /^  FEDERATION_ENABLED:/ { print "  FEDERATION_ENABLED: " q(FEDERATION_ENABLED); next }
    /^  ALLOW_PUBLIC_REGISTRATION:/ { print "  ALLOW_PUBLIC_REGISTRATION: " q(ALLOW_PUBLIC_REGISTRATION); next }
    /^  REGISTRATION_MODE:/ { print "  REGISTRATION_MODE: " q(REGISTRATION_MODE); next }
    /^  HEALTH_CONNECT_ENABLED:/ { print "  HEALTH_CONNECT_ENABLED: " q(HEALTH_CONNECT_ENABLED); next }
    /^  SAMSUNG_HEALTH_ENABLED:/ { print "  SAMSUNG_HEALTH_ENABLED: " q(SAMSUNG_HEALTH_ENABLED); next }
    /^  APPLE_HEALTH_ENABLED:/ { print "  APPLE_HEALTH_ENABLED: " q(APPLE_HEALTH_ENABLED); next }
    /^  GARMIN_ENABLED:/ { print "  GARMIN_ENABLED: " q(GARMIN_ENABLED); next }
    /^  OCR_ENABLED:/ { print "  OCR_ENABLED: " q(OCR_ENABLED); next }
    /^  AI_ASSIST_ENABLED:/ { print "  AI_ASSIST_ENABLED: " q(AI_ASSIST_ENABLED); next }
    /^  RECIPE_PROVIDERS_ENABLED:/ { print "  RECIPE_PROVIDERS_ENABLED: " q(RECIPE_PROVIDERS_ENABLED); next }
    /^  THEMEALDB_API_KEY:/ { print "  THEMEALDB_API_KEY: " q(THEMEALDB_API_KEY); next }
    /^  AI_PROVIDER_MODE:/ { print "  AI_PROVIDER_MODE: " q(AI_PROVIDER_MODE); next }
    /^  AI_PROVIDER_ENDPOINT:/ { print "  AI_PROVIDER_ENDPOINT: " q(AI_PROVIDER_ENDPOINT); next }
    /^  BACKEND_HOST:/ { print "  BACKEND_HOST: " q(BACKEND_HOST); next }
    /^  BACKEND_PORT:/ { print "  BACKEND_PORT: " q(BACKEND_PORT); next }
    /^  JWT_EXPIRATION_SECONDS:/ { print "  JWT_EXPIRATION_SECONDS: " q(JWT_EXPIRATION_SECONDS); next }
    /^  CORS_ALLOWED_ORIGINS:/ { print "  CORS_ALLOWED_ORIGINS: " q(CORS_ALLOWED_ORIGINS); next }
    /^  MAX_REQUEST_BODY_BYTES:/ { print "  MAX_REQUEST_BODY_BYTES: " q(MAX_REQUEST_BODY_BYTES); next }
    /^  AUTH_RATE_LIMIT_WINDOW_SECONDS:/ { print "  AUTH_RATE_LIMIT_WINDOW_SECONDS: " q(AUTH_RATE_LIMIT_WINDOW_SECONDS); next }
    /^  AUTH_REGISTER_RATE_LIMIT_ATTEMPTS:/ { print "  AUTH_REGISTER_RATE_LIMIT_ATTEMPTS: " q(AUTH_REGISTER_RATE_LIMIT_ATTEMPTS); next }
    /^  AUTH_LOGIN_RATE_LIMIT_ATTEMPTS:/ { print "  AUTH_LOGIN_RATE_LIMIT_ATTEMPTS: " q(AUTH_LOGIN_RATE_LIMIT_ATTEMPTS); next }
    /^  AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS:/ { print "  AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS: " q(AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS); next }
    /^  AUTH_INVITATION_RATE_LIMIT_ATTEMPTS:/ { print "  AUTH_INVITATION_RATE_LIMIT_ATTEMPTS: " q(AUTH_INVITATION_RATE_LIMIT_ATTEMPTS); next }
    /^  BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS:/ { print "  BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS: " q(BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS); next }
    /^  OCR_DRAFT_RATE_LIMIT_ATTEMPTS:/ { print "  OCR_DRAFT_RATE_LIMIT_ATTEMPTS: " q(OCR_DRAFT_RATE_LIMIT_ATTEMPTS); next }
    /^  AI_DRAFT_RATE_LIMIT_ATTEMPTS:/ { print "  AI_DRAFT_RATE_LIMIT_ATTEMPTS: " q(AI_DRAFT_RATE_LIMIT_ATTEMPTS); next }
    /^  EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS:/ { print "  EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS: " q(EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS); next }
    /^  HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS:/ { print "  HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS: " q(HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS); next }
    /^  HEALTH_SYNC_RATE_LIMIT_ATTEMPTS:/ { print "  HEALTH_SYNC_RATE_LIMIT_ATTEMPTS: " q(HEALTH_SYNC_RATE_LIMIT_ATTEMPTS); next }
    /^  ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS:/ { print "  ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS: " q(ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS); next }
    /^  ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS:/ { print "  ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS: " q(ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS); next }
    /^  RUN_MIGRATIONS:/ { print "  RUN_MIGRATIONS: " q(RUN_MIGRATIONS); next }
    /^  NGINX_SERVER_NAME:/ { print "  NGINX_SERVER_NAME: " q(NGINX_SERVER_NAME); next }
    /^    kubernetes[.]io\/ingress[.]class:/ { print "    kubernetes.io/ingress.class: " K3S_INGRESS_CLASS; next }
    /^    traefik[.]ingress[.]kubernetes[.]io\/router[.]entrypoints:/ { print "    traefik.ingress.kubernetes.io/router.entrypoints: " K3S_TRAEFIK_ENTRYPOINT; next }
    /^    traefik[.]ingress[.]kubernetes[.]io\/router[.]tls[.]certresolver:/ { print "    traefik.ingress.kubernetes.io/router.tls.certresolver: " K3S_TRAEFIK_CERTRESOLVER; next }
    /^  ingressClassName:/ { print "  ingressClassName: " K3S_INGRESS_CLASS; next }
    /^    - host: pantrypulse[.]example[.]com$/ { print "    - host: " q(NGINX_SERVER_NAME); next }
    /^            storage: 10Gi$/ { print "            storage: " K3S_POSTGRES_STORAGE_SIZE; next }
    /^          image: ghcr[.]io\/your-org\/pantrypulse-backend:latest$/ { print "          image: " q(K3S_BACKEND_IMAGE); next }
    /^          image: ghcr[.]io\/your-org\/pantrypulse-frontend:latest$/ { print "          image: " q(K3S_FRONTEND_IMAGE); next }
    { print }
    ' "$MANIFEST_FILE"
}

apply_manifest() {
  if [[ -n "$RENDER_ONLY" ]]; then
    log "Rendering k3s manifest to $RENDER_ONLY."
    if [[ "$RENDER_ONLY" == "-" ]]; then
      render_manifest
    else
      render_manifest > "$RENDER_ONLY"
    fi
    return 0
  fi

  init_kubectl
  log "Applying rendered k3s manifest."
  render_manifest | run_kubectl apply -f -
}

wait_for_rollout() {
  [[ -z "$RENDER_ONLY" ]] || return 0
  [[ "$SKIP_ROLLOUT" == false ]] || return 0

  local namespace
  namespace="$(require_env_value K3S_NAMESPACE)"
  log "Waiting for k3s rollouts in namespace $namespace."
  run_kubectl -n "$namespace" rollout status statefulset/postgres
  run_kubectl -n "$namespace" rollout status deployment/backend
  run_kubectl -n "$namespace" rollout status deployment/frontend
}

show_status() {
  [[ -z "$RENDER_ONLY" ]] || return 0
  [[ "$SKIP_STATUS" == false ]] || return 0

  local namespace
  namespace="$(require_env_value K3S_NAMESPACE)"
  log "Current k3s resources."
  run_kubectl -n "$namespace" get pods,svc,ingress
}

create_or_populate_env
validate_k3s_values
apply_manifest
wait_for_rollout
show_status

if [[ -n "$RENDER_ONLY" ]]; then
  log "k3s manifest render finished."
else
  log "k3s deployment finished."
fi
