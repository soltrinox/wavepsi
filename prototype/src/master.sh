#!/usr/bin/env bash
set -euo pipefail

# master.sh - one entrypoint to build/run/inspect the WavePSI stack.
#
# Quick start:
#   ./master.sh up                 # Rust services under PM2
#   ./master.sh up --viewer        # Rust + viewer under PM2 (daemon)
#   ./master.sh viewer             # viewer in foreground (current terminal)
#   ./master.sh synthetic-generate # generate 6D synthetic session data
#   ./master.sh synthetic-viewer   # loop synthetic session into the viewer
#   ./master.sh viewer-open        # open viewer in a new macOS Terminal window
#   ./master.sh down
#   ./master.sh status
#   ./master.sh logs

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC_DIR="${ROOT_DIR}/src"
PY_DIR="${SRC_DIR}/PYTHON"
SYN_DIR="${PY_DIR}/synthetic_data"
SYN_FILE_DEFAULT="${SYN_DIR}/qualia_session_6d.npz"

# Default to interactive menu if no command is provided.
cmd="${1:-menu}"
shift || true

usage() {
  cat <<'EOF'
Usage:
  ./master.sh <command> [options]

Commands:
  build                 Build all Rust binaries and Python dependencies
  up [--viewer]         Build + start/reload stack with PM2 (default: Rust only)
  down                  Stop + delete PM2 processes for this stack
  status                Show PM2 status
  logs [name]           Tail PM2 logs (all or a specific app name)
  viewer                Run qualia_viewer in foreground (interactive window)
  synthetic-generate    Generate a 5 min @ 10Hz 6D synthetic session file
  synthetic-viewer      Run qualia_viewer looping the synthetic session (foreground)
  viewer-open           Launch qualia_viewer in a new macOS Terminal window
  viewer-daemon         Start/reload only the viewer under PM2 (daemon)
  clean-logs            Remove local logs (src/logs/*)
  menu                  Interactive CLI menu
  help                  Show this help

Tensor Stream Visualizers (watch synthetic_sensory stream):
  tensor-tail           Stream each tensor as it's created (foreground)
  tensor-tail-quiet     One line per frame (compact output)
  tensor-tail-json      JSON output (for piping to jq, etc.)
  tensor-grid           Numeric grid display of tensor values
  sensory-viewer        ASCII heatmap visualization

Examples:
  ./master.sh up
  ./master.sh up --viewer
  ./master.sh logs sensory_cortex
  ./master.sh viewer
  ./master.sh tensor-tail
  ./master.sh tensor-grid
  ./master.sh synthetic-generate
  ./master.sh synthetic-viewer
  ./master.sh viewer-open
EOF
}

need() {
  local bin="$1"
  if ! command -v "${bin}" >/dev/null 2>&1; then
    echo "[master] ERROR: missing '${bin}' in PATH"
    exit 1
  fi
}

ensure_python_deps() {
  need python3
  echo "[master] installing Python deps (if needed)…"
  python3 -m pip install -r "${PY_DIR}/requirements.txt"
}

run_viewer_foreground() {
  ensure_python_deps
  echo "[master] starting qualia_viewer (foreground)…"
  exec python3 "${PY_DIR}/qualia_viewer.py" --sub tcp://127.0.0.1:5555
}

run_viewer_new_terminal() {
  need osascript
  # Open a new Terminal window and run viewer there. This keeps master.sh free.
  local cmd="cd \"${SRC_DIR}\" && ./master.sh viewer"
  osascript >/dev/null <<EOF
tell application "Terminal"
  activate
  do script "${cmd//\"/\\\"}"
end tell
EOF
  echo "[master] launched viewer in new Terminal window"
}

run_synth_generate() {
  ensure_python_deps
  mkdir -p "${SYN_DIR}"
  echo "[master] generating synthetic session (5min @ 10Hz)…"
  python3 "${PY_DIR}/generate_synthetic_session.py" --out_dir "synthetic_data" --duration_sec 300 --sample_rate_hz 10 --seed 1337
  echo "[master] synthetic dataset ready: ${SYN_FILE_DEFAULT}"
}

run_synth_viewer_foreground() {
  ensure_python_deps
  if [[ ! -f "${SYN_FILE_DEFAULT}" ]]; then
    echo "[master] synthetic dataset not found, generating it now…"
    run_synth_generate
  fi
  echo "[master] starting qualia_viewer (synthetic loop, foreground)…"
  exec python3 "${PY_DIR}/qualia_viewer.py" --synthetic "${SYN_FILE_DEFAULT}" --trail 150
}

# ─────────────────────────────────────────────────────────────────────────────
# Tensor Visualization Tools (for watching synthetic_sensory stream)
# ─────────────────────────────────────────────────────────────────────────────

run_tensor_tail() {
  ensure_python_deps
  local opts="${1:-}"
  # synthetic_sensory publishes on port 5557
  echo "[master] starting tensor_tail (streaming sensory data from tcp://127.0.0.1:5557)…"
  if [[ -n "${opts}" ]]; then
    exec python3 "${PY_DIR}/tensor_tail.py" --sub-addr tcp://127.0.0.1:5557 ${opts}
  else
    exec python3 "${PY_DIR}/tensor_tail.py" --sub-addr tcp://127.0.0.1:5557
  fi
}

run_tensor_grid_viewer() {
  ensure_python_deps
  local slices="${1:-3}"
  local interval="${2:-2.0}"
  # synthetic_sensory publishes on port 5557
  echo "[master] starting tensor_grid_viewer (${slices} slices, ${interval}s refresh) from tcp://127.0.0.1:5557…"
  exec python3 "${PY_DIR}/tensor_grid_visualizer.py" --sub-addr tcp://127.0.0.1:5557 --num-slices "${slices}" --refresh-interval "${interval}"
}

run_sensory_ascii_viewer() {
  ensure_python_deps
  # synthetic_sensory publishes on port 5557
  echo "[master] starting sensory_tensor_viewer (ASCII visualization) from tcp://127.0.0.1:5557…"
  exec python3 "${PY_DIR}/sensory_tensor_viewer.py" --sub-addr tcp://127.0.0.1:5557 --refresh-interval 2.0
}

pm2_status_safe() {
  if command -v pm2 >/dev/null 2>&1; then
    pm2 status || true
  else
    echo "[master] pm2 not found (install: npm i -g pm2)"
  fi
}

build_all() {
  local RUST_DIR="${SRC_DIR}/RUST"
  
  echo "[master] building all binaries and source code..."
  
  # Build Rust services
  if ! command -v cargo >/dev/null 2>&1; then
    echo "[master] ERROR: cargo (Rust) not found."
    return 1
  fi
  
  echo "[master] building Rust release binaries (sensory_cortex, cognitive_labeler, collapse_logger)..."
  (
    cd "${RUST_DIR}"
    cargo build --release
  )
  
  if [[ $? -eq 0 ]]; then
    echo "[master] ✓ Rust binaries built successfully"
  else
    echo "[master] ✗ Rust build failed"
    return 1
  fi
  
  # Ensure Python dependencies for viewer
  if command -v python3 >/dev/null 2>&1; then
    echo "[master] ensuring Python dependencies for qualia_viewer..."
    ensure_python_deps
    echo "[master] ✓ Python dependencies ready"
  else
    echo "[master] WARNING: python3 not found; Python viewer dependencies skipped"
  fi
  
  echo "[master] ✓ Build complete for all services"
}

interactive_menu() {
  while true; do
    echo ""
    echo "╔═══════════════════════════════════════════════════════════════════╗"
    echo "║              WavePSI / THEORY1 Master Menu                        ║"
    echo "╠═══════════════════════════════════════════════════════════════════╣"
    echo "║ root: ${ROOT_DIR}"
    echo "╠═══════════════════════════════════════════════════════════════════╣"
    echo "║  BUILD & SERVICES                                                 ║"
    echo "║───────────────────────────────────────────────────────────────────║"
    echo "║   1) Build all (Rust binaries + Python deps)                      ║"
    echo "║   2) PM2 up (Rust services)                                       ║"
    echo "║   3) PM2 up (Rust + viewer daemon)                                ║"
    echo "║   4) PM2 down (stop/delete stack)                                 ║"
    echo "║   5) PM2 status                                                   ║"
    echo "║   6) PM2 logs (choose app or all)                                 ║"
    echo "╠═══════════════════════════════════════════════════════════════════╣"
    echo "║  QUALIA VIEWER                                                    ║"
    echo "║───────────────────────────────────────────────────────────────────║"
    echo "║   7) Viewer (ZMQ live stream) [foreground]                        ║"
    echo "║   8) Synthetic: generate 6D session (5min @ 10Hz)                 ║"
    echo "║   9) Synthetic: viewer playback loop [foreground]                 ║"
    echo "║  10) Viewer open (new macOS Terminal window)                      ║"
    echo "╠═══════════════════════════════════════════════════════════════════╣"
    echo "║  TENSOR STREAM VISUALIZERS (synthetic_sensory stream)             ║"
    echo "║───────────────────────────────────────────────────────────────────║"
    echo "║  11) Tensor Tail - stream each tensor as created [foreground]     ║"
    echo "║  12) Tensor Tail - quiet mode (one line per frame)                ║"
    echo "║  13) Tensor Tail - JSON output (for piping)                       ║"
    echo "║  14) Tensor Grid Viewer - numeric grid display [foreground]       ║"
    echo "║  15) Sensory ASCII Viewer - heatmap visualization [foreground]    ║"
    echo "╠═══════════════════════════════════════════════════════════════════╣"
    echo "║  MAINTENANCE                                                      ║"
    echo "║───────────────────────────────────────────────────────────────────║"
    echo "║  20) Clean logs (src/logs/*)                                      ║"
    echo "║                                                                   ║"
    echo "║   0) Exit                                                         ║"
    echo "╚═══════════════════════════════════════════════════════════════════╝"
    echo ""

    read -r -p "Select option: " choice
    case "${choice}" in
      0) echo "[master] bye"; return 0 ;;
      1) build_all ;;
      2) ENABLE_PY_VIEWER=0 "${SRC_DIR}/pm2_up.sh" ;;
      3) ENABLE_PY_VIEWER=1 "${SRC_DIR}/pm2_up.sh" ;;
      4) "${SRC_DIR}/pm2_down.sh" ;;
      5) pm2_status_safe ;;
      6)
        if ! command -v pm2 >/dev/null 2>&1; then
          echo "[master] pm2 not found (install: npm i -g pm2)"
          continue
        fi
        echo "Apps: sensory_cortex | cognitive_labeler | collapse_logger | qualia_viewer | synthetic_sensory | (blank=all)"
        read -r -p "App name (or Enter for all): " appname
        if [[ -n "${appname}" ]]; then
          pm2 logs "${appname}"
        else
          pm2 logs
        fi
        ;;
      7) run_viewer_foreground ;;
      8) run_synth_generate ;;
      9) run_synth_viewer_foreground ;;
      10) run_viewer_new_terminal ;;
      
      # Tensor Stream Visualizers
      11) run_tensor_tail ;;
      12) run_tensor_tail "--quiet" ;;
      13) run_tensor_tail "--json" ;;
      14)
        echo "Tensor Grid Viewer options:"
        read -r -p "  Number of z-slices [3]: " slices
        slices="${slices:-3}"
        read -r -p "  Refresh interval seconds [2.0]: " interval
        interval="${interval:-2.0}"
        run_tensor_grid_viewer "${slices}" "${interval}"
        ;;
      15) run_sensory_ascii_viewer ;;
      
      # Maintenance
      20)
        rm -rf "${SRC_DIR}/logs" || true
        mkdir -p "${SRC_DIR}/logs"
        echo "[master] cleaned ${SRC_DIR}/logs"
        ;;
      *)
        echo "[master] invalid selection: ${choice}"
        ;;
    esac
  done
}

case "${cmd}" in
  up)
    # --viewer => include viewer under PM2 (daemon)
    with_viewer="0"
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --viewer) with_viewer="1"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "[master] unknown option: $1"; usage; exit 1 ;;
      esac
    done
    if [[ "${with_viewer}" == "1" ]]; then
      ENABLE_PY_VIEWER=1 "${SRC_DIR}/pm2_up.sh"
    else
      ENABLE_PY_VIEWER=0 "${SRC_DIR}/pm2_up.sh"
    fi
    ;;

  down)
    "${SRC_DIR}/pm2_down.sh"
    ;;

  status)
    need pm2
    pm2 status
    ;;

  logs)
    need pm2
    name="${1:-}"
    if [[ -n "${name}" ]]; then
      pm2 logs "${name}"
    else
      pm2 logs
    fi
    ;;

  viewer)
    run_viewer_foreground
    ;;

  synthetic-generate)
    run_synth_generate
    ;;

  synthetic-viewer)
    run_synth_viewer_foreground
    ;;

  viewer-open)
    run_viewer_new_terminal
    ;;

  viewer-daemon)
    ENABLE_PY_VIEWER=1 "${SRC_DIR}/pm2_up.sh"
    ;;

  clean-logs)
    rm -rf "${SRC_DIR}/logs" || true
    mkdir -p "${SRC_DIR}/logs"
    echo "[master] cleaned ${SRC_DIR}/logs"
    ;;

  build)
    build_all
    ;;

  # Tensor Stream Visualizer Commands
  tensor-tail)
    run_tensor_tail
    ;;

  tensor-tail-quiet)
    run_tensor_tail "--quiet"
    ;;

  tensor-tail-json)
    run_tensor_tail "--json"
    ;;

  tensor-grid)
    slices="${1:-3}"
    interval="${2:-2.0}"
    run_tensor_grid_viewer "${slices}" "${interval}"
    ;;

  sensory-viewer)
    run_sensory_ascii_viewer
    ;;

  menu)
    interactive_menu
    ;;

  help|-h|--help)
    usage
    ;;

  *)
    echo "[master] unknown command: ${cmd}"
    usage
    exit 1
    ;;
esac

