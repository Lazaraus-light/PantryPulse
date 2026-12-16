#!/bin/sh
# First-start setup for self-hosted PantryPulse.
#
# Runs once per `docker compose up` before Postgres and the backend start.
# - Generates any missing runtime secrets into /secrets/pantrypulse.env.
#   Values supplied through the environment always win and are never written.
# - Generates a self-signed TLS certificate for the frontend into /tls and
#   publishes its public key pin (SPKI SHA-256) for the Android app.
# - Lets the backend write to /erasures, the record of deleted accounts.
#
# Existing values are never replaced. If the database already exists but its
# encryption key or password is missing, the script stops instead of
# generating new ones, because new values would make existing data unreadable.
#
# The one exception is the public placeholder key that versions before
# 19 June 2026 used when none was set. It protects nothing, so a new key is
# generated and the placeholder is kept as DATA_ENCRYPTION_KEY_PREVIOUS. The
# backend checks that it fits the data, then moves the data to the new key.
set -eu

SECRETS_DIR="${PANTRYPULSE_SECRETS_DIR:-/secrets}"
SECRETS_FILE="$SECRETS_DIR/pantrypulse.env"
TLS_DIR="${PANTRYPULSE_TLS_DIR:-/tls}"
ERASURES_DIR="${PANTRYPULSE_ERASURES_DIR:-/erasures}"
PGDATA_CHECK="${PANTRYPULSE_PGDATA_CHECK:-/pgdata}"
TLS_DAYS="${PANTRYPULSE_TLS_DAYS:-3650}"
PLACEHOLDER_KEY="AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
BUILT_IN_PASSWORD="pantrypulse"

log() {
  printf 'pantrypulse-init: %s\n' "$*"
}

die() {
  printf 'pantrypulse-init: ERROR: %s\n' "$*" >&2
  exit 1
}

database_exists() {
  [ -f "$PGDATA_CHECK/PG_VERSION" ]
}

stored_value() {
  [ -f "$SECRETS_FILE" ] || return 0
  sed -n "s/^$1=//p" "$SECRETS_FILE" | head -n 1
}

store_value() {
  printf '%s=%s\n' "$1" "$2" >> "$SECRETS_FILE"
}

hex() {
  od -An -v -tx1 | tr -d ' \n'
}

# Whether a database role uses the password early versions had built in.
# Compares it with the SCRAM verifiers in the pg_authid table file.
database_uses_built_in_password() {
  verifiers="$(grep -aoE 'SCRAM-SHA-256\$[0-9]+:[A-Za-z0-9+/]+=*\$[A-Za-z0-9+/]{43}=' \
    "$PGDATA_CHECK/global/1260" 2>/dev/null || true)"
  for verifier in $verifiers; do
    rest="${verifier#*\$}"
    iterations="${rest%%:*}"
    rest="${rest#*:}"
    salt="$(printf '%s' "${rest%%\$*}" | openssl base64 -d -A | hex)"
    salted="$(openssl kdf -binary -keylen 32 -kdfopt digest:SHA256 \
      -kdfopt "pass:$BUILT_IN_PASSWORD" -kdfopt "hexsalt:$salt" \
      -kdfopt "iter:$iterations" PBKDF2 | hex)"
    stored="$(printf 'Client Key' | openssl dgst -sha256 -mac HMAC -macopt "hexkey:$salted" -binary \
      | openssl dgst -sha256 -binary | openssl base64 -A)"
    if [ "$stored" = "${rest#*\$}" ]; then
      return 0
    fi
  done
  return 1
}

# Gives servers that use the placeholder key a key of their own.
replace_placeholder_key() {
  if [ -n "$(stored_value DATA_ENCRYPTION_KEY)" ]; then
    return 0
  fi
  case "${DATA_ENCRYPTION_KEY:-}" in
    "$PLACEHOLDER_KEY") ;;
    '')
      # No key anywhere. Only a server from before 19 June 2026 that never had
      # a .env file also has the built-in database password.
      if ! database_exists || ! database_uses_built_in_password; then
        return 0
      fi
      if [ -z "${POSTGRES_PASSWORD:-}" ] && [ -z "$(stored_value POSTGRES_PASSWORD)" ]; then
        store_value POSTGRES_PASSWORD "$BUILT_IN_PASSWORD"
      fi
      ;;
    *) return 0 ;;
  esac
  if database_exists; then
    store_value DATA_ENCRYPTION_KEY_PREVIOUS "$PLACEHOLDER_KEY"
    log "this server used the public placeholder DATA_ENCRYPTION_KEY; the backend moves its data to the new key"
  fi
  store_value DATA_ENCRYPTION_KEY "$(gen_key32)"
  log "generated DATA_ENCRYPTION_KEY"
}

