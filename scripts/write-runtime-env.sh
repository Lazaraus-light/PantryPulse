#!/usr/bin/env bash
set -Eeuo pipefail

OUTPUT_FILE=""

usage() {
  cat <<'USAGE'
Usage: scripts/write-runtime-env.sh --output PATH

Writes a PantryPulse production runtime env file from the current process
environment. Intended for GitHub Actions deploy jobs so secrets stay in GitHub
and the generated env file lives outside the checked-out repository on the
target host.

Required environment variables:
  POSTGRES_PASSWORD
  JWT_SECRET
  DATA_ENCRYPTION_KEY
  ALTCHA_HMAC_SECRET
  ALTCHA_HMAC_KEY_SECRET

Optional:
  DATA_ENCRYPTION_KEY_PREVIOUS  the old key, when replacing DATA_ENCRYPTION_KEY
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --output)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --output" >&2; usage; exit 2; }
      OUTPUT_FILE="$2"
      shift 2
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

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

require_env() {
  local key="$1"
  local value="${!key:-}"
  [[ -n "$value" ]] || die "$key is required"
  case "$key:$value" in
    POSTGRES_PASSWORD:pantrypulse|\
    JWT_SECRET:change-me-to-a-long-random-secret|\
    JWT_SECRET:dev-change-me|\
    DATA_ENCRYPTION_KEY:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=)
      die "$key still has a placeholder value"
      ;;
  esac
}

write_line() {
  local key="$1"
  local value="$2"
  case "$value" in
    *$'\n'*|*$'\r'*)
      die "$key contains a newline, which is not supported in env files"
      ;;
  esac
  printf '%s=%s\n' "$key" "$value"
}

[[ -n "$OUTPUT_FILE" ]] || die "--output is required"

require_env POSTGRES_PASSWORD
require_env JWT_SECRET
require_env DATA_ENCRYPTION_KEY
require_env ALTCHA_HMAC_SECRET
require_env ALTCHA_HMAC_KEY_SECRET

POSTGRES_DB="${POSTGRES_DB:-pantrypulse}"
POSTGRES_USER="${POSTGRES_USER:-pantrypulse}"
TRAEFIK_HOST="${TRAEFIK_HOST:-pantrypulse.gramzon.no}"

mkdir -p "$(dirname "$OUTPUT_FILE")"
tmp_file="$(mktemp "${OUTPUT_FILE}.tmp.XXXXXX")"
trap 'rm -f "$tmp_file"' EXIT
chmod 600 "$tmp_file"

