#!/usr/bin/env bash
set -Eeuo pipefail

REPO="${PANTRYPULSE_GITHUB_REPO:-lazaraus-light/PantryPulse}"
ENV_FILE="${PANTRYPULSE_ENV_FILE:-.env}"
DRY_RUN=false

usage() {
  cat <<'USAGE'
Usage: scripts/sync-github-secrets.sh [options]

Reads selected production runtime secrets from a local .env file and writes them
to GitHub Actions repository secrets with gh.

Options:
  --repo OWNER/REPO    GitHub repository. Defaults to lazaraus-light/PantryPulse.
  --env-file PATH      Local env file to read. Defaults to .env.
  --dry-run            Validate inputs and print secret names without setting them.
  -h, --help           Show this help.

Required .env keys:
  POSTGRES_PASSWORD
  JWT_SECRET
  DATA_ENCRYPTION_KEY
  ALTCHA_HMAC_SECRET
  ALTCHA_HMAC_KEY_SECRET
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --repo)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --repo" >&2; usage; exit 2; }
      REPO="$2"
      shift 2
      ;;
    --env-file)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --env-file" >&2; usage; exit 2; }
      ENV_FILE="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=true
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

case "$ENV_FILE" in
  /*) ;;
  *) ENV_FILE="$PROJECT_ROOT/$ENV_FILE" ;;
esac

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

have() {
  command -v "$1" >/dev/null 2>&1
}

get_env_value() {
  local key="$1"
  awk -F= -v key="$key" '
    $1 == key {
      sub(/^[^=]*=/, "")
      print
      found = 1
      exit
    }
    END {
      if (!found) exit 1
    }
  ' "$ENV_FILE" 2>/dev/null || true
}

require_secret_value() {
  local key="$1"
  local value
  value="$(get_env_value "$key")"

  [[ -n "$value" ]] || die "$key is missing from $ENV_FILE"

  case "$key:$value" in
    POSTGRES_PASSWORD:pantrypulse|\
    JWT_SECRET:change-me-to-a-long-random-secret|\
    JWT_SECRET:dev-change-me|\
    DATA_ENCRYPTION_KEY:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=)
      die "$key in $ENV_FILE still has a placeholder value"
      ;;
  esac

  printf '%s' "$value"
}

set_github_secret() {
  local key="$1"
  local value
  value="$(require_secret_value "$key")"

  if [[ "$DRY_RUN" == true ]]; then
    printf 'Would set GitHub secret: %s\n' "$key"
    return 0
  fi

  printf '%s' "$value" | gh secret set "$key" --repo "$REPO" >/dev/null
  printf 'Set GitHub secret: %s\n' "$key"
}

[[ -f "$ENV_FILE" ]] || die "Missing $ENV_FILE. Create one with: scripts/create-env-and-compose.sh --env-file .env.production --host pantrypulse.gramzon.no --env-only"
have gh || die "GitHub CLI is not installed. Install gh or add secrets manually in GitHub."

if [[ "$DRY_RUN" != true ]]; then
  gh auth status -h github.com >/dev/null
fi

set_github_secret POSTGRES_PASSWORD
set_github_secret JWT_SECRET
set_github_secret DATA_ENCRYPTION_KEY
set_github_secret ALTCHA_HMAC_SECRET
set_github_secret ALTCHA_HMAC_KEY_SECRET

if [[ "$DRY_RUN" == true ]]; then
  printf 'Dry run complete for %s using %s.\n' "$REPO" "$ENV_FILE"
else
  printf 'GitHub secrets updated for %s.\n' "$REPO"
fi
