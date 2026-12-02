# `collapse_logger` Architecture

`collapse_logger` is the **observer/logger** stage. It subscribes to:

- `"field"`: `qualia_core::FieldState` (from `sensory_cortex`)
- `"label"`: `qualia_core::LabelMessage` (from `cognitive_labeler`)

It pairs each field snapshot with the **most recently received** label message and writes a compact record as **JSONL** for replay/analysis.

## Entry point

- `src/main.rs`: `fn main() -> anyhow::Result<()>`

## Primary local “classes” (Rust structs)

- `Args` (CLI config)
  - `field_addr`: subscribe address for `"field"`
  - `label_addr`: subscribe address for `"label"`
  - `out_dir`: where to write `{out_dir}/collapse_log.jsonl`
- `LogRecord<'a>` (serialized)
  - `wall_ms`: wall-clock elapsed since start
  - `step`, `t_sec`: simulation metadata
  - `active_points`: number of voxels with `a >= 0.02`
  - `top_clusters`: first 8 clusters from the last label message (borrowed slice)

## Primary external types used

- `qualia_core::FieldState`
- `qualia_core::LabelMessage`
- ZeroMQ SUB sockets + `zmq::poll`
- `serde_json` for JSON writing

## Fundamental transformers & conditional logic

### Transformer: poll sockets → last-known labels (stateful)

- Uses `zmq::poll` over two SUB sockets.
- If the label socket is readable:
  - attempts to decode `LabelMessage`
  - stores it as `last_labels: Option<LabelMessage>`

This is the key “stateful transformer”: **labels are latched** until replaced.

### Transformer: FieldState → LogRecord → JSONL

When the field socket is readable:

1. Decode `FieldState`.
2. Compute `active_points = count(node.a >= 0.02)`.
3. Choose labels:
   - if `last_labels.is_some()`: use it
   - else: use an “empty” label message with no clusters
4. Slice top clusters:
   - if clusters > 8: take first 8
   - else: take all
5. Write one JSON object + newline to `collapse_log.jsonl`.

### Conditionals (primary branches)

- **No labels yet**: field records still write with an empty cluster list.
- **Labels lag fields**: field records use the most recent label (not necessarily same step).
- **Top-cluster truncation**: always cap to 8 clusters for log size.

## Mermaid: runtime flow

```mermaid
flowchart TD
  A["Startup:\ncreate out_dir\nopen collapse_log.jsonl\nconnect SUB(field), SUB(label)\nsubscribe topics"] --> B["MAIN LOOP"]
  B --> C["poll(field,label) timeout=100ms"]

  C --> D{"label readable?"}
  D -- yes --> E["recv label multipart\n(if len==2)\ndecode msgpack → LabelMessage\nlast_labels = Some(msg)"]
  D -- no --> F["(skip label update)"]
  E --> G
  F --> G

  G{"field readable?"} -- no --> B
  G -- yes --> H["recv field multipart\n(if len==2)\ndecode msgpack → FieldState"]
  H --> I["active_points = count(a>=0.02)"]
  I --> J{"last_labels exists?"}
  J -- yes --> K["labels = last_labels"]
  J -- no --> L["labels = empty LabelMessage\n(clusters=[])"]
  K --> M
  L --> M
  M["top = first 8 clusters (or all)\nrec = {wall_ms, step, t_sec, active_points, top_clusters}"] --> N["write JSON\nwrite newline\nbest-effort flush"]
  N --> B
```