{
  write_line APP_MODE "${APP_MODE:-production}"
  write_line BACKEND_HOST "${BACKEND_HOST:-0.0.0.0}"
  write_line BACKEND_PORT "${BACKEND_PORT:-8080}"
  write_line POSTGRES_DB "$POSTGRES_DB"
  write_line POSTGRES_USER "$POSTGRES_USER"
  write_line POSTGRES_PASSWORD "$POSTGRES_PASSWORD"
  write_line DATABASE_URL "postgres://${POSTGRES_USER}:${POSTGRES_PASSWORD}@postgres:5432/${POSTGRES_DB}"
  write_line JWT_SECRET "$JWT_SECRET"
  write_line JWT_EXPIRATION_SECONDS "${JWT_EXPIRATION_SECONDS:-86400}"
  write_line CORS_ALLOWED_ORIGINS "${CORS_ALLOWED_ORIGINS:-}"
  write_line MAX_REQUEST_BODY_BYTES "${MAX_REQUEST_BODY_BYTES:-5242880}"
  write_line DATA_ENCRYPTION_KEY "$DATA_ENCRYPTION_KEY"
  write_line DATA_ENCRYPTION_KEY_PREVIOUS "${DATA_ENCRYPTION_KEY_PREVIOUS:-}"
  write_line ALTCHA_HMAC_SECRET "$ALTCHA_HMAC_SECRET"
  write_line ALTCHA_HMAC_KEY_SECRET "$ALTCHA_HMAC_KEY_SECRET"
  write_line AUTH_RATE_LIMIT_WINDOW_SECONDS "${AUTH_RATE_LIMIT_WINDOW_SECONDS:-300}"
  write_line AUTH_REGISTER_RATE_LIMIT_ATTEMPTS "${AUTH_REGISTER_RATE_LIMIT_ATTEMPTS:-10}"
  write_line AUTH_LOGIN_RATE_LIMIT_ATTEMPTS "${AUTH_LOGIN_RATE_LIMIT_ATTEMPTS:-10}"
  write_line AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS "${AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS:-60}"
  write_line AUTH_INVITATION_RATE_LIMIT_ATTEMPTS "${AUTH_INVITATION_RATE_LIMIT_ATTEMPTS:-10}"
  write_line BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS "${BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS:-120}"
  write_line OCR_DRAFT_RATE_LIMIT_ATTEMPTS "${OCR_DRAFT_RATE_LIMIT_ATTEMPTS:-30}"
  write_line AI_DRAFT_RATE_LIMIT_ATTEMPTS "${AI_DRAFT_RATE_LIMIT_ATTEMPTS:-20}"
  write_line EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS "${EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS:-60}"
  write_line HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS "${HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS:-120}"
  write_line HEALTH_SYNC_RATE_LIMIT_ATTEMPTS "${HEALTH_SYNC_RATE_LIMIT_ATTEMPTS:-20}"
  write_line ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS "${ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS:-10}"
  write_line ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS "${ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS:-5}"
  write_line RUN_MIGRATIONS "${RUN_MIGRATIONS:-true}"
  write_line FEDERATION_ENABLED "${FEDERATION_ENABLED:-false}"
  write_line ALLOW_PUBLIC_REGISTRATION "${ALLOW_PUBLIC_REGISTRATION:-false}"
  write_line REGISTRATION_MODE "${REGISTRATION_MODE:-first_user_then_invite}"
  write_line HEALTH_CONNECT_ENABLED "${HEALTH_CONNECT_ENABLED:-true}"
  write_line SAMSUNG_HEALTH_ENABLED "${SAMSUNG_HEALTH_ENABLED:-true}"
  write_line APPLE_HEALTH_ENABLED "${APPLE_HEALTH_ENABLED:-true}"
  write_line GARMIN_ENABLED "${GARMIN_ENABLED:-false}"
  write_line OCR_ENABLED "${OCR_ENABLED:-true}"
  write_line AI_ASSIST_ENABLED "${AI_ASSIST_ENABLED:-false}"
  write_line RECIPE_PROVIDERS_ENABLED "${RECIPE_PROVIDERS_ENABLED:-true}"
  write_line THEMEALDB_API_KEY "${THEMEALDB_API_KEY:-1}"
  write_line AI_PROVIDER_MODE "${AI_PROVIDER_MODE:-disabled}"
  write_line AI_PROVIDER_ENDPOINT "${AI_PROVIDER_ENDPOINT:-}"
  write_line VITE_API_BASE_URL "${VITE_API_BASE_URL:-/api}"
  write_line PANTRYPULSE_BIND "${PANTRYPULSE_BIND:-${LOCAL_FRONTEND_BIND:-127.0.0.1}}"
  write_line PANTRYPULSE_HTTP_PORT "${PANTRYPULSE_HTTP_PORT:-${LOCAL_FRONTEND_PORT:-3000}}"
  write_line PANTRYPULSE_HTTPS_PORT "${PANTRYPULSE_HTTPS_PORT:-3443}"
  write_line NGINX_SERVER_NAME "${NGINX_SERVER_NAME:-$TRAEFIK_HOST}"
  write_line TRAEFIK_HOST "$TRAEFIK_HOST"
  write_line TRAEFIK_CERTRESOLVER "${TRAEFIK_CERTRESOLVER:-letsencrypt}"
} > "$tmp_file"

mv "$tmp_file" "$OUTPUT_FILE"
trap - EXIT
chmod 600 "$OUTPUT_FILE"
