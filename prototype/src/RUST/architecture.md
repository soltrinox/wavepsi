# RUST Workspace Architecture

This directory is a **Cargo workspace** containing one shared library crate (`qualia_core`) and three binary crates (the “cortexes”):

- `qualia_core`: shared domain model + simulation step + injectors + snapshot arena
- `sensory_cortex`: simulator + publisher of `FieldState`
- `cognitive_labeler`: attention/clustering + publisher of `LabelMessage`
- `collapse_logger`: subscriber/logger that combines field + labels into JSONL

## Workspace topology (high-level data flow)

```mermaid
flowchart LR
  subgraph SIM["sensory_cortex (simulator)"]
    SC["Step qualia field\n(build inj → step_field → publish)"]
  end

  subgraph CORE["qualia_core (shared)"]
    QC["FieldState / NodeState\nstep_field()\nModalityInjectors\nTensorArena"]
  end

  subgraph LABEL["cognitive_labeler (attention)"]
    CL["Cluster voxels ≥ threshold\nEmit LabelMessage"]
  end

  subgraph LOG["collapse_logger (logging)"]
    LG["Poll field+label\nWrite JSONL"]
  end

  SC -->|ZeroMQ PUB topic: field\nmsgpack FieldState| CL
  SC -->|ZeroMQ PUB topic: field\nmsgpack FieldState| LG
  CL -->|ZeroMQ PUB topic: label\nmsgpack LabelMessage| LG

  QC -. used by .- SC
  QC -. used by .- CL
  QC -. used by .- LG
```

## Wire formats (topics)

- **`field`**: msgpack payload of `qualia_core::FieldState`
- **`label`**: msgpack payload of `qualia_core::LabelMessage`

## Core index/layout invariants

- **Flattening order**: field voxels are stored x-fastest:
  - \(idx = x + nx \cdot (y + ny \cdot z)\)
- **Array lengths**: `FieldState.nodes.len() == nx * ny * nz`

## “Fundamental transformers” (where state changes)

At a system level, the primary “transformers” (pure/impure steps that move data forward) are:

- `sensory_cortex`: **`FieldState(t)` → `FieldState(t+dt)`** (via `qualia_core::step_field`)
- `cognitive_labeler`: **`FieldState` → `LabelMessage`** (via `cluster_field` BFS flood fill)
- `collapse_logger`: **`(FieldState, LabelMessage?)` → JSONL LogRecord** (via polling + last-label pairing)

