# Source Directory Usage Guide

**Location**: `prototype/src/`  
**Last Updated**: 2026-01-13

This document provides usage information for all Rust binaries, Python scripts, and bash scripts in the `src/` directory.

---

## Quick Start

The easiest way to run the entire stack is via the master script:

```bash
cd src
./master.sh up              # Start Rust services (PM2)
./master.sh up --viewer     # Start Rust services + viewer (PM2)
./master.sh viewer          # Run viewer in foreground
./master.sh menu            # Interactive menu
```

---

Checking the setup to provide accurate run instructions:


[3 tools called]


## How to Run the Simulation

### Method 1: Using `master.sh` (recommended)

The `master.sh` script handles building and starting services:

```bash
cd src

# Build and start all services (Rust binaries)
./master.sh up

# Start with Python viewer enabled
./master.sh up --viewer

# View logs
./master.sh logs                    # All services
./master.sh logs sensory_cortex     # Specific service

# Stop all services
./master.sh down
```

### Method 2: Using PM2 directly

```bash
cd src

# Build and start (without Python viewer)
ENABLE_PY_VIEWER=0 ./pm2_up.sh

# Build and start (with Python viewer)
ENABLE_PY_VIEWER=1 ./pm2_up.sh

# View logs
pm2 logs

# Stop services
./pm2_down.sh
```

### Method 3: Running individual binaries manually

Run each component in separate terminals:

**Terminal 1: Synthetic Sensory Generator**
```bash
cd src/RUST
cargo run --release --bin synthetic_sensory \
  --pub-addr tcp://127.0.0.1:5557 \
  --nx 32 --ny 24 --nz 16 \
  --enable-gradient \
  --gradient-axis x
```

**Terminal 2: Sensory Cortex (Consumer Mode)**
```bash
cd src/RUST
cargo run --release --bin sensory_cortex \
  --pub-addr tcp://127.0.0.1:5555 \
  --sensory-sub-addr tcp://127.0.0.1:5557 \
  --nx 32 --ny 24 --nz 16 \
  --dt 0.02 --hz 30
```

**Terminal 3: Cognitive Labeler**
```bash
cd src/RUST
cargo run --release --bin cognitive_labeler \
  --sub-addr tcp://127.0.0.1:5555 \
  --pub-addr tcp://127.0.0.1:5556 \
  --attention-threshold 0.08
```

**Terminal 4: Collapse Logger (optional)**
```bash
cd src/RUST
cargo run --release --bin collapse_logger \
  --field-addr tcp://127.0.0.1:5555 \
  --label-addr tcp://127.0.0.1:5556 \
  --out-dir ../logs
```

**Terminal 5: Python Viewer (optional)**
```bash
cd src/PYTHON
python3 qualia_viewer.py --sub tcp://127.0.0.1:5555
```

### Data flow architecture

```
synthetic_sensory (PUB :5557, topic "sensory")
    │
    └─→ sensory_cortex (SUB :5557, PUB :5555, topic "field")
            │
            ├─→ cognitive_labeler (SUB :5555, PUB :5556)
            │       │
            │       └─→ qualia_viewer (SUB :5555) [optional]
            │
            └─→ collapse_logger (SUB :5555, SUB :5556)
                    │
                    └─→ logs/collapse_log.jsonl
```

### Quick start (minimal)

For a minimal test with just the generator and cortex:

```bash
# Terminal 1: Generator
cd src/RUST
cargo run --release --bin synthetic_sensory --pub-addr tcp://127.0.0.1:5557

# Terminal 2: Cortex
cd src/RUST
cargo run --release --bin sensory_cortex \
  --sensory-sub-addr tcp://127.0.0.1:5557 \
  --pub-addr tcp://127.0.0.1:5555
```

### Monitoring and visualization

**View tensor stream directly:**
```bash
cd src
./master.sh tensor-tail          # Stream each tensor frame
./master.sh tensor-grid          # Numeric grid display
./master.sh sensory-viewer       # ASCII heatmap
```

