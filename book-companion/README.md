# WavePSI book companion

This package accompanies Chapter 22 of the December 1, 2026 reading edition. It uses the book's companion designation `wavepsi-companion-2026-11-01`.

Rosario Cybernetics releases the companion's WavePSI-authored source code, documentation, scenario configurations, and synthetic data under the MIT License. The license text is at the root of the companion ZIP and the Git repository.

- `rust-sim/` and `scenario.data.001.json` are the September 27, 2026 corrected graph-query simulator and input.
- `historical/2026-09-26/` holds the earlier simulator and input used to capture the three September 26 traces.
- `data/recorded/` holds the fixed traces, grouped by capture date. Figure 22.2 uses the two September 26 Rose traces. The two September 27 Rose traces record the corrected profile.
- `SOURCES.json` records the file-level checksums. Each theory guide is a punctuation-normalized copy of the corresponding source guide.

## Run the corrected simulator

With Rust and Cargo 1.89.0 available, create a new run directory from this package's root and write the output there.

```sh
run_dir=$(mktemp -d)
cargo run --locked --manifest-path rust-sim/Cargo.toml -- \
  --scenario rose --config scenario.data.001.json --dt 0.05 \
  --output "$run_dir/rose.jsonl" --ttl-ms 3000 --seed 42
```

The scenario selector accepts `rose`, `parrot`, and `both`. This CLI runs the threaded orchestrator. Its worker message arrival order can change the observed frames even when explicit inputs are identical. The CLI accepts `--dt` and `--seed`, but its orchestrator uses internal worker controls. The retained single-loop function has distinct update, reset, and readout behavior. The `both` profile runs independent scenarios in parallel and can emit an overwatch aggregate when their terminal model times are within 50 ms. `readout_*` fields name model outputs. `qualia_*` fields are historic wire aliases in the corrected profile.

## Verify and plot

```sh
python3 verify.py --output "$(mktemp -d)"
```

Verification runs both simulator revisions and checks the recorded trace fixtures. The original September 26 crate has zero built-in tests, so it is exercised through its CLI as well. Fresh samples are checked for behavior and schema. Figure 22.2 is checked against its recorded numerical inputs.

To render the two comparison panels from their original observations, install the optional plot dependency in a Python environment and run the figure script.

```sh
python3 -m pip install -r figures/requirements.txt
python3 figures/C17-2-reference-study.py \
  --fixtures data/recorded/2026-09-26 --output-dir "$(mktemp -d)"
```

The original captured-run analysis is also available as `python3 figures/analyze-c17-captures.py --fixtures data/recorded/2026-09-26`.
