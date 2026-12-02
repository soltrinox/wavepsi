# WavePSI `src/` - Qualia-field simulator + attention/collapse pipeline

This folder contains an end-to-end experimental pipeline for a WavePSI-inspired **3D excitable “qualia field”** and a **continuous → discrete “collapse”** stage:

- A **streaming simulator** publishes field frames over ZeroMQ (`sensory_cortex`)
- An **attention + clustering** stage extracts object-like clusters (`cognitive_labeler`)
- A **logger** records field + labels to JSONL for analysis/replay (`collapse_logger`)
- A **Python viewer** renders the live field stream or synthetic playback (`PYTHON/qualia_viewer.py`)

If you only want to *run it*, start with **Quick start** below. If you want the math and symbol mapping, start with `theory.md`.

## What this project is (and isn’t)

- **Is**: a research sandbox for exploring how **local decay/gating + diffusion** can yield coherent spatiotemporal structure, and how an explicit **attention bottleneck** can compress that structure into discrete “objects”.
- **Is not**: a claim of neuroscience accuracy, a clinical tool, or a finished product.

## Repository map (inside `src/`)

### Rust (simulation + streaming)

- `RUST/qualia_core/` - canonical data structures + field update rule (`step_field`)
- `RUST/sensory_cortex/` - simulator + PUB stream (`tcp://127.0.0.1:5555`, topic `"field"`)
- `RUST/cognitive_labeler/` - SUB `"field"` → cluster → PUB labels (`tcp://127.0.0.1:5556`, topic `"label"`)
- `RUST/collapse_logger/` - SUB both streams → write `src/logs/*.jsonl`

### Python (visualization + synthetic data)

- `PYTHON/qualia_viewer.py` - live ZMQ viewer (and synthetic playback mode)
- `PYTHON/generate_synthetic_session.py` - generates `PYTHON/synthetic_data/*.npz`
- `PYTHON/dendrite_axon_viewer.py` - separate morphology/branching visualization (not required for the live pipeline)
- `PYTHON/requirements.txt` - minimal Python deps for the viewer + generator

### Orchestration

- `master.sh` - one entrypoint (build/run/view/log/synthetic helpers)
- `pm2_up.sh` / `pm2_down.sh` - start/stop the stack under PM2
- `ecosystem.config.cjs` - PM2 app definitions (Rust services + optional viewer)

## Quick start

From the repo root:

```bash
cd src
./master.sh up              # start Rust services under PM2
./master.sh viewer          # run viewer in foreground (separate terminal recommended)
```

Or, to run everything (including the viewer) under PM2:

```bash
cd src
./master.sh up --viewer
```

Logs land in `src/logs/` (including a JSONL “collapse log” stream when `collapse_logger` is running).

## Dependencies

This stack is intentionally small, but it does span Rust + Python + ZeroMQ.

- **Rust**: stable toolchain (`cargo`)
- **Python**: `python3` + pip (viewer and synthetic tools)
- **ZeroMQ**: required by the Rust binaries + Python viewer (`pyzmq`)
- **PM2 (optional, recommended)**: process manager used by `master.sh up` (`npm i -g pm2`)

On macOS, the common ZeroMQ install is:

```bash
brew install zeromq
```

Python deps are installed automatically by `master.sh` when needed, or manually:

```bash
python3 -m pip install -r src/PYTHON/requirements.txt
```

## How to use / configure

- **Usage guide**: `SRC_USAGE.md` (CLI flags, examples, script behaviors)
- **Math + symbol mapping**: `theory.md`
- **PM2 topology**: `ecosystem.config.cjs` (ports, args, opt-in viewer)

Useful knobs you’ll likely tweak:

- `sensory_cortex`: grid size (`--nx/--ny/--nz`), timing (`--dt`, `--hz`), injectors (`--enable-eye`, `--enable-nose`), optional short-term context hooks (`--arena-cap`, `--enable-astro`)
- `cognitive_labeler`: attention aperture (`--attention-threshold`) and cluster filters (`--min-mass`, `--min-count`)
- `qualia_viewer.py`: render threshold (`--thr`) and max points (`--max`)

## Documentation index (recommended reading order)

1. `SRC_USAGE.md` - run it, change parameters, generate synthetic data
2. `theory.md` - equations + direct mapping to the Rust implementation
3. `../SUMMARY/2026-01-13_WavePSI_src_project_comprehensive_essay.md` - longer narrative deep dive (archival)

## Contributing

If you’re extending the model or adding modules:

- Keep message formats stable (`FieldState`, `LabelMessage`) so the pipeline stays interoperable.
- Prefer adding new experimental features behind flags (e.g., `--enable-*`) to preserve reproducibility.
- For Rust formatting: run `cargo fmt` inside `src/RUST/`.

## License

No explicit open-source license is included in this repository yet. If you intend to publish this publicly as open source, add a `LICENSE` file at the repo root (and consider adding a `CITATION.cff` if you want scholarly attribution conventions).

