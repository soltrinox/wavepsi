/**
 * PM2 ecosystem for WavePSI / Ca-Gate Rust services.
 *
 * Usage:
 *   pm2 start ecosystem.config.cjs
 *   pm2 logs
 *
 * Build step is handled by: ./pm2_up.sh
 */

const path = require("path");

const ROOT = path.resolve(__dirname, "..");
const RUST_DIR = path.join(ROOT, "src", "RUST");
const PY_DIR = path.join(ROOT, "src", "PYTHON");
const BIN_DIR = path.join(RUST_DIR, "target", "release");

const apps = [
  {
      name: "synthetic_sensory",
      cwd: RUST_DIR,
      script: path.join(BIN_DIR, "synthetic_sensory"),
      args: [
        "--pub-addr",
        "tcp://127.0.0.1:5557",
        "--nx",
        "32",
        "--ny",
        "24",
        "--nz",
        "16",
        "--spacing",
        "0.06",
        "--enable-gradient",
        "--gradient-axis",
        "x",
        "--gradient-direction",
        "forward",
        "--gradient-strength",
        "1.0",
      ],
      autorestart: true,
      max_restarts: 50,
      restart_delay: 500,
      time: true,
      env: {
        RUST_LOG: "info",
      },
  },
  {
      name: "sensory_cortex",
      cwd: RUST_DIR,
      script: path.join(BIN_DIR, "sensory_cortex"),
      args: [
        "--pub-addr",
        "tcp://127.0.0.1:5555",
        "--sensory-sub-addr",
        "tcp://127.0.0.1:5557",
        "--nx",
        "32",
        "--ny",
        "24",
        "--nz",
        "16",
        "--spacing",
        "0.06",
        "--hz",
        "30",
        "--dt",
        "0.02",
      ],
      autorestart: true,
      max_restarts: 50,
      restart_delay: 500,
      time: true,
      env: {
        RUST_LOG: "info",
      },
  },
  {
      name: "cognitive_labeler",
      cwd: RUST_DIR,
      script: path.join(BIN_DIR, "cognitive_labeler"),
      args: [
        "--sub-addr",
        "tcp://127.0.0.1:5555",
        "--pub-addr",
        "tcp://127.0.0.1:5556",
        "--attention-threshold",
        "0.08",
      ],
      autorestart: true,
      max_restarts: 50,
      restart_delay: 500,
      time: true,
      env: {
        RUST_LOG: "info",
      },
  },
  {
      name: "collapse_logger",
      cwd: RUST_DIR,
      script: path.join(BIN_DIR, "collapse_logger"),
      args: [
        "--field-addr",
        "tcp://127.0.0.1:5555",
        "--label-addr",
        "tcp://127.0.0.1:5556",
        "--out-dir",
        path.join(ROOT, "src", "logs"),
      ],
      autorestart: true,
      max_restarts: 50,
      restart_delay: 500,
      time: true,
      env: {
        RUST_LOG: "info",
      },
  },
];

// Optional: run the Python viewer under PM2.
// Keep it opt-in so `pm2 start ecosystem.config.cjs` doesn't accidentally pop a UI window.
if (process.env.ENABLE_PY_VIEWER === "1") {
  apps.push({
      name: "qualia_viewer",
      cwd: PY_DIR,
      interpreter: "python3",
      script: path.join(PY_DIR, "qualia_viewer.py"),
      args: ["--sub", "tcp://127.0.0.1:5555", "--thr", "0.02", "--max", "24000"],
      autorestart: true,
      max_restarts: 20,
      restart_delay: 1000,
      time: true,
      env: {
        VISPY_BACKEND: "pyglet",
      },
  });
}

module.exports = {
  apps,
};

