#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TARGET_DIR="${SCRIPT_DIR}/../desktop/src-tauri/binaries"
mkdir -p "${TARGET_DIR}"

DEST="${TARGET_DIR}/aria2c-x86_64-unknown-linux-gnu"
if [ -f "${DEST}" ]; then
  echo "aria2c sidecar already present: ${DEST}"
  exit 0
fi

URL="https://github.com/abcfy2/aria2-static-build/releases/download/1.37.0/aria2-x86_64-linux-musl_static.zip"
TMP_ZIP="$(mktemp --suffix=.zip)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_ZIP}" "${TMP_DIR}"' EXIT

echo "Downloading static aria2 1.37.0 (linux-x86_64)..."
curl -fsSL "${URL}" -o "${TMP_ZIP}"
unzip -q "${TMP_ZIP}" -d "${TMP_DIR}"
BIN="$(find "${TMP_DIR}" -type f -name "aria2c" | head -n 1)"
if [ -z "${BIN}" ]; then
  echo "ERROR: aria2c binary not found in archive" >&2
  exit 1
fi
cp "${BIN}" "${DEST}"
chmod +x "${DEST}"
echo "Installed aria2c sidecar -> ${DEST}"
