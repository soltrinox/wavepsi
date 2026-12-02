#!/usr/bin/env bash
set -euo pipefail

if ! command -v pm2 >/dev/null 2>&1; then
  echo "[pm2_down] pm2 not found; nothing to do."
  exit 0
fi

pm2 stop sensory_cortex cognitive_labeler collapse_logger qualia_viewer >/dev/null 2>&1 || true
pm2 delete sensory_cortex cognitive_labeler collapse_logger qualia_viewer >/dev/null 2>&1 || true
pm2 status

