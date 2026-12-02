# Source and release record

## Reading-edition anchor

WavePSI, December 1, 2026, Appendices A through C reading edition. Chapter 22 begins on PDF page 442, the reproduction procedure is section 22.20 on PDF page 466, and the original rose comparison is Figure 22.2.

| Source | SHA-256 |
| --- | --- |
| `READING-EDITION.pdf` | `3658d305f07182f55d4eecf337ac5a46e610e40847dacc8af68df5bd28e75d8e` |
| Matching `source/book.md` | `65fa9548b67bcc7d7fe962dfbd57f77a2e1287ae1fa28a022ea7d19bb5026118` |

## Imports

- The corrected graph-query source and observations come from the ArtGenIntel DEMO, the WavePSI C17 source packet, and the C17 validation outputs. September 26 identifies the earlier evaluation cohort. Its Rust modules, scenario JSON, and theory guide were recovered from local editor history and matched the exact historical audit digests. Both revisions use the same pinned Cargo manifest and lockfile.
- The 3D field prototype was imported from the tracked `src/` tree of project `eni6ma/WavePsi` at `b451a016e51820a1f11ceb6fd9e46feb36a7750a`. Its synthetic NPZ and matching metadata are part of that tree. The manifest records punctuation normalization and removal of machine-specific paths in a documentation example and a source comment.
- The original browser demo source is inventoried separately. New logs, builds, package caches, and working-directory history are outside the import lists.

Verification of implementation behavior is recorded against these inputs. Comparisons that use captured September 26 or September 27 traces retain each capture's date and source association. Verification reruns write separate output files.

## Release authorization

The rights holder authorized public redistribution of the WavePSI-authored code, documentation, scenario configuration, and synthetic data under the [MIT License](../LICENSE) on December 1, 2026. The copyright notice identifies Rosario Cybernetics. The prototype Rust crates retain their `MIT OR Apache-2.0` terms, and externally sourced components retain their upstream terms and attribution. [Public repository](https://github.com/soltrinox/wavepsi)
