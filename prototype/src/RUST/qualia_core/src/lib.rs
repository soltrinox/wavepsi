//! Qualia Core Library
//!
//! This library provides the core data structures and algorithms for the qualia field simulation,
//! including field state management, reaction-diffusion dynamics, and tensor arena storage.

use serde::{Deserialize, Serialize}; // Serialization support for network communication

/// 3D vector structure for spatial coordinates.
///
/// Used to represent positions, centroids, and other 3D spatial quantities
/// in the qualia field coordinate system.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Vec3 {
    /// X coordinate component
    pub x: f32,
    /// Y coordinate component
    pub y: f32,
    /// Z coordinate component
    pub z: f32,
}

/// State of a single voxel/node in the qualia field.
///
/// Each node represents a spatial location in the 3D grid and tracks
/// neural activity state including amplitude, saturation, refractory period, and qualia channel.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NodeState {
    /// Free Ca-like "amplitude" / intensity (what we visualize).
    /// Represents the free calcium-like signal intensity at this voxel.
    /// Range: [0, a_max] where a_max is typically 1.0
    pub a: f32,
    /// Saturation of local buffer/capacity, in [0, 1].
    /// Tracks how full the local buffer/capacity is (CSDG-style).
    /// Used to gate signal propagation: signal only propagates when s > theta.
    pub s: f32,
    /// Refractory time remaining (seconds).
    /// When > 0, the node is in refractory period and blocks injection.
    /// Decrements each timestep: r = max(0, r - dt)
    pub r: f32,
    /// Qualia channel / type id (maps to color).
    /// Identifies which of 8 qualia channels (0-7) this node belongs to.
    /// Used for visualization and clustering.
    pub q: u8,
}

/// Complete state of the qualia field at a point in time.
///
/// Contains all nodes in the 3D grid along with metadata about
/// simulation time, grid dimensions, and spatial spacing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldState {
    /// Simulation step counter (increments each timestep)
    pub step: u64,
    /// Simulation time in seconds (cumulative)
    pub t_sec: f32,
    /// Grid dimensions [nx, ny, nz] (number of voxels in each dimension)
    pub dims: [u32; 3],
    /// Spatial spacing between grid points (arbitrary units)
    pub spacing: f32,
    /// Flattened 3D array in x-fastest order: idx = x + nx*(y + ny*z)
    /// Contains one NodeState for each voxel in the 3D grid
    pub nodes: Vec<NodeState>,
}

/// Feature vector describing a detected cluster in the qualia field.
///
/// Clusters are connected regions of high-amplitude activity that have been
/// identified by the cognitive labeler for attention and labeling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterFeature {
    /// Unique cluster identifier (assigned sequentially)
    pub id: u32,
    /// Total mass of the cluster (sum of amplitudes of all voxels in cluster)
    pub mass: f32,
    /// Weighted centroid position of the cluster in 3D space
    pub centroid: Vec3,
    /// Number of voxels in the cluster
    pub count: u32,
    /// Dominant qualia channel (most common q value in cluster)
    pub dominant_q: u8,
}

/// Message containing labeled clusters from the cognitive labeler.
///
/// Published by cognitive_labeler to downstream processors for attention
/// and higher-level processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelMessage {
    /// Simulation step at which this label was generated
    pub step: u64,
    /// Simulation time in seconds at which this label was generated
    pub t_sec: f32,
    /// Attention threshold used for cluster detection (amplitude threshold)
    pub attention_threshold: f32,
    /// List of detected clusters (sorted by mass, descending)
    pub clusters: Vec<ClusterFeature>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DecayParams {
    /// Exponential amplitude decay constant (seconds).
    pub tau_decay: f32,
    /// Exponential saturation relaxation constant (seconds).
    pub tau_sat: f32,
    /// Diffusion coefficient for spatial spread.
    pub d: f32,
    /// Saturation gate threshold; signal propagates when s > theta.
    pub theta: f32,
    /// Saturation gate softness; lower is sharper threshold.
    pub k: f32,
    /// Max amplitude clamp.
    pub a_max: f32,
    /// Refractory duration set on spike (seconds).
    pub tau_ref: f32,
    /// Minimum injection to trigger refractory reset.
    pub spike_thresh: f32,
}

