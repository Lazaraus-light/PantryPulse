#!/usr/bin/env bash
set -Eeuo pipefail

APP_DIR="${PANTRYPULSE_DEPLOY_PATH:-/opt/pantrypulse}"
REPO_URL="${PANTRYPULSE_REPO_URL:-https://github.com/lazaraus-light/PantryPulse.git}"
BRANCH="${PANTRYPULSE_BRANCH:-main}"
HOST_NAME="${PANTRYPULSE_HOST_NAME:-pantrypulse.gramzon.no}"
IMAGE_TAG="${PANTRYPULSE_IMAGE_TAG:-github}"
SOURCE_DIR="$APP_DIR/source"
RUNTIME_DIR="$APP_DIR/runtime"
ENV_FILE="$RUNTIME_DIR/pantrypulse.k3s.env"
BACKEND_IMAGE="pantrypulse-backend:${IMAGE_TAG}"
FRONTEND_IMAGE="pantrypulse-frontend:${IMAGE_TAG}"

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

build_images() {
  log "Building k3s images."
  docker build -t "$BACKEND_IMAGE" "$SOURCE_DIR/backend"
  docker build --build-arg VITE_API_BASE_URL=/api -t "$FRONTEND_IMAGE" "$SOURCE_DIR/frontend"
}

import_images() {
  local backend_tar="$RUNTIME_DIR/pantrypulse-backend-${IMAGE_TAG}.tar"
  local frontend_tar="$RUNTIME_DIR/pantrypulse-frontend-${IMAGE_TAG}.tar"

  install -d -m 700 "$RUNTIME_DIR"
  docker save "$BACKEND_IMAGE" -o "$backend_tar"
  docker save "$FRONTEND_IMAGE" -o "$frontend_tar"

  log "Importing images into k3s."
  if have k3s; then
    if k3s ctr images import "$backend_tar" "$frontend_tar"; then
      return 0
    fi
    if have sudo; then
      sudo k3s ctr images import "$backend_tar" "$frontend_tar"
      return 0
    fi
  fi

  if have ctr; then
    ctr images import "$backend_tar" "$frontend_tar"
    return 0
  fi

  die "Could not import images. Install k3s/ctr or allow passwordless sudo k3s ctr images import."
}

deploy_manifest() {
  local kubectl_args=()

  if [[ -n "${PANTRYPULSE_KUBECTL:-}" ]]; then
    kubectl_args=(--kubectl "$PANTRYPULSE_KUBECTL")
  elif have k3s && ! k3s kubectl version --client >/dev/null 2>&1 && have sudo; then
    kubectl_args=(--kubectl "sudo k3s kubectl")
  fi

  log "Rendering and applying k3s manifest."
  "$SOURCE_DIR/scripts/create-env-and-k3s.sh" \
    --env-file "$ENV_FILE" \
    --host "$HOST_NAME" \
    --backend-image "$BACKEND_IMAGE" \
    --frontend-image "$FRONTEND_IMAGE" \
    "${kubectl_args[@]}"
}

require_commands
sync_source
build_images
import_images
deploy_manifest

log "k3s deployment finished."
