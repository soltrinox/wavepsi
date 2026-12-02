# `sensory_cortex` Architecture

`sensory_cortex` is the **qualia field simulator** and the upstream publisher for the system. It owns the realtime loop that:

- generates modality injection (`inj[]`)
- advances the field (`qualia_core::step_field`)
- optionally snapshots into a `qualia_core::TensorArena`
- publishes `qualia_core::FieldState` via ZeroMQ under topic `"field"`

## Entry point

- `src/main.rs`: `fn main() -> anyhow::Result<()>`

## Primary local “classes” (Rust structs)

- `Args` (CLI config)
  - network: `pub_addr`
  - grid: `nx`, `ny`, `nz`, `spacing`
  - timing: `dt`, `hz`
  - noise: `spikes_per_tick`, `spike_amp_max`
  - arena: `arena_cap`, `print_addr`
  - astro: `enable_astro`, `astro_tau`, `astro_gain`
  - injectors: `enable_eye`, `enable_nose`

## Primary external types used

- `qualia_core::FieldState`, `qualia_core::NodeState`
- `qualia_core::DecayParams`, `qualia_core::LocalCoeffs`
- `qualia_core::CompositeInjector` (+ `EyeInjector`, `NoseInjector`, `BaselineNoiseInjector`)
- `qualia_core::TensorArena`
- ZeroMQ PUB socket (`zmq::PUB`)

## Fundamental transformers (what changes state)

### Transformer: (injectors + spotlight) → `inj[]`

At each tick, `inj` is a `Vec<f32>` sized to the number of voxels and is **additive**:

- `CompositeInjector.inject(...)` adds the enabled modalities (eye/nose/noise).
- If `--enable-eye` is **false**, an additional “legacy spotlight” injection is added (fallback pattern).

### Transformer: `FieldState(t)` → `FieldState(t+dt)` via `step_field`

`step_field(&mut field, dt, &inj, params, local_coeffs.as_ref())` mutates:

- per-voxel dynamics (refractory, saturation gate, decay, diffusion)
- `field.step += 1`
- `field.t_sec += dt`

### Transformer: `FieldState` → msgpack payload → ZeroMQ multipart publish

`FieldState` is encoded to msgpack (`rmp-serde`) and published as:

- topic `"field"` (first frame)
- msgpack payload (second frame)

### Transformer (optional): `FieldState` → `TensorAddr` snapshot

If `--arena-cap > 0`, the simulator deposits each tick into a `TensorArena` ring buffer.

## Conditional logic (primary branches)

- **Arena enable**:
  - if `arena_cap > 0`: create `TensorArena::new(arena_cap)` and `deposit(&field)` each tick
  - else: no snapshotting
- **Astro enable**:
  - if `enable_astro`: allocate `LocalCoeffs::empty()` and set `astro = Some(vec![0.0; n])`
  - each tick, update astro state as bounded low-pass:
    - `target = clamp01(astro_gain * node.a)`
    - `astro[i] = clamp01(astro[i] + k*(target-astro[i]))`, where `k = min(1, dt/tau)`
- **Eye enable**:
  - if `enable_eye`: add `EyeInjector`
  - else: apply “legacy spotlight” injection each tick
- **Nose enable**:
  - if `enable_nose`: add `NoseInjector`
- **Noise**:
  - always enabled via `BaselineNoiseInjector` (sparse random spikes)

## Mermaid: end-to-end flow (runtime loop)

```mermaid
flowchart TD
  A["Parse Args"] --> B["Initialize FieldState\n(nodes zeroed, q random 0..7)"]
  B --> C["params = DecayParams::default()"]
  C --> D{"arena_cap > 0?"}
  D -- yes --> E["arena = TensorArena(capacity)"]
  D -- no --> F["arena = None"]
  E --> G
  F --> G
  G{"enable_astro?"} -- yes --> H["local_coeffs = LocalCoeffs::empty()\nastro = vec![0;n]"]
  G -- no --> I["local_coeffs = None"]
  H --> J
  I --> J
  J["Build CompositeInjector\n(+eye?) (+nose?) +noise(always)"] --> K["Bind ZeroMQ PUB\n(topic field)"]
  K --> L["MAIN LOOP (forever)"]

  L --> M["inj = vec![0;n]\nCompositeInjector.inject(additive)"]
  M --> N{"enable_eye?"}
  N -- no --> O["Add legacy spotlight injection\n(additive)"]
  N -- yes --> P["(no spotlight)"]
  O --> Q
  P --> Q
  Q["step_field(field, dt, inj, params, local_coeffs?)"] --> R{"enable_astro?"}
  R -- yes --> S["Update astro field\n(low-pass to clamp01(gain*a))"]
  R -- no --> T["skip astro update"]
  S --> U
  T --> U
  U{"arena enabled?"} -- yes --> V["addr = arena.deposit(field)\n(print if requested)"]
  U -- no --> W["skip deposit"]
  V --> X
  W --> X
  X["Serialize FieldState (msgpack)\nSend multipart: [field, payload]"] --> Y["Rate limit to hz\n(sleep/catch-up)"]
  Y --> L
```