**Test connection:**
```bash
cd src/PYTHON
python3 test_sensory_connection.py --sub-addr tcp://127.0.0.1:5557 --timeout 5
```

### Configuration options

The PM2 ecosystem (`ecosystem.config.cjs`) uses these defaults:
- Grid: 32×24×16
- Spacing: 0.06
- Gradient pattern: X-axis, forward direction
- Amplitude: 0.01 to 0.99 (sinusoidal oscillation)
- Markov timing: variable (20ms-100ms frames)

### Troubleshooting

**Build errors:**
```bash
cd src/RUST
cargo clean
cargo build --release
```

**Port conflicts:**
```bash
# Check if ports are in use
lsof -i :5555 -i :5556 -i :5557
```

**Python dependencies:**
```bash
cd src/PYTHON
pip install -r requirements.txt
```

**PM2 not found:**
```bash
npm install -g pm2
```

### Current features

The generator  provides:
- Smooth sinusoidal amplitude oscillation (0.01 to 0.99)
- Markov-driven variable timing and frequency
- Complete tensor fields: amplitude, saturation, qualia, astrocyte, refractory
- Gradient or Gaussian patch spatial patterns

All tensor fields are populated for full Astrocyte primitive compliance.


---

## Bash Scripts

### `master.sh` - Main Orchestration Script

**Location**: `src/master.sh`  
**Purpose**: One entrypoint to build, run, and inspect the WavePSI stack.

**Usage**:
```bash
./master.sh <command> [options]
```

