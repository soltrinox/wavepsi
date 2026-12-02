//! Cognitive Labeler - Attention Mask, Clustering, and Labeling
//!
//! This application subscribes to field state updates, detects clusters of high activity,
//! and publishes label messages containing cluster features for downstream processing.

use anyhow::Context as _; // Error context utilities
use clap::Parser; // Command-line argument parsing
use qualia_core::{pos_from_idx, ClusterFeature, FieldState, LabelMessage, Vec3}; // Core types
use std::collections::VecDeque; // Queue for BFS clustering

/// Command-line arguments structure for cognitive_labeler application.
///
/// Defines network addresses and clustering parameters.
#[derive(Parser, Debug)]
#[command(name = "cognitive_labeler", about = "Attention mask + clustering + labeling")]
struct Args {
    /// ZeroMQ SUB address to connect to (sensory_cortex field publisher).
    /// Format: "tcp://host:port" or "ipc://path"
    #[arg(long, default_value = "tcp://127.0.0.1:5555")]
    sub_addr: String,

    /// ZeroMQ PUB address to bind (labels publisher).
    /// Format: "tcp://host:port" or "ipc://path"
    #[arg(long, default_value = "tcp://127.0.0.1:5556")]
    pub_addr: String,

    /// Attention aperture threshold on amplitude.
    /// Only nodes with amplitude >= threshold are considered for clustering.
    #[arg(long, default_value_t = 0.08)]
    attention_threshold: f32,

    /// Minimum cluster mass to report.
    /// Clusters with total mass (sum of amplitudes) < min_mass are filtered out.
    #[arg(long, default_value_t = 1.2)]
    min_mass: f32,

    /// Minimum cluster voxel count to report.
    /// Clusters with fewer than min_count voxels are filtered out.
    #[arg(long, default_value_t = 24)]
    min_count: u32,
}

/// Main entry point for the cognitive labeler.
///
/// Sets up ZeroMQ subscriber for field stream and publisher for label stream,
/// then runs main loop that clusters field activity and publishes labels.
///
/// # Returns
/// * `Ok(())` - Success (runs indefinitely until interrupted)
/// * `Err` - Error during initialization or runtime
fn main() -> anyhow::Result<()> {
    // Parse command-line arguments
    let args = Args::parse();

    // Initialize ZeroMQ context
    let ctx = zmq::Context::new();

    // Create SUB socket for receiving field updates
    let sub = ctx.socket(zmq::SUB).context("create SUB socket")?;
    // Connect to field publisher
    sub.connect(&args.sub_addr)
        .with_context(|| format!("connect SUB to {}", args.sub_addr))?;
    // Subscribe to "field" topic only
    sub.set_subscribe(b"field")
        .context("subscribe to topic 'field'")?;

    // Create PUB socket for publishing label messages
    let pub_sock = ctx.socket(zmq::PUB).context("create PUB socket")?;
    // Bind publisher to specified address
    pub_sock
        .bind(&args.pub_addr)
        .with_context(|| format!("bind PUB to {}", args.pub_addr))?;

    // Print startup information
    eprintln!(
        "cognitive_labeler: SUB {} (field)  -> PUB {} (labels)",
        args.sub_addr, args.pub_addr
    );

    // Main event loop (runs indefinitely)
    loop {
        // Receive multipart message (topic + payload)
        let parts = sub.recv_multipart(0).context("recv multipart")?;
        // Validate message format (should be [topic, payload])
        if parts.len() != 2 {
            continue; // Skip malformed messages
        }
        // Get payload (second part)
        let payload = &parts[1];
        // Deserialize field state from msgpack
        let field: FieldState = rmp_serde::from_slice(payload).context("decode FieldState")?;

        // Cluster field activity using BFS flood-fill
        let clusters = cluster_field(&field, args.attention_threshold, args.min_mass, args.min_count);

        // Create label message with cluster information
        let msg = LabelMessage {
            step: field.step, // Copy simulation step
            t_sec: field.t_sec, // Copy simulation time
            attention_threshold: args.attention_threshold, // Include threshold used
            clusters, // Include detected clusters
        };

        // Serialize label message to msgpack
        let out = rmp_serde::to_vec_named(&msg).context("encode LabelMessage")?;
        // Publish label message under "label" topic
        pub_sock
            .send_multipart([b"label".as_slice(), out.as_slice()], 0)
            .context("publish LabelMessage")?;
    }
}

