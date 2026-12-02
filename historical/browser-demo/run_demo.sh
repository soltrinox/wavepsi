#!/bin/bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "$0")" && pwd)

echo "[1/4] Building Rust simulator..."
pushd "$ROOT_DIR/rust-sim" >/dev/null
cargo build --release
popd >/dev/null

echo "[2/4] Preparing data directory..."
mkdir -p "$ROOT_DIR/data"
STREAM_FILE="$ROOT_DIR/data/stream.jsonl"
rm -f "$STREAM_FILE"
touch "$STREAM_FILE"

CONFIG_FILE="$ROOT_DIR/scenario.data.001.json"

echo "[3/4] Starting simulator (rose+parrot) with $CONFIG_FILE streaming to data/stream.jsonl..."
"$ROOT_DIR/rust-sim/target/release/conscious-wave-sim" \
  --config "$CONFIG_FILE" \
  --scenario both \
  --output "$STREAM_FILE" \
  --dt 1.0 \
  --ttl-ms 3000 &
SIM_PID=$!
echo "Simulator PID: $SIM_PID"

echo "[4/4] Starting Node static server..."
pushd "$ROOT_DIR/server" >/dev/null
npm install --no-fund --no-audit --silent
npm start &
SERVER_PID=$!
popd >/dev/null

echo "Open http://localhost:8080 (v1) and http://localhost:8080/ (v2) in your browser to view the visualizations."
sleep 1 || true
if command -v open >/dev/null 2>&1; then
open "http://localhost:8080" >/dev/null 2>&1 || true
open "http://localhost:8080/" >/dev/null 2>&1 || true
elif command -v xdg-open >/dev/null 2>&1; then
xdg-open "http://localhost:8080" >/dev/null 2>&1 || true
xdg-open "http://localhost:8080/" >/dev/null 2>&1 || true
fi
echo "Press Ctrl+C to stop."

# Function to cleanup all processes
cleanup() {
  echo "Stopping all processes..."
  
  # Kill the simulator process
  if kill -0 $SIM_PID 2>/dev/null; then
    echo "Terminating simulator (PID: $SIM_PID)..."
    kill $SIM_PID 2>/dev/null || true
  fi
  
  # Kill the server process
  if kill -0 $SERVER_PID 2>/dev/null; then
    echo "Terminating server (PID: $SERVER_PID)..."
    kill $SERVER_PID 2>/dev/null || true
  fi
  
  # Kill any remaining conscious-wave-sim processes
  echo "Checking for remaining conscious-wave-sim processes..."
  pkill -f conscious-wave-sim 2>/dev/null || true
  
  echo "Cleanup complete."
  exit 0
}

# Set up signal handlers
trap cleanup INT TERM

# Monitor server process and cleanup if it exits unexpectedly
{
  wait $SERVER_PID
  echo "Server process ended unexpectedly, cleaning up..."
  cleanup
} &

wait


