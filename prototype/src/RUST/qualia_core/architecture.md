# `qualia_core` Architecture

`qualia_core` is the shared **domain model + core algorithms** crate. All cortex binaries depend on it.

## Responsibilities

- **Data model**: `FieldState`, `NodeState`, `Vec3`
- **Simulation step**: `step_field` (injection + gating + refractory + decay + diffusion)
- **Coordinate utilities**: `xyz_from_idx`, `pos_from_idx`
- **Modality injectors**: `ModalityInjector` + implementations (`EyeInjector`, `NoseInjector`, `BaselineNoiseInjector`, `CompositeInjector`)
- **Snapshot storage**: `TensorArena` ring buffer + packed address `TensorAddr`
- **Label types**: `ClusterFeature`, `LabelMessage` (produced by `cognitive_labeler`)

## Module structure

- `src/lib.rs`
  - Public structs: `Vec3`, `NodeState`, `FieldState`, `ClusterFeature`, `LabelMessage`, `DecayParams`, `LocalCoeffs`
  - Public fns: `clamp01`, `logistic`, `sat_gate`, `step_field`, `xyz_from_idx`, `pos_from_idx`
  - Re-exports: `tensor_arena::*`, `modality::*`
- `src/modality.rs`
  - Trait: `ModalityInjector`
  - Structs: `EyeInjector`, `NoseInjector`, `BaselineNoiseInjector`, `CompositeInjector`
- `src/tensor_arena.rs`
  - `TensorAddr`, `TensorSliceMeta`, `TensorArena`

## Core invariants

- **Flattening order** is x-fastest:
  - \(idx = x + nx \cdot (y + ny \cdot z)\)
- **Sizes must match**:
  - `FieldState.nodes.len()` must equal \(nx \cdot ny \cdot nz\)
  - `inj.len()` passed to `step_field` must equal `FieldState.nodes.len()`

## Fundamental transformers & conditional logic

### Transformer: injection buffer → `step_field`

`step_field(field, dt, inj, params, local_coeffs)` advances the simulation by **one tick**.

Key conditional/branching logic inside `step_field`:

- **Refractory gate**:
  - If `node.r > 0`, then `u = 0` (blocks injection), otherwise `u = inj[i]`
- **Saturation gate**:
  - `g = sat_gate(node.s, theta, k)` smoothly opens when `s` crosses `theta`
  - amplitude update uses `node.a += (u * dt) * g`
- **Spike threshold → refractory reset**:
  - if `u >= spike_thresh`, set `node.r = tau_ref`
- **LocalCoeffs activation**:
  - If `local_coeffs` is present, `step_field` may use per-voxel decay/diffusion:
    - Prefer explicit maps (`tau_decay_map`, `tau_sat_map`, `d_map`)
    - Else if `astro` present, compute:
      - `tau_local = base_tau * (1 + k_decay * astro[i])`
      - `d_local   = base_d * (1 - k_diff  * astro[i])`
    - Else fall back to global `params`
- **Diffusion pass** uses reflecting boundaries (no-flux):
  - neighbors at edges reflect back to the same voxel coordinate

### Transformer: 3D grid → 1D index / physical position

- `xyz_from_idx(idx, dims)` maps linear idx to `(x, y, z)` under x-fastest ordering.
- `pos_from_idx(idx, dims, spacing)` maps idx to `Vec3` at physical position.

### Transformer: Field snapshot → addressable time-slice (TensorArena)

`TensorArena` stores time-slices (`FieldState` clones) in a fixed-capacity ring buffer.

Conditional/invalidations:

- **Capacity reached**: deposit overwrites oldest slot and removes its address mapping.
- **Wrap-around**: when `write_pos` wraps to 0, `generation` increments (wrapping add),
  invalidating stale addresses from previous cycles.

## Mermaid: core algorithm flows

### `step_field` (two-pass update)

```mermaid
flowchart TD
  A["Inputs: FieldState, dt, inj[], DecayParams, LocalCoeffs?"] --> B["Validate sizes (nodes == inj == nx*ny*nz)"]
  B --> C["PASS 1 (local, per voxel):\nrefractory countdown\nu = (r>0?0:inj)\nsaturation fill\n gate g = sat_gate(s)\namplitude add\nspike → set refractory\nexp decay/relax (global or LocalCoeffs)"]
  C --> D["PASS 2 (diffusion):\n6-neighbor stencil on amplitude\nreflecting boundaries\nalpha from d and spacing (global or LocalCoeffs)"]
  D --> E["Commit next_a → field.nodes[].a"]
  E --> F["Update metadata: step += 1, t_sec += dt"]
```

### `TensorArena.deposit/get`

```mermaid
flowchart TD
  D0["deposit(FieldState)"] --> D1["slot = write_pos\n gen = generation"]
  D1 --> D2{"slot occupied?"}
  D2 -- yes --> D3["evict: remove addr_map entry\ncount--"]
  D2 -- no --> D4["(no eviction)"]
  D3 --> D5["addr = pack(region_id, slot, gen)"]
  D4 --> D5
  D5 --> D6["store slice(meta + cloned nodes)\naddr_map[addr]= (slot,gen)\ncount++"]
  D6 --> D7["write_pos++ (wrap)"]
  D7 --> D8{"wrapped to 0?"}
  D8 -- yes --> D9["generation++ (wrap)\n(old addrs become stale)"]
  D8 -- no --> D10["done"]
  D9 --> D10

  G0["get(addr)"] --> G1["unpack (region, slot, gen)"]
  G1 --> G2{"region matches?"}
  G2 -- no --> G3["None"]
  G2 -- yes --> G4{"addr_map has addr\nand (slot,gen) match?"}
  G4 -- no --> G3
  G4 -- yes --> G5["return (&meta, &nodes[])"]
```

