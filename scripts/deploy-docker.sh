#!/usr/bin/env bash
set -Eeuo pipefail

REPO_URL="${PANTRYPULSE_REPO_URL:-}"
PROJECT_DIR="${PANTRYPULSE_PROJECT_DIR:-}"
BRANCH="${PANTRYPULSE_BRANCH:-}"
HOST_NAME="${PANTRYPULSE_HOST_NAME:-_}"
YES=false
SKIP_INSTALL=false
NO_PULL=false

usage() {
  cat <<'USAGE'
Usage: scripts/deploy-docker.sh [options]

Checks macOS/Linux dependencies, optionally installs missing tools, prepares
PantryPulse, builds Docker images, and starts the Docker Compose stack.

Options:
  --repo-url URL       Clone this GitHub URL if the project is not present.
  --project-dir DIR    Project directory to use or clone into.
  --branch BRANCH      Git branch/tag to checkout after clone or before pull.
  --host HOSTNAME      Public host for NGINX_SERVER_NAME and TRAEFIK_HOST in a newly created .env.
  --yes                Run installers and prompts without asking.
  --skip-install       Only check dependencies; do not install missing tools.
  --no-pull            Do not run git pull when an existing checkout is found.
  -h, --help           Show this help.

Examples:
  ./scripts/deploy-docker.sh --yes
  ./scripts/deploy-docker.sh --repo-url https://github.com/OWNER/PantryPulse.git --project-dir "$HOME/PantryPulse" --yes
  PANTRYPULSE_HOST_NAME=pantrypulse.example.com ./scripts/deploy-docker.sh --yes
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --repo-url)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --repo-url" >&2; usage; exit 2; }
      REPO_URL="$2"
      shift 2
      ;;
    --project-dir)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --project-dir" >&2; usage; exit 2; }
      PROJECT_DIR="$2"
      shift 2
      ;;
    --branch)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --branch" >&2; usage; exit 2; }
      BRANCH="$2"
      shift 2
      ;;
    --host)
      [[ $# -ge 2 && -n "${2:-}" ]] || { echo "Missing value for --host" >&2; usage; exit 2; }
      HOST_NAME="$2"
      shift 2
      ;;
    --yes)
      YES=true
      shift
      ;;
    --skip-install)
      SKIP_INSTALL=true
      shift
      ;;
    --no-pull)
      NO_PULL=true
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
SCRIPT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
OS_NAME="$(uname -s | tr '[:upper:]' '[:lower:]')"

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

confirm() {
  if [[ "$YES" == true ]]; then
    return 0
  fi
  local prompt="$1"
  local answer
  read -r -p "$prompt [y/N] " answer
  [[ "$answer" == "y" || "$answer" == "Y" || "$answer" == "yes" || "$answer" == "YES" ]]
}

run_root() {
  if [[ "$(id -u)" == "0" ]]; then
    "$@"
  elif have sudo; then
    sudo "$@"
  else
    die "This step needs sudo/root: $*"
  fi
}

install_homebrew() {
  if have brew; then
    return 0
  fi
  [[ "$SKIP_INSTALL" == false ]] || die "Homebrew is required to install missing macOS dependencies."
  confirm "Install Homebrew from brew.sh?" || die "Homebrew is required to continue."
  /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
  if [[ -x /opt/homebrew/bin/brew ]]; then
    eval "$(/opt/homebrew/bin/brew shellenv)"
  elif [[ -x /usr/local/bin/brew ]]; then
    eval "$(/usr/local/bin/brew shellenv)"
  fi
}

install_linux_packages() {
  local packages=("$@")
  [[ "$SKIP_INSTALL" == false ]] || die "Missing packages: ${packages[*]}"
  confirm "Install missing Linux packages: ${packages[*]}?" || die "Missing packages: ${packages[*]}"

  if have apt-get; then
    run_root apt-get update
    run_root apt-get install -y "${packages[@]}"
  elif have dnf; then
    run_root dnf install -y "${packages[@]}"
  elif have yum; then
    run_root yum install -y "${packages[@]}"
  elif have pacman; then
    run_root pacman -Sy --needed --noconfirm "${packages[@]}"
  elif have zypper; then
    run_root zypper install -y "${packages[@]}"
  else
    die "No supported package manager found. Install these manually: ${packages[*]}"
  fi
}

ensure_git() {
  if have git; then
    return 0
  fi
  log "Git is missing."
  case "$OS_NAME" in
    darwin*)
      install_homebrew
      brew install git
      ;;
    linux*)
      install_linux_packages git
      ;;
    *)
      die "Unsupported OS for this script: $OS_NAME"
      ;;
  esac
  have git || die "Git install did not make git available on PATH."
}