/// Per-voxel coefficient maps for local astrocyte-modulated decay and diffusion.
/// When provided, these override the global DecayParams values per voxel.
/// This is a phase 2 extension: currently optional and unused, but prepared for future astrocyte integration.
#[derive(Debug, Clone)]
pub struct LocalCoeffs {
    /// Per-voxel tau_decay multipliers (base_tau * (1 + k1*astro)).
    /// If None, use global params.tau_decay for all voxels.
    pub tau_decay_map: Option<Vec<f32>>,
    /// Per-voxel tau_sat multipliers (base_tau_sat * (1 + k1*astro)).
    /// If None, use global params.tau_sat for all voxels.
    pub tau_sat_map: Option<Vec<f32>>,
    /// Per-voxel diffusion coefficients (base_d * (1 - k2*astro)).
    /// If None, use global params.d for all voxels.
    pub d_map: Option<Vec<f32>>,
    /// Astrocyte state field (0..1, evolves over time, modulates the above maps).
    /// If None, local coefficients are not used (fall back to global params).
    pub astro: Option<Vec<f32>>,
    /// Modulation strength for decay (k1 in: tau_local = base * (1 + k1*astro)).
    pub k_decay: f32,
    /// Modulation strength for diffusion (k2 in: d_local = base * (1 - k2*astro)).
    pub k_diff: f32,
}

impl LocalCoeffs {
    /// Create empty local coefficients (all None, uses global params).
    pub fn empty() -> Self {
        Self {
            tau_decay_map: None,
            tau_sat_map: None,
            d_map: None,
            astro: None,
            k_decay: 0.5,
            k_diff: 0.3,
        }
    }

    /// Check if local coefficients are active (astro field is present).
    pub fn is_active(&self) -> bool {
        self.astro.is_some()
    }
}

/// Default implementation for DecayParams.
///
/// Provides sensible default values for the reaction-diffusion system
/// that produce stable, biologically-plausible dynamics.
impl Default for DecayParams {
    /// Create DecayParams with default values.
    ///
    /// # Returns
    /// * `DecayParams` - Default parameter set
    fn default() -> Self {
        Self {
            tau_decay: 3.5, // Amplitude decay time constant (3.5 seconds)
            tau_sat: 8.0, // Saturation relaxation time constant (8.0 seconds)
            d: 0.22, // Diffusion coefficient (spatial spread rate)
            theta: 0.85, // Saturation gate threshold (85% capacity)
            k: 0.06, // Saturation gate softness (smoothing parameter)
            a_max: 1.0, // Maximum amplitude clamp (normalized to 1.0)
            tau_ref: 0.15, // Refractory period duration (0.15 seconds)
            spike_thresh: 0.45, // Minimum injection to trigger refractory reset
        }
    }
}

/// Clamp a value to the range [0, 1].
///
/// Ensures the value is within the normalized range, useful for
/// saturation values, probabilities, and normalized quantities.
///
/// # Arguments
/// * `x` - Input value to clamp
///
/// # Returns
/// * `f32` - Clamped value in [0, 1]
#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.max(0.0).min(1.0) // Clamp: max(0, min(1, x))
}

/// Logistic (sigmoid) function: 1 / (1 + exp(-x)).
///
/// Maps real numbers to (0, 1) with an S-shaped curve.
/// Used for smooth thresholding and gating functions.
///
/// # Arguments
/// * `x` - Input value
///
/// # Returns
/// * `f32` - Logistic output in (0, 1)
#[inline]
pub fn logistic(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp()) // Standard sigmoid: 1/(1 + e^(-x))
}

