#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC_DIR="${ROOT_DIR}/src"
RUST_DIR="${SRC_DIR}/RUST"
ECOSYSTEM="${SRC_DIR}/ecosystem.config.cjs"

echo "[pm2_up] root: ${ROOT_DIR}"

if ! command -v pm2 >/dev/null 2>&1; then
  echo "[pm2_up] ERROR: pm2 not found."
  echo "[pm2_up] Install with: npm i -g pm2"
  exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "[pm2_up] ERROR: cargo (Rust) not found."
  exit 1
fi

mkdir -p "${SRC_DIR}/logs"

echo "[pm2_up] building Rust release binaries…"
(
  cd "${RUST_DIR}"
  cargo build --release
)

ONLY_RUST="synthetic_sensory,sensory_cortex,cognitive_labeler,collapse_logger"
ONLY_ALL="${ONLY_RUST},qualia_viewer"
ONLY="${ONLY_RUST}"

if [[ "${ENABLE_PY_VIEWER:-0}" == "1" ]]; then
  echo "[pm2_up] ENABLE_PY_VIEWER=1 (including qualia_viewer)"
  ONLY="${ONLY_ALL}"

  if command -v python3 >/dev/null 2>&1; then
    echo "[pm2_up] ensuring Python deps for qualia_viewer…"
    python3 -m pip install -r "${SRC_DIR}/PYTHON/requirements.txt"
  else
    echo "[pm2_up] WARNING: python3 not found; qualia_viewer may fail."
  fi
else
  echo "[pm2_up] ENABLE_PY_VIEWER=0 (Rust services only)"
fi

if pm2 describe sensory_cortex >/dev/null 2>&1; then
  echo "[pm2_up] reloading PM2 apps…"
  pm2 reload "${ECOSYSTEM}" --only "${ONLY}" --update-env
else
  echo "[pm2_up] starting PM2 apps…"
  pm2 start "${ECOSYSTEM}" --only "${ONLY}"
fi

pm2 save || true
pm2 status

