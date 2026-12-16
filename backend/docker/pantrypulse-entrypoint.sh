#!/bin/sh
# Backend container entrypoint.
#
# Fills in any runtime secret that was not supplied through the environment
# from /secrets/pantrypulse.env (written by pantrypulse-init), builds
# DATABASE_URL when it is not set, then starts the backend. Without a
# secrets file it behaves exactly like running the binary directly.
set -eu

SECRETS_FILE="${PANTRYPULSE_SECRETS_DIR:-/secrets}/pantrypulse.env"

# The public placeholder key counts as not set when pantrypulse-init has
# generated a real one.
if [ "${DATA_ENCRYPTION_KEY:-}" = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=" ] \
  && grep -qs '^DATA_ENCRYPTION_KEY=' "$SECRETS_FILE"; then
  unset DATA_ENCRYPTION_KEY
fi

if [ -f "$SECRETS_FILE" ]; then
  # Split on the first '=' only; base64 values end in '=' padding, which
  # `IFS='=' read` would silently strip.
  while IFS= read -r line || [ -n "$line" ]; do
    case "$line" in
      '#'*|*=*) ;;
      *) continue ;;
    esac
    name="${line%%=*}"
    value="${line#*=}"
    case "$name" in
      ''|'#'*|*[!A-Za-z0-9_]*) continue ;;
    esac
    if [ -z "$(printenv "$name" 2>/dev/null || true)" ]; then
      export "$name=$value"
    fi
  done < "$SECRETS_FILE"
fi

if [ -z "${DATABASE_URL:-}" ] && [ -n "${POSTGRES_PASSWORD:-}" ]; then
  DATABASE_URL="postgres://${POSTGRES_USER:-pantrypulse}:${POSTGRES_PASSWORD}@${POSTGRES_HOST:-postgres}:${POSTGRES_PORT:-5432}/${POSTGRES_DB:-pantrypulse}"
  export DATABASE_URL
fi

exec "$@"