/// Saturation gate function: smooth threshold based on saturation level.
///
/// Returns a value near 0 when saturation is below threshold,
/// and near 1 when saturation is above threshold. The transition
/// is smoothed by parameter k (smaller k = sharper transition).
///
/// # Arguments
/// * `s` - Current saturation value [0, 1]
/// * `theta` - Threshold value (typically 0.85)
/// * `k` - Smoothness parameter (smaller = sharper, typically 0.06)
///
/// # Returns
/// * `f32` - Gate value in [0, 1] (0 = closed, 1 = open)
#[inline]
pub fn sat_gate(s: f32, theta: f32, k: f32) -> f32 {
    // Smooth threshold: ~0 below theta, ~1 above theta
    // Normalize distance from threshold by smoothness parameter
    logistic((s - theta) / k.max(1e-6)) // Avoid division by zero
}

/// Discrete reaction–diffusion–decay step with saturation + refractory.
///
/// This is intentionally written in a GPU/FPGA-friendly pattern:
/// - pass 1: apply injection + decay locally (no neighbor writes)
/// - pass 2: apply diffusion via 6-neighbor stencil (read-only neighbors; write to buffer)
///
/// Phase 2 extension: `local_coeffs` allows per-voxel astrocyte-modulated decay/diffusion.
/// If `local_coeffs.is_active()`, uses per-voxel coefficients; otherwise uses global `params`.
pub fn step_field(
    field: &mut FieldState,
    dt: f32,
    inj: &[f32],
    params: DecayParams,
    local_coeffs: Option<&LocalCoeffs>,
) -> anyhow::Result<()> {
    // Extract grid dimensions and convert to usize for indexing
    let [nx, ny, nz] = field.dims; // Get dimensions as [u32; 3]
    let nx = nx as usize; // Convert to usize for array indexing
    let ny = ny as usize; // Convert to usize for array indexing
    let nz = nz as usize; // Convert to usize for array indexing
    let n = nx * ny * nz; // Calculate total number of nodes
    // Validate that field and injection arrays have matching sizes
    if field.nodes.len() != n || inj.len() != n {
        anyhow::bail!("field/injection size mismatch"); // Error if sizes don't match
    }

    // Pass 1: local update (no neighbor dependency - GPU/FPGA friendly)
    // Each node is updated independently based only on its own state and injection
    for i in 0..n {
        let node = &mut field.nodes[i]; // Get mutable reference to current node

        // Refractory countdown: decrement remaining refractory time
        // Clamp to zero (can't go negative)
        node.r = (node.r - dt).max(0.0);

        // Injection is blocked during refractory period (spike protection)
        // If node is refractory (r > 0), injection is zero; otherwise use actual injection
        let u = if node.r > 0.0 { 0.0 } else { inj[i] };

        // (A) Update saturation buffer (CSDG-style capacity fill)
        //     Asymptotic fill: ds = u * (1 - s) * dt
        //     Fills faster when buffer is empty, slower when nearly full
        node.s = clamp01(node.s + (u * dt) * (1.0 - node.s));

        // (B) Propagate to free amplitude only when sufficiently saturated
        //     Gate value: g ≈ 0 when s < theta, g ≈ 1 when s > theta
        let g = sat_gate(node.s, params.theta, params.k);
        // Add gated injection to amplitude, clamp to maximum
        node.a = (node.a + (u * dt) * g).min(params.a_max);

        // (C) Refractory reset on strong local injection (spike detection)
        //     If injection exceeds threshold, enter refractory period
        if u >= params.spike_thresh {
            node.r = params.tau_ref; // Set refractory time to full duration
        }

        // (D) Decay / relaxation (exponential decay)
        // Phase 2: use local tau if available, otherwise global params
        // Compute local decay time constant (tau_decay)
        let tau_decay_local = if let Some(local) = local_coeffs {
            // Check if explicit tau_decay map is provided
            if let Some(ref tau_map) = local.tau_decay_map {
                tau_map[i].max(1e-6) // Use map value, ensure positive
            } else if let Some(ref astro) = local.astro {
                // Compute from astrocyte: tau_local = base * (1 + k1*astro)
                // Astrocytes increase decay time (slower decay when active)
                params.tau_decay * (1.0 + local.k_decay * astro[i])
            } else {
                params.tau_decay // Fall back to global parameter
            }
        } else {
            params.tau_decay // No local coefficients, use global
        };
        // Compute local saturation relaxation time constant (tau_sat)
        let tau_sat_local = if let Some(local) = local_coeffs {
            // Check if explicit tau_sat map is provided
            if let Some(ref tau_map) = local.tau_sat_map {
                tau_map[i].max(1e-6) // Use map value, ensure positive
            } else if let Some(ref astro) = local.astro {
                // Compute from astrocyte: tau_sat_local = base * (1 + k1*astro)
                params.tau_sat * (1.0 + local.k_decay * astro[i])
            } else {
                params.tau_sat // Fall back to global parameter
            }
        } else {
            params.tau_sat // No local coefficients, use global
        };
        // Apply exponential decay: a_new = a_old * exp(-dt / tau)
        // Longer tau = slower decay
        node.a *= (-dt / tau_decay_local.max(1e-6)).exp();
        // Apply exponential relaxation to saturation
        node.s *= (-dt / tau_sat_local.max(1e-6)).exp();
    }

    // Pass 2: diffusion on amplitude using 6-neighbor stencil
    // Create temporary buffer for new amplitude values (avoids read-write conflicts)
    let mut next_a = vec![0.0f32; n];
    // Phase 2: compute per-voxel diffusion coefficient if local_coeffs is active
    // For now, we use a single alpha for the whole field (computed from base params),
    // but the structure is ready for per-voxel d_map in the future
    let d_base = params.d; // Base diffusion coefficient
    // Compute diffusion coefficient: alpha = d * dt / spacing^2
    // This converts diffusion coefficient to a per-timestep update factor
    let alpha_base = d_base * dt / (field.spacing * field.spacing).max(1e-6);

    // Iterate over all voxels in 3D grid (z, y, x nested loops)
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                // Calculate linear index from 3D coordinates (x-fastest ordering)
                let idx = x + nx * (y + ny * z);
                // Get current amplitude at this voxel
                let c = field.nodes[idx].a;

                // Reflecting boundaries: if at edge, use same voxel (no flux boundary)
                // X-direction neighbors
                let xm = if x == 0 { x } else { x - 1 }; // X minus (left)
                let xp = if x + 1 == nx { x } else { x + 1 }; // X plus (right)
                // Y-direction neighbors
                let ym = if y == 0 { y } else { y - 1 }; // Y minus (down)
                let yp = if y + 1 == ny { y } else { y + 1 }; // Y plus (up)
                // Z-direction neighbors
                let zm = if z == 0 { z } else { z - 1 }; // Z minus (back)
                let zp = if z + 1 == nz { z } else { z + 1 }; // Z plus (front)

                // Read neighbor amplitudes (6-neighbor stencil)
                let n_xm = field.nodes[xm + nx * (y + ny * z)].a; // Left neighbor
                let n_xp = field.nodes[xp + nx * (y + ny * z)].a; // Right neighbor
                let n_ym = field.nodes[x + nx * (ym + ny * z)].a; // Down neighbor
                let n_yp = field.nodes[x + nx * (yp + ny * z)].a; // Up neighbor
                let n_zm = field.nodes[x + nx * (y + ny * zm)].a; // Back neighbor
                let n_zp = field.nodes[x + nx * (y + ny * zp)].a; // Front neighbor

                // Compute Laplacian: sum of neighbors minus 6 * center
                // This approximates the spatial second derivative (diffusion operator)
                let lap = (n_xm + n_xp + n_ym + n_yp + n_zm + n_zp) - 6.0 * c;
                // Phase 2: use local diffusion coefficient if available
                let alpha = if let Some(local) = local_coeffs {
                    // Check if explicit diffusion map is provided
                    if let Some(ref d_map) = local.d_map {
                        // Use per-voxel diffusion coefficient from map
                        d_map[idx] * dt / (field.spacing * field.spacing).max(1e-6)
                    } else if let Some(ref astro) = local.astro {
                        // Compute from astrocyte: d_local = base * (1 - k2*astro)
                        // Astrocytes reduce diffusion (clamp astro to [0, 1])
                        let d_local = d_base * (1.0 - local.k_diff * astro[idx].min(1.0).max(0.0));
                        d_local * dt / (field.spacing * field.spacing).max(1e-6)
                    } else {
                        alpha_base // Fall back to base diffusion coefficient
                    }
                } else {
                    alpha_base // No local coefficients, use base
                };
                // Update amplitude: a_new = a_old + alpha * laplacian
                // Clamp to [0, a_max] to prevent negative or excessive values
                let a = (c + alpha * lap).max(0.0).min(params.a_max);
                // Store new amplitude in temporary buffer
                next_a[idx] = a;
            }
        }
    }

    // Copy new amplitude values back to field (complete diffusion update)
    for i in 0..n {
        field.nodes[i].a = next_a[i];
    }

    // Update simulation metadata
    field.step += 1; // Increment step counter
    field.t_sec += dt; // Advance simulation time
    Ok(()) // Return success
}