ensure_curl_and_openssl() {
  local missing=()
  have curl || missing+=(curl)
  have openssl || missing+=(openssl)
  if [[ "${#missing[@]}" -eq 0 ]]; then
    return 0
  fi
  log "Missing helper tools: ${missing[*]}"
  case "$OS_NAME" in
    darwin*)
      install_homebrew
      for package in "${missing[@]}"; do
        brew install "$package"
      done
      ;;
    linux*)
      install_linux_packages "${missing[@]}"
      ;;
    *)
      die "Unsupported OS for this script: $OS_NAME"
      ;;
  esac
}

install_docker_linux() {
  [[ "$SKIP_INSTALL" == false ]] || die "Docker is missing."
  confirm "Install Docker Engine using Docker's official Linux installer?" || die "Docker is required."
  have curl || install_linux_packages curl
  curl -fsSL https://get.docker.com -o /tmp/get-docker.sh
  run_root sh /tmp/get-docker.sh
  rm -f /tmp/get-docker.sh
  if have systemctl; then
    run_root systemctl enable --now docker || true
  fi
  if [[ "$(id -u)" != "0" ]]; then
    run_root usermod -aG docker "$USER" || true
    warn "If Docker still requires sudo, log out and back in so the docker group applies."
  fi
}

install_docker_macos() {
  [[ "$SKIP_INSTALL" == false ]] || die "Docker is missing."
  install_homebrew
  confirm "Install Docker Desktop for macOS with Homebrew Cask?" || die "Docker is required."
  brew install --cask docker
  open -a Docker || true
}

ensure_docker() {
  if have docker && (docker compose version >/dev/null 2>&1 || have docker-compose); then
    return 0
  fi

  log "Docker or Docker Compose is missing."
  case "$OS_NAME" in
    darwin*)
      install_docker_macos
      ;;
    linux*)
      install_docker_linux
      ;;
    *)
      die "Unsupported OS for this script: $OS_NAME"
      ;;
  esac

  have docker || die "Docker install did not make docker available on PATH."
}

wait_for_docker() {
  if docker info >/dev/null 2>&1; then
    return 0
  fi

  log "Waiting for Docker daemon."
  case "$OS_NAME" in
    darwin*)
      open -a Docker >/dev/null 2>&1 || true
      ;;
    linux*)
      if have systemctl; then
        run_root systemctl start docker || true
      fi
      ;;
  esac

  for _ in $(seq 1 60); do
    if docker info >/dev/null 2>&1; then
      return 0
    fi
    sleep 2
  done

  die "Docker daemon is not reachable. Start Docker, then rerun this script."
}

compose() {
  if docker compose version >/dev/null 2>&1; then
    docker compose "$@"
  elif have docker-compose; then
    docker-compose "$@"
  else
    die "Docker Compose is not available."
  fi
}

ensure_traefik_network() {
  if docker network inspect traefik >/dev/null 2>&1; then
    return 0
  fi

  log "Creating Docker network 'traefik' for Compose."
  docker network create traefik >/dev/null
}

default_project_dir() {
  if [[ -f "$SCRIPT_ROOT/docker-compose.yml" ]]; then
    printf '%s\n' "$SCRIPT_ROOT"
  else
    printf '%s\n' "$PWD/PantryPulse"
  fi
}

prepare_project() {
  if [[ -z "$PROJECT_DIR" ]]; then
    PROJECT_DIR="$(default_project_dir)"
  fi

  if [[ -f "$PROJECT_DIR/docker-compose.yml" ]]; then
    log "Using project at $PROJECT_DIR"
    if [[ -d "$PROJECT_DIR/.git" && "$NO_PULL" == false ]]; then
      if [[ -n "$BRANCH" ]]; then
        git -C "$PROJECT_DIR" fetch origin "$BRANCH"
        git -C "$PROJECT_DIR" checkout "$BRANCH"
        git -C "$PROJECT_DIR" pull --ff-only origin "$BRANCH"
      else
        git -C "$PROJECT_DIR" pull --ff-only || warn "git pull failed; continuing with local checkout."
      fi
    fi
    return 0
  fi

  [[ -n "$REPO_URL" ]] || die "Project not found at $PROJECT_DIR. Pass --repo-url https://github.com/OWNER/PantryPulse.git."
  log "Cloning $REPO_URL into $PROJECT_DIR"
  mkdir -p "$(dirname "$PROJECT_DIR")"
  git clone "$REPO_URL" "$PROJECT_DIR"
  if [[ -n "$BRANCH" ]]; then
    git -C "$PROJECT_DIR" checkout "$BRANCH"
  fi
}

random_hex() {
  openssl rand -hex "$1"
}

random_base64() {
  openssl rand -base64 "$1"
}

set_env_value() {
  local file="$1"
  local key="$2"
  local value="$3"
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
  ' "$file" > "$tmp"
  mv "$tmp" "$file"
}

