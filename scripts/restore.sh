#!/bin/sh
# Replaces this server's database with a backup. Run it in the directory with
# docker-compose.yml:
#
#   scripts/restore.sh DATA_FILE [KEY_FILE]
#
# For k3s: PANTRYPULSE_RUNTIME=k3s scripts/restore.sh DATA_FILE [KEY_FILE]
#
# DATA_FILE is from scripts/backup.sh, or a plain pg_dump (.sql or .sql.gz).
# KEY_FILE defaults to the newest key file next to it. The server must use the
# same DATA_ENCRYPTION_KEY as when the backup was made.
#
# Accounts deleted since the backup are erased again before the server accepts
# logins. If the restore fails, the database stays as it was.
set -eu

NAMESPACE="${PANTRYPULSE_NAMESPACE:-pantrypulse}"
KEY_COLUMNS="id, scope, user_id, household_id, root_id, wrapped_key, created_at, rewrapped_at"

die() {
  echo "ERROR: $*" >&2
  exit 1
}

k3s() {
  [ "${PANTRYPULSE_RUNTIME:-compose}" = k3s ]
}

kube() {
  kubectl -n "$NAMESPACE" "$@"
}

case $# in
  1 | 2) ;;
  *) die "usage: scripts/restore.sh DATA_FILE [KEY_FILE]" ;;
esac
data="$1"
keys="${2:-}"
[ -f "$data" ] || die "$data does not exist"
dir="$(dirname "$data")"

read_data() {
  case "$data" in
    *.gz) gunzip -c "$data" ;;
    *) cat "$data" ;;
  esac
}

case "$data" in
  *.gz) gzip -t "$data" || die "$data is damaged" ;;
esac
read_data | tail -n 10 | grep -q '^-- PostgreSQL database dump complete' || die "$data is not a complete backup"

case "$data" in
  *-data.sql.gz | *-data.sql)
    if [ -z "$keys" ]; then
      # The names sort by date.
      keys="$(find "$dir" -maxdepth 1 -name 'pantrypulse-*-keys.txt' | sort | tail -n 1)"
      [ -n "$keys" ] || die "there is no key file in $dir; add it as the second argument"
    fi
    ;;
esac
if [ -n "$keys" ]; then
  [ -s "$keys" ] || die "$keys does not exist or is empty"
fi

echo "Data: $data"
echo "Keys: ${keys:-in the data file}"
if [ "${PANTRYPULSE_RESTORE_CONFIRM:-}" != RESTORE ]; then
  printf 'This replaces ALL data on this server. Type RESTORE to continue: '
  read -r answer
  [ "$answer" = RESTORE ] || die "cancelled; nothing was changed"
fi

# Before the database is replaced: the accounts that must not come back.
deleted="$(grep -Esx '[0-9a-f]{64}' "$dir/erased-users" || true)"
if [ -n "$deleted" ]; then
  add_record='[ -d /erasures ] && cat >> /erasures/erased-users'
  if k3s; then
    printf '%s\n' "$deleted" | kube exec -i deployment/backend -- sh -c "$add_record"
  else
    printf '%s\n' "$deleted" | docker compose run --rm -T --no-deps --entrypoint sh backend -c "$add_record"
  fi || die "could not copy the list of deleted accounts to the server; nothing was restored"
fi

start_backend() {
  if k3s; then
    kube scale deployment/backend --replicas=1
  else
    docker compose start backend
  fi
}

if k3s; then
  kube scale deployment/backend --replicas=0
  kube wait --for=delete pod -l app.kubernetes.io/component=backend --timeout=120s
else
  docker compose stop backend
fi

restore_sql() {
  echo 'SET client_min_messages = warning;'
  echo 'DROP SCHEMA public CASCADE;'
  echo 'CREATE SCHEMA public AUTHORIZATION pg_database_owner;'
  echo 'GRANT USAGE ON SCHEMA public TO PUBLIC;'
  read_data
  [ -n "$keys" ] || return 0
  # The key file can be newer, with keys of accounts that aren't in the data.
  echo 'CREATE TEMP TABLE restored_keys (LIKE public.data_keys);'
  echo "COPY restored_keys ($KEY_COLUMNS) FROM STDIN;"
  cat "$keys"
  echo '\.'
  echo "INSERT INTO public.data_keys ($KEY_COLUMNS) SELECT $KEY_COLUMNS FROM restored_keys k
    WHERE (k.user_id IS NULL OR EXISTS (SELECT 1 FROM public.users u WHERE u.id = k.user_id))
      AND (k.household_id IS NULL OR EXISTS (SELECT 1 FROM public.households h WHERE h.id = k.household_id));"
}

# shellcheck disable=SC2016
psql='psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Xq -v ON_ERROR_STOP=1 --single-transaction -f - > /dev/null'
if k3s; then
  restore_sql | kube exec -i statefulset/postgres -- sh -c "$psql"
else
  restore_sql | docker compose exec -T postgres sh -c "$psql"
fi || {
  start_backend
  die "the restore failed and the database was not changed"
}

start_backend
echo "Restored. The server starts after it has checked the data."