**Commands**:
- `up [--viewer]` - Build + start/reload stack with PM2 (default: Rust only)
- `down` - Stop + delete PM2 processes for this stack
- `status` - Show PM2 status
- `logs [name]` - Tail PM2 logs (all or a specific app name)
- `viewer` - Run qualia_viewer in foreground (interactive window)
- `synthetic-generate` - Generate a 5 min @ 10Hz 6D synthetic session file
- `synthetic-viewer` - Run qualia_viewer looping the synthetic session (foreground)
- `viewer-open` - Launch qualia_viewer in a new macOS Terminal window
- `viewer-daemon` - Start/reload only the viewer under PM2 (daemon)
- `clean-logs` - Remove local logs (src/logs/*)
- `menu` - Interactive CLI menu (default if no command provided)
- `help` - Show help message

**Examples**:
```bash
./master.sh up
./master.sh up --viewer
./master.sh logs sensory_cortex
./master.sh viewer
./master.sh synthetic-generate
./master.sh synthetic-viewer
./master.sh viewer-open
```

**Dependencies**: `pm2`, `cargo`, `python3`, `osascript` (for viewer-open on macOS)

---

### `pm2_up.sh` - PM2 Service Launcher

**Location**: `src/pm2_up.sh`  
**Purpose**: Builds Rust release binaries and starts/reloads PM2 services.

**Usage**:
```bash
ENABLE_PY_VIEWER=0 ./pm2_up.sh    # Rust services only (default)
ENABLE_PY_VIEWER=1 ./pm2_up.sh    # Rust services + Python viewer
```

**What it does**:
1. Checks for `pm2` and `cargo` in PATH
2. Creates `src/logs/` directory
3. Builds Rust workspace in release mode (`cargo build --release`)
4. Starts or reloads PM2 apps from `ecosystem.config.cjs`
5. Saves PM2 configuration and shows status

**Dependencies**: `pm2`, `cargo`, `python3` (if ENABLE_PY_VIEWER=1)

**Note**: Usually called by `master.sh`, but can be run directly.

---

### `pm2_down.sh` - PM2 Service Stopper

**Location**: `src/pm2_down.sh`  
**Purpose**: Stops and deletes PM2 processes for the WavePSI stack.

**Usage**:
```bash
./pm2_down.sh
```

**What it does**:
- Stops: `sensory_cortex`, `cognitive_labeler`, `collapse_logger`, `qualia_viewer`
- Deletes the PM2 processes
- Shows PM2 status

**Dependencies**: `pm2` (gracefully handles missing pm2)

**Note**: Usually called by `master.sh down`, but can be run directly.

---

## Rust Binaries

All Rust binaries are built from `src/RUST/` workspace and located at `src/RUST/target/release/` after building.

### `synthetic_sensory` - Synthetic Sensory Tensor Publisher

**Location**: `src/RUST/target/release/synthetic_sensory`  
**Source**: `src/RUST/synthetic_sensory/src/main.rs`  
**Purpose**: Generates synthetic sensory tensor streams with smooth sinusoidal amplitude modulation and Markov-driven temporal frequency/delay. Publishes `SensoryTensorMessage` frames over ZMQ for consumption by `sensory_cortex`.

**Usage**:
```bash
synthetic_sensory [OPTIONS]
```

**Options**:
- `--pub-addr <ADDR>` - PUB address to bind (default: `tcp://127.0.0.1:5556`)
- `--nx <N>` - Grid size in x (default: `32`)
- `--ny <N>` - Grid size in y (default: `24`)
- `--nz <N>` - Grid size in z (default: `16`)
- `--spacing <F>` - Spatial spacing between grid points (default: `0.06`)
- `--amp-base <F>` - Base amplitude A₀ (default: `0.3`)
- `--amp-mod <F>` - Amplitude modulation depth A₁ (default: `0.4`)
- `--patch-cx <F>` - Gaussian patch center X [0,1] (default: `0.5`)
- `--patch-cy <F>` - Gaussian patch center Y [0,1] (default: `0.5`)
- `--patch-cz <F>` - Gaussian patch center Z [0,1] (default: `0.5`)
- `--patch-radius <F>` - Gaussian patch radius (default: `0.15`)
- `--enable-noise` - Enable baseline noise injection
- `--noise-amp <F>` - Baseline noise amplitude (default: `0.05`)
- `--phase-init <F>` - Initial phase offset in radians (default: `0.0`)

**Examples**:
```bash
# Basic usage
synthetic_sensory --pub-addr tcp://127.0.0.1:5556

# Custom amplitude and patch
synthetic_sensory --amp-base 0.5 --amp-mod 0.3 --patch-radius 0.2

# With noise
synthetic_sensory --enable-noise --noise-amp 0.1
```

**Output**: Publishes `SensoryTensorMessage` messages (msgpack) on ZMQ topic `"sensory"` with Markov-driven temporal cadence.

**Features**:
- Smooth sinusoidal amplitude modulation: A(t) = A₀ + A₁ sin(φ)
- Continuous phase accumulator (no discontinuities on frequency changes)
- Markov chain for state transitions (frequency and frame delay)
- 3D Gaussian spatial pattern
- Optional baseline noise injection

**Dependencies**: ZeroMQ (zmq crate), serde, rmp-serde, rand

---

### `sensory_cortex` - Qualia Field Simulator + Publisher

**Location**: `src/RUST/target/release/sensory_cortex`  
**Source**: `src/RUST/sensory_cortex/src/main.rs`  
**Purpose**: Simulates the qualia field (3D reaction-diffusion-decay) and publishes FieldState frames over ZMQ. Can operate in two modes:
- **Legacy mode**: Internal injectors (eye, nose, noise) with fixed-rate pacing
- **Consumer mode**: External sensory tensor input (event-driven from `synthetic_sensory` or other sources)

**Usage**:
```bash
sensory_cortex [OPTIONS]
```

**Options**:
- `--pub-addr <ADDR>` - PUB address to bind (default: `tcp://127.0.0.1:5555`)
- `--sensory-sub-addr <ADDR>` - SUB address to connect for external sensory tensors (enables consumer mode)
- `--nx <N>` - Grid size in x (default: `32`)
- `--ny <N>` - Grid size in y (default: `24`)
- `--nz <N>` - Grid size in z (default: `16`)
- `--spacing <F>` - Spatial spacing in arbitrary units (default: `0.06`)
- `--dt <F>` - Simulation timestep in seconds (default: `0.02`)
- `--hz <F>` - Publish rate in Hz (default: `30.0`)
- `--spikes-per-tick <N>` - Expected number of random sensory spikes per tick (default: `120`)
- `--spike-amp-max <F>` - Maximum injection amplitude per spike (default: `1.2`)
- `--arena-cap <N>` - Enable tensor arena and set capacity (0 disables, default: `0`)
- `--print-addr` - Print tensor addresses to stderr (step -> addr mappings)
- `--enable-astro` - Enable astrocyte field (`LocalCoeffs.astro`) to modulate per-voxel decay/diffusion
- `--astro-tau <F>` - Astro field relaxation time constant in seconds (default: `1.5`)
- `--astro-gain <F>` - Astro target gain from amplitude (default: `1.0`)
- `--enable-eye` - Enable eye injector (moving 2D patch)
- `--enable-nose` - Enable nose injector (drifting Gaussian sources)

**Examples**:
```bash
# Legacy mode (internal injectors)
sensory_cortex --pub-addr tcp://127.0.0.1:5555

# Consumer mode (external sensory input)
sensory_cortex --pub-addr tcp://127.0.0.1:5555 --sensory-sub-addr tcp://127.0.0.1:5556

# With tensor arena and modality injectors (legacy mode)
sensory_cortex --arena-cap 100 --print-addr --enable-eye --enable-nose

# With astrocyte-ready local coefficient modulation
sensory_cortex --enable-astro --astro-tau 1.5 --astro-gain 1.0

# Custom grid size and timing (legacy mode)
sensory_cortex --nx 64 --ny 48 --nz 32 --dt 0.01 --hz 60.0
```

**Output**: Publishes `FieldState` messages (msgpack) on ZMQ topic `"field"`. In consumer mode, publishes at the rate of incoming sensory tensors. In legacy mode, publishes at the specified `--hz` rate.

**Dependencies**: ZeroMQ (zmq crate), serde, rmp-serde

---

### `cognitive_labeler` - Attention Mask + Clustering + Labeling

**Location**: `src/RUST/target/release/cognitive_labeler`  
**Source**: `src/RUST/cognitive_labeler/src/main.rs`  
**Purpose**: Subscribes to field stream, performs attention-based clustering, and publishes label messages.

**Usage**:
```bash
cognitive_labeler [OPTIONS]
```

**Options**:
- `--sub-addr <ADDR>` - SUB address to connect (sensory_cortex field publisher, default: `tcp://127.0.0.1:5555`)
- `--pub-addr <ADDR>` - PUB address to bind (labels publisher, default: `tcp://127.0.0.1:5556`)
- `--attention-threshold <F>` - Attention aperture threshold on amplitude (default: `0.08`)
- `--min-mass <F>` - Minimum cluster mass to report (default: `1.2`)
- `--min-count <N>` - Minimum cluster voxel count to report (default: `24`)

**Examples**:
```bash
# Basic usage
cognitive_labeler

# Custom thresholds
cognitive_labeler --attention-threshold 0.12 --min-mass 2.0 --min-count 32
```

**Input**: Subscribes to ZMQ topic `"field"` from `sensory_cortex`  
**Output**: Publishes `LabelMessage` (msgpack) on ZMQ topic `"label"` containing cluster features.

**Algorithm**: BFS flood-fill clustering on voxels above attention threshold, computes centroids and dominant qualia channels.

---

### `collapse_logger` - Field + Label Stream Logger

**Location**: `src/RUST/target/release/collapse_logger`  
**Source**: `src/RUST/collapse_logger/src/main.rs`  
**Purpose**: Logs both field and label streams to JSONL for replay/analysis.

**Usage**:
```bash
collapse_logger [OPTIONS]
```

**Options**:
- `--field-addr <ADDR>` - SUB address for field stream (default: `tcp://127.0.0.1:5555`)
- `--label-addr <ADDR>` - SUB address for label stream (default: `tcp://127.0.0.1:5556`)
- `--out-dir <DIR>` - Output directory for logs (default: `logs`)

**Examples**:
```bash
# Basic usage
collapse_logger

# Custom output directory
collapse_logger --out-dir /tmp/wavepsi_logs
```

**Output**: Writes JSONL file `{out_dir}/collapse_log.jsonl` with records containing:
- `wall_ms`: Wall-clock time since start
- `step`: Simulation step
- `t_sec`: Simulation time in seconds
- `active_points`: Count of voxels with amplitude >= 0.02
- `top_clusters`: Array of top 8 cluster features

**Format**: One JSON object per line (JSONL), suitable for streaming analysis.

---

## Python Scripts

All Python scripts are located in `src/PYTHON/` and require dependencies from `src/PYTHON/requirements.txt`.

### `qualia_viewer.py` - 3D Qualia Field Visualizer

**Location**: `src/PYTHON/qualia_viewer.py`  
**Purpose**: Real-time 3D visualization of the qualia field using VisPy (OpenGL).

**Usage**:
```bash
python3 qualia_viewer.py [OPTIONS]
```

**Options**:
- `--sub <ADDR>` - ZeroMQ SUB endpoint for field stream (default: `tcp://127.0.0.1:5555`)
- `--thr <F>` - Amplitude threshold for rendering (default: `0.02`)
- `--max <N>` - Max points to render (brightest kept, default: `24000`)
- `--orbit-dps <F>` - Camera orbit speed in degrees/sec (0 disables, default: `3.0`)
- `--synthetic <PATH>` - Path to synthetic npz file (e.g. `synthetic_data/qualia_session_6d.npz`). If set, bypasses ZMQ.
- `--trail <N>` - Synthetic mode: number of trailing samples to render (default: `120`)

**Examples**:
```bash
# Live stream from ZMQ
python3 qualia_viewer.py --sub tcp://127.0.0.1:5555

# Synthetic dataset playback
python3 qualia_viewer.py --synthetic synthetic_data/qualia_session_6d.npz --trail 150

# Custom rendering settings
python3 qualia_viewer.py --thr 0.05 --max 50000 --orbit-dps 5.0
```

**Features**:
- Real-time 3D point cloud visualization
- Color-coded by qualia channel (8 neon colors)
- Size scales with amplitude (1.5× per 0.1 amplitude step)
- Interactive camera (TurntableCamera, mouse controls)
- Optional automatic orbit
- 3D cube grid overlay
- XYZ orientation widget (top-right corner)
- Synthetic mode: loops through pre-generated dataset

**Dependencies**: `vispy`, `numpy`, `msgpack`, `zmq`

**Note**: On macOS, prefers GLFW backend; falls back to Pyglet. May require OpenGL 2.0+.

---

### `generate_synthetic_session.py` - Synthetic 6D Qualia Data Generator

**Location**: `src/PYTHON/generate_synthetic_session.py`  
**Purpose**: Generates synthetic 6D sensory session data (3D position + 3D qualia channels + amplitude).

**Usage**:
```bash
python3 generate_synthetic_session.py [OPTIONS]
```

**Options**:
- `--out_dir <DIR>` - Output directory relative to script (default: `synthetic_data`)
- `--duration_sec <F>` - Duration in seconds (default: `300.0` = 5 minutes)
- `--sample_rate_hz <F>` - Sample rate in Hz (default: `10.0`)
- `--seed <N>` - RNG seed (default: `1337`)

**Examples**:
```bash
# Default: 5 min @ 10Hz
python3 generate_synthetic_session.py

# Custom duration and rate
python3 generate_synthetic_session.py --duration_sec 600 --sample_rate_hz 20 --seed 42
```

**Output**:
- `{out_dir}/qualia_session_6d.npz` - NumPy compressed archive containing:
  - `t_sec`: (N,) float32 time array
  - `v6`: (N, 6) float32 array [x, y, z, q0, q1, q2]
  - `a`: (N,) float32 amplitude array [0.01, 0.99]
  - `sample_rate_hz`: float32 scalar
  - `duration_sec`: float32 scalar
  - `seed`: int32 scalar
- `{out_dir}/qualia_session_6d.meta.json` - Metadata JSON file

**Algorithm**:
- 3D trajectory: Lissajous-like base + smooth noise + drift
- 3 qualia channels: Correlated smooth periodic signals + noise, tanh-squashed to [-1, 1]
- Amplitude: Exponential decay dynamics with sparse injection spikes

**Dependencies**: `numpy`

---

### `sensory_tensor_viewer.py` / `sensory_viewer.sh` - Sensory Tensor ASCII Visualizer

**Location**: `src/PYTHON/sensory_tensor_viewer.py`, `src/PYTHON/sensory_viewer.sh`  
**Purpose**: Displays sensory tensor injection values as ASCII matrices in the terminal. Updates every 2 seconds or when new messages arrive.

**Usage**:
```bash
# Using Python script directly
python3 sensory_tensor_viewer.py [OPTIONS]

# Using bash wrapper (recommended)
./sensory_viewer.sh [OPTIONS]
```

**Options**:
- `--sub-addr <ADDR>` - ZMQ SUB address to connect (default: `tcp://127.0.0.1:5556`)
- `--refresh-interval <SEC>` - Refresh interval in seconds (default: `2.0`)
- `--z-slice <N>` - Display specific z-slice (default: show middle slice)
- `--show-all-slices` - Show all z-slices (up to `--max-slices`)
- `--max-slices <N>` - Maximum slices to show when using `--show-all-slices` (default: `5`)

**Examples**:
```bash
# Default: middle slice, 2s refresh
./sensory_viewer.sh

# Show specific z-slice
./sensory_viewer.sh --z-slice 5

# Show multiple slices
./sensory_viewer.sh --show-all-slices --max-slices 3

# Faster updates
./sensory_viewer.sh --refresh-interval 1.0

# Connect to different address
./sensory_viewer.sh --sub-addr tcp://127.0.0.1:6666
```

**Features**:
- Real-time ASCII visualization of sensory tensor injection values
- Color-coded intensity levels (darker to brighter)
- Displays metadata (Markov state, frequency, amplitude) when available
- Shows value range and statistics
- Updates automatically when new messages arrive or at fixed intervals
- Supports viewing single slice or multiple slices

**Input**: Subscribes to ZMQ topic `"sensory"` from `synthetic_sensory` or other sensory sources  
**Output**: Terminal-based ASCII art visualization

**Dependencies**: Python 3, numpy, msgpack, pyzmq (from `requirements.txt`)

---

### `dendrite_axon_viewer.py` - Dendrite-Axon Branching Visualizer

**Location**: `src/PYTHON/dendrite_axon_viewer.py`  
**Purpose**: 3D visualization of organic dendrite/axon branching growth in a 256³ voxel cube.

**Usage**:
```bash
python3 dendrite_axon_viewer.py [OPTIONS]
```

**Options**:
- `--seed <N>` - RNG seed (default: `7`)
- `--orbit-dps <F>` - Camera orbit degrees/sec (0 disables, default: `3.0`)
- `--branches-per-cycle <N>` - Primary branches generated each cycle (default: `12`)
- `--cycle-sec <F>` - Seconds per cycle before regeneration (default: `3.0`)
- `--fade-sec <F>` - Seconds to fade the current cycle to transparent (default: `5.0`)
- `--max-voxels <N>` - Cap total occupied voxels (default: `140000`)
- `--gen-steps <N>` - Compute budget per cycle (higher = denser, slower, default: `25000`)

**Examples**:
```bash
# Default settings
python3 dendrite_axon_viewer.py

# Faster cycles, more branches
python3 dendrite_axon_viewer.py --cycle-sec 2.0 --branches-per-cycle 20

# Denser growth
python3 dendrite_axon_viewer.py --max-voxels 200000 --gen-steps 50000
```

**Features**:
- Organic branching algorithm with gauge schedule (6→5→4→3→2→1)
- 4 visual tiers (trunk, thick branches, fine branches, hairlines)
- Cycle-based regeneration with fade-out
- Collision avoidance (6-neighborhood constraint)
- Background generation in worker thread
- 256³ voxel cube with cube grid overlay

**Algorithm**:
- 12 primary branches at gauge 6
- Each gauge branches into (gauge-1) children at next gauge
- Gauge 1: continuous stepping + spawn 1 branch every 6 steps
- Outward-biased growth with collision detection

**Dependencies**: `vispy`, `numpy`

---

## PM2 Ecosystem Configuration

**Location**: `src/ecosystem.config.cjs`  
**Purpose**: PM2 process manager configuration for all Rust services (and optionally Python viewer).

**Services Defined**:
1. `synthetic_sensory` - Synthetic sensory tensor publisher (PUB on `tcp://127.0.0.1:5556`, topic `"sensory"`)
2. `sensory_cortex` - Field simulator (PUB on `tcp://127.0.0.1:5555`, topic `"field"`)
3. `cognitive_labeler` - Clustering service (SUB `:5555`, PUB `:5556`)
4. `collapse_logger` - Logger service (SUB both streams)
5. `qualia_viewer` - Python viewer (only if `ENABLE_PY_VIEWER=1`)

**Usage**:
```bash
# Start all services
pm2 start src/ecosystem.config.cjs

# Start only Rust services
pm2 start src/ecosystem.config.cjs --only sensory_cortex,cognitive_labeler,collapse_logger

# Reload after code changes
pm2 reload src/ecosystem.config.cjs
```

**Note**: Usually managed via `pm2_up.sh` or `master.sh up`, which handles building first.

---

## Data Flow

**Legacy Mode (Internal Injectors)**:
```
sensory_cortex (PUB :5555, internal injectors)
    │
    ├─→ cognitive_labeler (SUB :5555, PUB :5556)
    │       │
    │       └─→ qualia_viewer (SUB :5555) [optional]
    │
    └─→ collapse_logger (SUB :5555, SUB :5556)
            │
            └─→ logs/collapse_log.jsonl
```

**Consumer Mode (External Sensory Input)**:
```
synthetic_sensory (PUB :5556, topic "sensory")
    │
    └─→ sensory_cortex (SUB :5556, PUB :5555, topic "field")
            │
            ├─→ cognitive_labeler (SUB :5555, PUB :5556)
            │       │
            │       └─→ qualia_viewer (SUB :5555) [optional]
            │
            └─→ collapse_logger (SUB :5555, SUB :5556)
                    │
                    └─→ logs/collapse_log.jsonl
```

**Message Formats**:
- `SensoryTensorMessage` (msgpack): Published by `synthetic_sensory` on topic `"sensory"`
- `FieldState` (msgpack): Published by `sensory_cortex` on topic `"field"`
- `LabelMessage` (msgpack): Published by `cognitive_labeler` on topic `"label"`

---

## Dependencies

### System Requirements
- **Rust**: `cargo` (Rust toolchain)
- **Python**: `python3` (3.7+)
- **Node.js**: `pm2` (process manager, `npm i -g pm2`)
- **ZeroMQ**: System library (zmq-sys crate handles this)

### Python Dependencies
Install via:
```bash
cd src/PYTHON
pip install -r requirements.txt
```

Typical requirements:
- `numpy`
- `vispy`
- `msgpack`
- `zmq` (pyzmq)

---

## Common Workflows

### 1. Start Full Stack (Rust Services + Viewer)
```bash
cd src
./master.sh up --viewer
```

### 2. Generate Synthetic Data and View
```bash
cd src
./master.sh synthetic-generate
./master.sh synthetic-viewer
```

### 3. Run Services Manually (for debugging)
```bash
# Terminal 1: Synthetic sensory source (optional, for consumer mode)
cd src/RUST
cargo run --release --bin synthetic_sensory

# Terminal 2: Field simulator (legacy mode)
cargo run --release --bin sensory_cortex

# OR: Field simulator in consumer mode
cargo run --release --bin sensory_cortex -- --sensory-sub-addr tcp://127.0.0.1:5556

# Terminal 3: Labeler
cargo run --release --bin cognitive_labeler

# Terminal 4: Viewer
cd ../PYTHON
python3 qualia_viewer.py
```

### 4. View Logs
```bash
cd src
./master.sh logs              # All services
./master.sh logs sensory_cortex  # Specific service
```

### 5. Stop Everything
```bash
cd src
./master.sh down
```

---

## Troubleshooting

### PM2 not found
```bash
npm install -g pm2
```

### Python dependencies missing
```bash
cd src/PYTHON
pip install -r requirements.txt
```

### Rust build fails
```bash
cd src/RUST
cargo clean
cargo build --release
```

### Viewer window doesn't open (macOS)
- Try GLFW backend: `VISPY_BACKEND=glfw python3 qualia_viewer.py`
- Check OpenGL version: `glxinfo | grep "OpenGL version"` (Linux) or System Report (macOS)

### ZMQ connection errors
- Ensure services are started in order: `sensory_cortex` → `cognitive_labeler` → `collapse_logger`
- Check ports aren't in use: `lsof -i :5555 -i :5556`
- Verify addresses match between services

---

## File Locations Summary

```
src/
├── master.sh                    # Main orchestration script
├── pm2_up.sh                    # PM2 launcher
├── pm2_down.sh                  # PM2 stopper
├── ecosystem.config.cjs         # PM2 configuration
├── logs/                        # Log output directory
│   └── collapse_log.jsonl
├── RUST/                        # Rust workspace
│   ├── Cargo.toml               # Workspace config
│   ├── qualia_core/             # Core library
│   ├── synthetic_sensory/       # Synthetic sensory tensor publisher
│   ├── sensory_cortex/          # Field simulator binary
│   ├── cognitive_labeler/      # Clustering binary
│   ├── collapse_logger/         # Logger binary
│   └── target/release/          # Built binaries
│       ├── synthetic_sensory
│       ├── sensory_cortex
│       ├── cognitive_labeler
│       └── collapse_logger
└── PYTHON/                      # Python scripts
    ├── requirements.txt
    ├── qualia_viewer.py
    ├── sensory_tensor_viewer.py  # ASCII tensor visualizer
    ├── sensory_viewer.sh         # Bash wrapper for tensor visualizer
    ├── generate_synthetic_session.py
    ├── dendrite_axon_viewer.py
    └── synthetic_data/          # Generated datasets
        ├── qualia_session_6d.npz
        └── qualia_session_6d.meta.json
```

---

## Additional Notes

- **Tensor Arena**: New feature in `sensory_cortex` (see `--arena-cap` flag) for depositing time-slice tensors at simulated physical addresses
- **Modality Injectors**: `sensory_cortex` supports eye/nose injectors (see `--enable-eye`, `--enable-nose` flags) in legacy mode
- **Astro (phase-2 hook)**: `sensory_cortex` can enable `LocalCoeffs.astro` to modulate per-voxel decay and diffusion (see `--enable-astro`)
- **External Sensory Input**: `sensory_cortex` can consume external sensory tensors via `--sensory-sub-addr` (consumer mode)
- **Synthetic Sensory Stream**: `synthetic_sensory` generates Markov-driven sinusoidal amplitude modulated sensory tensors
- **ASCII Tensor Visualizer**: `sensory_viewer.sh` displays sensory tensor injection values as ASCII matrices in the terminal
- **Synthetic Data**: Pre-generated datasets can be looped in the viewer for offline analysis
- **Logging**: `collapse_logger` writes JSONL suitable for replay or analysis tools

For more details on recent features, see:
- `SUMMARY/2026-01-13_tensor_slice_arena_simulator.md`
- `SUMMARY/2026-01-13_tensor_arena_addr_and_astro_hook.md`
