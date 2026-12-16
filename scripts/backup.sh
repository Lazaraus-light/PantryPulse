#!/bin/sh
# Backs up the database. Run it in the directory with docker-compose.yml:
#
#   scripts/backup.sh [DIRECTORY]          (default: ./backups)
#
# For k3s: PANTRYPULSE_RUNTIME=k3s scripts/backup.sh [DIRECTORY]
#
# The data and the keys of the accounts go into separate files. Key files are
# deleted after 30 days, so that an account someone deletes can't be read from
# a backup after that. Data files are never deleted. An older data file can be
# restored with a newer key file; accounts deleted in between stay unreadable.
#
# DATA_ENCRYPTION_KEY is not in the backup. Keep a copy of it somewhere else.
set -eu

BACKUP_DIR="${1:-backups}"
NAMESPACE="${PANTRYPULSE_NAMESPACE:-pantrypulse}"
KEY_COLUMNS="id, scope, user_id, household_id, root_id, wrapped_key, created_at, rewrapped_at"

in_container() {
  service="$1"
  shift
  if [ "${PANTRYPULSE_RUNTIME:-compose}" = k3s ]; then
    case "$service" in
      postgres) kubectl -n "$NAMESPACE" exec statefulset/postgres -- sh -c "$1" ;;
      *) kubectl -n "$NAMESPACE" exec "deployment/$service" -- sh -c "$1" ;;
    esac
  else
    docker compose exec -T "$service" sh -c "$1" < /dev/null
  fi
}

# The variables are set inside the container.
# shellcheck disable=SC2016
CONNECT='-U "$POSTGRES_USER" -d "$POSTGRES_DB"'

umask 077
mkdir -p "$BACKUP_DIR"
name="$BACKUP_DIR/pantrypulse-$(date -u +%Y%m%dT%H%M%SZ)"
trap 'rm -f "$name".*.tmp' EXIT

has_keys="$(in_container postgres "psql $CONNECT -XAtc \"SELECT to_regclass('public.data_keys') IS NOT NULL\"")"
if [ "$has_keys" = t ]; then
  data="$name-data.sql"
  in_container postgres "pg_dump $CONNECT --exclude-table-data=public.data_keys" > "$name.data.tmp"
  in_container postgres "psql $CONNECT -Xc 'COPY public.data_keys ($KEY_COLUMNS) TO STDOUT'" > "$name.keys.tmp"
  if [ ! -s "$name.keys.tmp" ]; then
    echo "ERROR: the database has no keys; nothing was backed up." >&2
    exit 1
  fi
else
  data="$name-full.sql"
  in_container postgres "pg_dump $CONNECT" > "$name.data.tmp"
fi
gzip -c "$name.data.tmp" > "$name.gz.tmp"
mv "$name.gz.tmp" "$data.gz"
echo "Data: $data.gz"

if [ "$has_keys" != t ]; then
  echo "This server runs a version without separate keys. Anyone with DATA_ENCRYPTION_KEY can read"
  echo "this file, including accounts deleted later. Delete it within 30 days after upgrading."
  exit 0
fi
mv "$name.keys.tmp" "$name-keys.txt"
echo "Keys: $name-keys.txt (deleted by this script after 30 days)"

# Accounts that were deleted. Entries are only ever added.
record="$BACKUP_DIR/erased-users"
in_container backend 'cat /erasures/erased-users 2>/dev/null || true' > "$name.record.tmp"
touch "$record"
awk '!seen[$0]++' "$record" "$name.record.tmp" > "$name.merged.tmp"
mv "$name.merged.tmp" "$record"

find "$BACKUP_DIR" -maxdepth 1 -name 'pantrypulse-*-keys.txt' -mtime +29 -exec rm -f {} +
