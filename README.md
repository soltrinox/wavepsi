# WavePSI Code and Data

This repository contains the graph-query simulator and run data cited in Chapter 22 of the December 1, 2026 WavePSI reading edition. It also contains a separately developed 3D field and labeling prototype for synthetic research. Both are starting points for software development and experiments with simulated inputs.

| Directory | Contents |
| --- | --- |
| [Book companion](book-companion/README.md) | Corrected September 27 simulator, recovered September 26 simulator, five recorded traces, and Figure 22.2 analysis. |
| [Field prototype](prototype/src/README.md) | Synthetic sensory generator, field simulator, labeler, logger, and Python viewers from GitLab commit `b451a016e51820a1f11ceb6fd9e46feb36a7750a`. |
| [Historical browser demo](historical/browser-demo/README.md) | Original browser, server, and launch source. |

## Run the checks

Install Rust and Cargo 1.89.0, Python 3.13, Make, and a C/C++ build toolchain for the Rust prototype's ZeroMQ dependency. Verification uses local Unix-domain IPC sockets and is intended for macOS and Linux. The captured reference environment was macOS on Apple Silicon. Cargo downloads locked dependencies on the first build unless they are already cached.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r prototype/requirements-verify.txt
make verify PYTHON=.venv/bin/python
```

`make verify-sources` checks imported file hashes. Each run creates a timestamped subdirectory under `artifacts/verification/`. Set `VERIFY_OUTPUT` to choose its location. `make verify-book` uses only Python's standard library and Rust. `make verify-prototype` runs the five-crate workspace tests and the four-process synthetic smoke test. The visualizers have separate dependencies in the imported `prototype/src/PYTHON/requirements.txt`.

```sh
make verify-companion
```

This produces `artifacts/wavepsi-companion-2026-11-01.zip` and runs the book checks from a clean extraction. The date in the filename is the book's companion designation. The [book companion guide](book-companion/README.md) shows direct simulator and chart commands.

## Develop the model

Start with the [chapter-to-code map](docs/DEVELOPMENT.md). Use a distinct profile name for changes to runtime behavior and a new record for each run. The recorded fixtures identify software behavior and preserve the distinction between the two simulator revisions and the 3D field prototype.

The field prototype logger pairs each field step with the latest label it has received. Its cluster summaries can lag the field by a step. The verification report compares summaries with their same-step and preceding-step label messages. The original logs and synthetic outputs retain the prototype's observed behavior.

## Source and license

Each import has a `SOURCES.json` with file-level SHA-256 provenance. Archived upstream Markdown with normalized punctuation records the original digest as well as the imported one. [Source and release record](docs/PROVENANCE.md)

Rosario Cybernetics releases WavePSI-authored source code, documentation, scenario configurations, and synthetic data under the [MIT License](LICENSE). The prototype Rust crates retain their `MIT OR Apache-2.0` terms. [Apache License 2.0 text](LICENSES/Apache-2.0.txt)