# ensure_secret NAME GENERATOR STATEFUL
ensure_secret() {
  name="$1"
  generator="$2"
  stateful="$3"

  if [ -n "$(printenv "$name" 2>/dev/null || true)" ]; then
    return 0
  fi
  if [ -n "$(stored_value "$name")" ]; then
    return 0
  fi
  if [ "$stateful" = "stateful" ] && database_exists; then
    die "$name is missing but a database already exists. Restore the pantrypulse secrets volume from your backup, or provide $name in .env. Refusing to generate a new value because existing data would become unreadable."
  fi

  value="$($generator)"
  store_value "$name" "$value"
  log "generated $name"
}

gen_hex32() {
  openssl rand -hex 32
}

gen_hex24() {
  openssl rand -hex 24
}

gen_key32() {
  openssl rand -base64 32
}

write_pin() {
  openssl x509 -in "$TLS_DIR/cert.pem" -pubkey -noout \
    | openssl pkey -pubin -outform der \
    | openssl dgst -sha256 -binary \
    | openssl base64 -A > "$TLS_DIR/spki-sha256.txt.tmp"
  mv "$TLS_DIR/spki-sha256.txt.tmp" "$TLS_DIR/spki-sha256.txt"
  openssl x509 -in "$TLS_DIR/cert.pem" -noout -fingerprint -sha256 \
    | sed 's/^.*=//' > "$TLS_DIR/cert-sha256.txt"
}

issue_certificate() {
  san="DNS:pantrypulse.local,DNS:localhost,IP:127.0.0.1"
  for extra in $(printf '%s' "${PANTRYPULSE_TLS_HOSTNAMES:-}" | tr ',' ' '); do
    case "$extra" in
      *[!0-9.]*) san="$san,DNS:$extra" ;;
      *) san="$san,IP:$extra" ;;
    esac
  done

  openssl req -x509 -new -sha256 -days "$TLS_DAYS" \
    -key "$TLS_DIR/key.pem" \
    -subj "/CN=PantryPulse home server" \
    -addext "subjectAltName=$san" \
    -addext "basicConstraints=critical,CA:FALSE" \
    -addext "keyUsage=critical,digitalSignature" \
    -addext "extendedKeyUsage=serverAuth" \
    -out "$TLS_DIR/cert.pem.tmp" 2>/dev/null
  mv "$TLS_DIR/cert.pem.tmp" "$TLS_DIR/cert.pem"
}

ensure_tls() {
  install -d -m 755 "$TLS_DIR"

  # The key is kept across certificate renewals so the Android app's pin
  # (a hash of the public key) stays valid.
  if [ ! -s "$TLS_DIR/key.pem" ]; then
    openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out "$TLS_DIR/key.pem.tmp"
    chmod 600 "$TLS_DIR/key.pem.tmp"
    mv "$TLS_DIR/key.pem.tmp" "$TLS_DIR/key.pem"
    rm -f "$TLS_DIR/cert.pem"
    log "generated TLS key"
  fi

  if [ ! -s "$TLS_DIR/cert.pem" ]; then
    issue_certificate
    log "issued self-signed TLS certificate"
  elif ! openssl x509 -in "$TLS_DIR/cert.pem" -noout -checkend 2592000 >/dev/null; then
    issue_certificate
    log "renewed self-signed TLS certificate (same key, pin unchanged)"
  fi

  write_pin
  log "TLS public key pin (SPKI SHA-256): $(cat "$TLS_DIR/spki-sha256.txt")"
  log "TLS certificate fingerprint (SHA-256): $(cat "$TLS_DIR/cert-sha256.txt")"
}

APP_UID="${PANTRYPULSE_APP_UID:-10001}"
APP_GID="${PANTRYPULSE_APP_GID:-10001}"

install -d -m 700 "$SECRETS_DIR"
touch "$SECRETS_FILE"

replace_placeholder_key
ensure_secret DATA_ENCRYPTION_KEY gen_key32 stateful
ensure_secret POSTGRES_PASSWORD gen_hex24 stateful
ensure_secret JWT_SECRET gen_hex32 stateless
ensure_secret ALTCHA_HMAC_SECRET gen_hex32 stateless
ensure_secret ALTCHA_HMAC_KEY_SECRET gen_hex32 stateless

if [ "${PANTRYPULSE_TLS:-auto}" != "off" ]; then
  ensure_tls
fi

# The backend runs as a non-root user and must be able to read its secrets.
chown -R "$APP_UID:$APP_GID" "$SECRETS_DIR"
chmod 700 "$SECRETS_DIR"
chmod 600 "$SECRETS_FILE"

# Compose files from older versions don't have this volume.
if [ -d "$ERASURES_DIR" ]; then
  chown -R "$APP_UID:$APP_GID" "$ERASURES_DIR"
  chmod 700 "$ERASURES_DIR"
fi

log "ready"
