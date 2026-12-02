# `cognitive_labeler` Architecture

`cognitive_labeler` is the **attention / clustering / labeling** stage. It subscribes to `FieldState` updates, detects clusters of activity, and publishes a `LabelMessage` containing `ClusterFeature`s.

## Entry point

- `src/main.rs`: `fn main() -> anyhow::Result<()>`

## Primary local “classes” (Rust structs)

- `Args` (CLI config)
  - `sub_addr`: where to subscribe to `"field"` (from `sensory_cortex`)
  - `pub_addr`: where to publish `"label"`
  - `attention_threshold`: amplitude threshold for inclusion in clustering
  - `min_mass`: filter out small clusters by summed amplitude
  - `min_count`: filter out small clusters by voxel count

## Primary external types used

- `qualia_core::FieldState`
- `qualia_core::{ClusterFeature, LabelMessage, Vec3}`
- `qualia_core::pos_from_idx` for physical centroid calculation
- ZeroMQ SUB/PUB sockets

## Fundamental transformer: `FieldState` → `LabelMessage`

Per received `"field"` message:

1. Decode msgpack to `FieldState`.
2. Compute clusters via `cluster_field(...)`.
3. Construct `LabelMessage { step, t_sec, attention_threshold, clusters }`.
4. Encode msgpack and publish under `"label"`.

## Clustering algorithm (`cluster_field`)

### Core idea

Treat the field as a 3D grid graph with **6-neighbor connectivity** (±x, ±y, ±z). A voxel belongs to a cluster if:

- it has not been visited, and
- `node.a >= attention_threshold`

From each seed voxel above threshold, perform a **BFS flood-fill** to collect a connected component.

### Per-cluster accumulated features (“transformers”)

During BFS, the algorithm accumulates:

- **Mass**: `mass += node.a`
- **Count**: `count += 1`
- **Centroid (weighted)**:
  - `p = pos_from_idx(idx, dims, spacing)`
  - `centroid += p * node.a`
  - after BFS: `centroid /= mass`
- **Dominant qualia channel**:
  - bucket amplitude by `q`: `q_amp[node.q] += node.a`
  - `dominant_q = argmax(q_amp[0..16])` (first 16 channels scanned for headroom)

### Conditional logic (filters)

After BFS completes for a candidate cluster:

- if `count < min_count`: drop cluster
- if `mass < min_mass`: drop cluster
- else: emit `ClusterFeature { id, mass, centroid, count, dominant_q }`

Finally, emitted clusters are sorted by `mass` descending.

### Complexity notes

- **Time**: O(N) in number of voxels for the scan + BFS total, since each voxel is visited once.
- **Space**: `visited: Vec<bool>` size N; BFS queue worst-case size O(N).

## Mermaid: end-to-end flow

```mermaid
flowchart TD
  A["ZeroMQ SUB recv: [field, payload]"] --> B["Decode msgpack → FieldState"]
  B --> C["cluster_field(field, thr, min_mass, min_count)"]
  C --> D["Build LabelMessage\n(step, t_sec, thr, clusters)"]
  D --> E["Encode msgpack"]
  E --> F["ZeroMQ PUB send: [label, payload]"]
```

## Mermaid: clustering (BFS flood fill)

```mermaid
flowchart TD
  S["for start in 0..N"] --> T{"visited[start]?"}
  T -- yes --> S
  T -- no --> U{"a[start] >= thr?"}
  U -- no --> S
  U -- yes --> V["Initialize accumulators:\nmass=0, count=0, centroid=0\nq_amp[]=0\nqueue=[start]; visited[start]=true"]
  V --> W{"queue empty?"}
  W -- no --> X["idx = pop_front()"]
  X --> Y{"a[idx] >= thr?"}
  Y -- no --> W
  Y -- yes --> Z["Accumulate:\nmass+=a; count++\ncentroid += pos(idx)*a\nq_amp[q]+=a"]
  Z --> AA["For each 6-neighbor j:\nif !visited[j] { visited[j]=true; push_back(j) }"]
  AA --> W
  W -- yes --> AB{"count < min_count OR mass < min_mass?"}
  AB -- yes --> S
  AB -- no --> AC["centroid /= mass\n dominant_q=argmax(q_amp)\n emit ClusterFeature(id++)"]
  AC --> S
```
