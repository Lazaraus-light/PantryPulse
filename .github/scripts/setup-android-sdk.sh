#!/usr/bin/env bash
# Prepares an Android SDK on runners that don't have one, such as Gitea's
# runner image. GitHub's images include the SDK, so there it does nothing.
# Gradle downloads the platform and build tools it needs by itself.
set -Eeuo pipefail

# Version 19. Newer tools no longer have --licenses, which Gradle needs to be
# allowed to download packages.
TOOLS_VERSION=13114758
TOOLS_SHA256=7ec965280a073311c339e571cd5de778b9975026cfcbe79f2b1cdcb1e15317ee

if [[ -n "${ANDROID_HOME:-}" && -d "$ANDROID_HOME" ]]; then
  echo "Using the Android SDK in $ANDROID_HOME"
  exit 0
fi

sdk="$HOME/android-sdk"
archive="$(mktemp)"
curl -fsSL --retry 3 -o "$archive" \
  "https://dl.google.com/android/repository/commandlinetools-linux-${TOOLS_VERSION}_latest.zip"
echo "$TOOLS_SHA256  $archive" | sha256sum --check --quiet
mkdir -p "$sdk/cmdline-tools"
unzip -q "$archive" -d "$sdk/cmdline-tools"
mv "$sdk/cmdline-tools/cmdline-tools" "$sdk/cmdline-tools/latest"
rm -f "$archive"
# `yes` is stopped by a closed pipe once every license is accepted.
(yes || true) | "$sdk/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$sdk" --licenses > /dev/null
echo "ANDROID_HOME=$sdk" >> "$GITHUB_ENV"

# Google's Linux build tools are x86-64 only. On ARM they run through the
# host's emulation, but need the x86-64 system libraries.
if [[ "$(uname -m)" == "aarch64" ]]; then
  as_root=()
  [[ "$(id -u)" == "0" ]] || as_root=(sudo)
  # shellcheck source=/dev/null
  codename="$(. /etc/os-release && echo "$VERSION_CODENAME")"
  "${as_root[@]}" dpkg --add-architecture amd64
  "${as_root[@]}" sed -i 's/^Types: deb$/&\nArchitectures: arm64/' /etc/apt/sources.list.d/ubuntu.sources
  "${as_root[@]}" tee /etc/apt/sources.list.d/amd64.sources > /dev/null <<EOF
Types: deb
Architectures: amd64
URIs: http://archive.ubuntu.com/ubuntu/
Suites: $codename $codename-updates $codename-security
Components: main
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
EOF
  "${as_root[@]}" apt-get update -q
  "${as_root[@]}" apt-get install -qy --no-install-recommends libc6:amd64 libstdc++6:amd64 zlib1g:amd64
fi