get_env_value() {
  sed -n "s/^$2=//p" "$1" | head -n 1
}

# Writes COMPOSE_FILE to .env, so later plain `docker compose` commands use the
# same variant. Older .env files have no COMPOSE_FILE: back then Traefik support
# was part of docker-compose.yml, so those installs keep the Traefik variant.
select_compose_files() {
  local env_file="$1" variant="$2"
  if [[ -n "$(get_env_value "$env_file" COMPOSE_FILE)" ]]; then
    return 0
  fi
  log "Using docker-compose.yml with docker-compose.$variant.yml (saved as COMPOSE_FILE in .env)."
  set_env_value "$env_file" COMPOSE_FILE "docker-compose.yml:docker-compose.$variant.yml"
}

prepare_env() {
  local env_file="$PROJECT_DIR/.env"
  if [[ -f "$env_file" ]]; then
    log "Using existing .env. Existing secrets were not changed."
    if [[ -n "$(get_env_value "$env_file" LOCAL_FRONTEND_PORT)" ]]; then
      select_compose_files "$env_file" traefik
    else
      select_compose_files "$env_file" build
    fi
    return 0
  fi

  log "Creating .env with generated local secrets."
  cp "$PROJECT_DIR/.env.example" "$env_file"

  local postgres_password jwt_secret data_key altcha_secret altcha_key public_host
  postgres_password="$(random_hex 24)"
  jwt_secret="$(random_hex 32)"
  data_key="$(random_base64 32)"
  altcha_secret="$(random_hex 32)"
  altcha_key="$(random_hex 32)"
  public_host="$HOST_NAME"
  local variant=traefik
  if [[ -z "$public_host" || "$public_host" == "_" ]]; then
    public_host="pantrypulse.gramzon.no"
    variant=build
  fi

  set_env_value "$env_file" APP_MODE production
  set_env_value "$env_file" POSTGRES_PASSWORD "$postgres_password"
  set_env_value "$env_file" DATABASE_URL "postgres://pantrypulse:${postgres_password}@postgres:5432/pantrypulse"
  set_env_value "$env_file" JWT_SECRET "$jwt_secret"
  set_env_value "$env_file" DATA_ENCRYPTION_KEY "$data_key"
  set_env_value "$env_file" ALTCHA_HMAC_SECRET "$altcha_secret"
  set_env_value "$env_file" ALTCHA_HMAC_KEY_SECRET "$altcha_key"
  set_env_value "$env_file" ALLOW_PUBLIC_REGISTRATION false
  set_env_value "$env_file" REGISTRATION_MODE first_user_then_invite
  set_env_value "$env_file" PANTRYPULSE_BIND 127.0.0.1
  set_env_value "$env_file" PANTRYPULSE_HTTP_PORT 3000
  set_env_value "$env_file" PANTRYPULSE_HTTPS_PORT 3443
  set_env_value "$env_file" NGINX_SERVER_NAME "$public_host"
  set_env_value "$env_file" TRAEFIK_HOST "$public_host"
  set_env_value "$env_file" TRAEFIK_CERTRESOLVER letsencrypt
  select_compose_files "$env_file" "$variant"

  warn "Back up $env_file and DATA_ENCRYPTION_KEY. Losing DATA_ENCRYPTION_KEY makes encrypted data unrecoverable."
}

deploy_stack() {
  log "Building and starting Docker Compose stack."
  cd "$PROJECT_DIR"
  compose build
  compose up --build -d
  compose ps
}

# The address the frontend is published on, whichever variable set it.
local_url() {
  local port
  port="$(compose port frontend 80 2>/dev/null | head -n 1 | sed 's/.*://')"
  printf 'http://127.0.0.1:%s' "${port:-3000}"
}

check_health() {
  if ! have curl; then
    warn "curl is unavailable; skipping HTTP health checks."
    return 0
  fi

  local url
  url="$(local_url)"
  log "Checking backend API proxy and frontend health at $url."
  for _ in $(seq 1 30); do
    if curl -fsS "$url/api/health/live" >/dev/null 2>&1; then
      break
    fi
    sleep 2
  done

  curl -fsS "$url/api/health/live" >/dev/null || warn "Backend API proxy health check failed."
  curl -fsS "$url/" >/dev/null || warn "Frontend HTTP check failed."
}

main() {
  ensure_git
  ensure_curl_and_openssl
  ensure_docker
  wait_for_docker
  prepare_project
  prepare_env
  ensure_traefik_network
  deploy_stack
  check_health

  log "PantryPulse deploy finished."
  printf 'Frontend: %s\n' "$(local_url)"
  printf 'API:      %s/api\n' "$(local_url)"
}

main "$@"