/// Cluster field activity using BFS flood-fill algorithm.
///
/// Detects connected regions of high activity (above threshold) and computes
/// cluster features including mass, centroid, and dominant qualia channel.
///
/// # Arguments
/// * `field` - Field state to cluster
/// * `thr` - Attention threshold (minimum amplitude to include in cluster)
/// * `min_mass` - Minimum cluster mass to report (sum of amplitudes)
/// * `min_count` - Minimum cluster voxel count to report
///
/// # Returns
/// * `Vec<ClusterFeature>` - Detected clusters (sorted by mass, descending)
fn cluster_field(
    field: &FieldState,
    thr: f32,
    min_mass: f32,
    min_count: u32,
) -> Vec<ClusterFeature> {
    // Extract grid dimensions and convert to usize
    let [nx, ny, nz] = field.dims; // Get dimensions as [u32; 3]
    let nx = nx as usize; // Convert to usize
    let ny = ny as usize; // Convert to usize
    let nz = nz as usize; // Convert to usize
    let n = nx * ny * nz; // Calculate total number of voxels

    // Visited flag array (one per voxel) for BFS traversal
    let mut visited = vec![false; n];
    // Output vector for detected clusters
    let mut out = Vec::new();
    // Next cluster ID to assign (starts at 1)
    let mut next_id: u32 = 1;

    // Closure to get 6-neighbor indices (x±1, y±1, z±1)
    let neighbors = |idx: usize, nx: usize, ny: usize, nz: usize| -> [Option<usize>; 6] {
        // Convert linear index to 3D coordinates
        let x = idx % nx; // X coordinate
        let y = (idx / nx) % ny; // Y coordinate
        let z = idx / (nx * ny); // Z coordinate
        // Return 6 neighbors (None if out of bounds)
        [
            if x > 0 { Some(idx - 1) } else { None }, // X-1 (left)
            if x + 1 < nx { Some(idx + 1) } else { None }, // X+1 (right)
            if y > 0 { Some(idx - nx) } else { None }, // Y-1 (down)
            if y + 1 < ny { Some(idx + nx) } else { None }, // Y+1 (up)
            if z > 0 { Some(idx - nx * ny) } else { None }, // Z-1 (back)
            if z + 1 < nz { Some(idx + nx * ny) } else { None }, // Z+1 (front)
        ]
    };

    // Iterate over all voxels to find cluster seeds
    for start in 0..n {
        // Skip if already visited (part of another cluster)
        if visited[start] {
            continue;
        }
        // Get amplitude at this voxel
        let a0 = field.nodes[start].a;
        // Skip if below threshold (not part of any cluster)
        if a0 < thr {
            continue;
        }

        // BFS flood-fill: explore connected region starting from this voxel
        // Accumulate qualia channel amplitudes (for dominant channel detection)
        let mut q_amp = [0.0f32; 256]; // One bucket per possible qualia channel
        let mut mass = 0.0f32; // Total mass (sum of amplitudes)
        let mut count: u32 = 0; // Number of voxels in cluster
        // Weighted centroid (will be normalized by mass later)
        let mut centroid = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

        // BFS queue for flood-fill traversal
        let mut queue = VecDeque::new();
        visited[start] = true; // Mark seed as visited
        queue.push_back(start); // Add seed to queue

        // Process queue until empty (flood-fill complete)
        while let Some(idx) = queue.pop_front() {
            let node = field.nodes[idx]; // Get node at current index
            // Skip if below threshold (boundary of cluster)
            if node.a < thr {
                continue;
            }
            let w = node.a; // Use amplitude as weight
            mass += w; // Accumulate mass
            count += 1; // Increment voxel count

            // Get 3D position of this voxel
            let p = pos_from_idx(idx, field.dims, field.spacing);
            // Accumulate weighted centroid (weighted by amplitude)
            centroid.x += p.x * w; // X component
            centroid.y += p.y * w; // Y component
            centroid.z += p.z * w; // Z component

            // Accumulate qualia channel amplitudes (for dominant channel)
            q_amp[node.q as usize] += w;

            // Explore neighbors (6-neighbor connectivity)
            for nb in neighbors(idx, nx, ny, nz) {
                if let Some(j) = nb {
                    // If neighbor not visited, mark and enqueue
                    if !visited[j] {
                        visited[j] = true; // Mark as visited
                        // Enqueue even if below threshold; we'll drop quickly when popped
                        queue.push_back(j);
                    }
                }
            }
        }

        // Filter clusters by minimum size and mass
        if count < min_count || mass < min_mass {
            continue; // Skip small clusters
        }

        // Normalize centroid by mass (convert to actual centroid position)
        let inv = 1.0 / mass.max(1e-6); // Avoid division by zero
        centroid.x *= inv; // Normalize X
        centroid.y *= inv; // Normalize Y
        centroid.z *= inv; // Normalize Z

        // Find dominant qualia channel (channel with highest amplitude sum)
        let (dominant_q, _) = q_amp
            .iter() // Iterate over qualia channel amplitudes
            .enumerate() // Get (channel_id, amplitude) pairs
            .take(16) // Limit to first 16 channels (simulator uses 0..=7, but keep headroom)
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)) // Find max
            .unwrap_or((0, &0.0)); // Default to channel 0 if empty

        // Create cluster feature and add to output
        out.push(ClusterFeature {
            id: next_id, // Assign unique cluster ID
            mass, // Total cluster mass
            centroid, // Weighted centroid position
            count, // Number of voxels
            dominant_q: dominant_q as u8, // Dominant qualia channel
        });
        next_id += 1; // Increment ID for next cluster
    }

    // Sort clusters by mass (descending: largest first)
    out.sort_by(|a, b| b.mass.partial_cmp(&a.mass).unwrap_or(std::cmp::Ordering::Equal));
    out // Return sorted cluster list
}

