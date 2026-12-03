#!/usr/bin/env bash
set -euo pipefail

# Downloads the official Rclone binary for the current macOS architecture
# into src-tauri/binaries/ with Tauri's target-triple naming convention.

RCLONE_VERSION="${RCLONE_VERSION:-1.68.2}"
ARCH="$(uname -m)"

case "$ARCH" in
  arm64)
    RCLONE_ARCH="osx-arm64"
    TAURI_TRIPLE="aarch64-apple-darwin"
    ;;
  x86_64)
    RCLONE_ARCH="osx-amd64"
    TAURI_TRIPLE="x86_64-apple-darwin"
    ;;
  *)
    echo "Unsupported architecture: $ARCH" >&2
    exit 1
    ;;
esac

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BIN_DIR="$ROOT_DIR/src-tauri/binaries"
mkdir -p "$BIN_DIR"

ZIP_NAME="rclone-v${RCLONE_VERSION}-${RCLONE_ARCH}.zip"
URL="https://downloads.rclone.org/v${RCLONE_VERSION}/${ZIP_NAME}"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading rclone v${RCLONE_VERSION} (${RCLONE_ARCH})..."
curl -fsSL "$URL" -o "$TMP_DIR/$ZIP_NAME"
curl -fsSL "https://downloads.rclone.org/v${RCLONE_VERSION}/SHA256SUMS" -o "$TMP_DIR/SHA256SUMS"

(cd "$TMP_DIR" && grep " ${ZIP_NAME}$" SHA256SUMS | shasum -a 256 -c -)

unzip -q "$TMP_DIR/$ZIP_NAME" -d "$TMP_DIR/extract"
cp "$TMP_DIR/extract/rclone-v${RCLONE_VERSION}-${RCLONE_ARCH}/rclone" "$BIN_DIR/rclone-${TAURI_TRIPLE}"
chmod +x "$BIN_DIR/rclone-${TAURI_TRIPLE}"

echo "Installed verified sidecar: $BIN_DIR/rclone-${TAURI_TRIPLE}"
"$BIN_DIR/rclone-${TAURI_TRIPLE}" version