/// Convert linear index to 3D coordinates (x, y, z).
///
/// Assumes x-fastest ordering: idx = x + nx*(y + ny*z)
///
/// # Arguments
/// * `idx` - Linear index in flattened array
/// * `dims` - Grid dimensions [nx, ny, nz]
///
/// # Returns
/// * `[u32; 3]` - 3D coordinates [x, y, z]
pub fn xyz_from_idx(idx: usize, dims: [u32; 3]) -> [u32; 3] {
    let [nx, ny, _nz] = dims; // Extract dimensions (ignore nz for now)
    let nx = nx as usize; // Convert to usize for modulo/division
    let ny = ny as usize; // Convert to usize for modulo/division
    // Extract x coordinate: remainder when dividing by nx
    let x = (idx % nx) as u32;
    // Extract y coordinate: divide by nx, then take remainder with ny
    let y = ((idx / nx) % ny) as u32;
    // Extract z coordinate: divide by (nx * ny)
    let z = (idx / (nx * ny)) as u32;
    [x, y, z] // Return 3D coordinates
}

/// Convert linear index to 3D spatial position (Vec3).
///
/// Converts grid coordinates to physical coordinates by multiplying
/// by spacing. Useful for computing distances, centroids, etc.
///
/// # Arguments
/// * `idx` - Linear index in flattened array
/// * `dims` - Grid dimensions [nx, ny, nz]
/// * `spacing` - Spatial spacing between grid points
///
/// # Returns
/// * `Vec3` - 3D spatial position
pub fn pos_from_idx(idx: usize, dims: [u32; 3], spacing: f32) -> Vec3 {
    // First convert index to grid coordinates
    let [x, y, z] = xyz_from_idx(idx, dims);
    // Convert grid coordinates to physical coordinates
    Vec3 {
        x: x as f32 * spacing, // X position = x_coord * spacing
        y: y as f32 * spacing, // Y position = y_coord * spacing
        z: z as f32 * spacing, // Z position = z_coord * spacing
    }
}

// Re-export tensor_arena module and its public types
pub mod tensor_arena;
pub use tensor_arena::{TensorAddr, TensorArena, TensorSliceMeta};

// Re-export modality module and its public types
pub mod modality;
pub use modality::{
    BaselineNoiseInjector, CompositeInjector, EyeInjector, ModalityInjector, NoseInjector,
};

// Re-export sensory_tensor module and its public types
pub mod sensory_tensor;
pub use sensory_tensor::{SensoryTensorMessage, SensoryTensorMeta};

