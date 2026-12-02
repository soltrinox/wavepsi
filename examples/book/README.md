# WavePSI book examples

Both scripts use the Python standard library. Run them from the repository root to see the worked calculations and check their embedded assertions.

## Overlap tensors

```sh
python3 examples/book/overlap_tensors.py
```

The five-item example prints the membership, overlap, thread, and facet calculations. It reports the triple overlap `0.0216`, the pair-aware score `0.5571` for item 2 and class 1, retained pairs `[[0, 1], [1, 2]]`, and no stored triple.

## Field convergence

```sh
python3 examples/book/field_convergence.py
```

The field solve reports bubble B as the only sink, coherence `0.983462` to six decimal places, and `broadcast True` under the fixture's criterion. The manuscript prose gives the inward margin as `0.125452`. The script sorts the sign-reversed divergences and computes `0.254278` to six places. Both values pass the `0.05` threshold. The extracted script retains the manuscript code.

## Source

Edition `theory-first-chapter-reviews-2026-12-02`, file `source/book.md`. Source SHA-256 `ae8f887002f8a7d310ad0a899030e327c401a5aac8c2aa0d6b1549511b5ee4d9`.

| Script | Section anchor | Source lines | Script SHA-256 |
| --- | --- | --- | --- |
| [Overlap tensors](overlap_tensors.py) | §22.12 `a-reproducible-five-item-calculation` | 3795-3922 | `9a9c966943c678370b10e1137f7084b775e80c1d996b9ffcb4cad3d821a3a3d0` |
| [Field convergence](field_convergence.py) | §23.15 `reproducible-source-field-sink-criterion-example` | 4715-4819 | `5720a7ba603d8b2d2733eda7ddf26a06ffc0f8138227c8508dfc534837e091f4` |

Extraction removed the four spaces used to mark each Markdown code block. The calculations, nested indentation, and assertions are unchanged.
