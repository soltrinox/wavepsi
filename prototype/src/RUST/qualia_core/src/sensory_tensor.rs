//! Sensory Tensor Message
//!
//! This module defines the message format for external sensory tensor injection
//! into the qualia field. Sensory tensors are published by synthetic or real
//! sensory sources and consumed by the sensory cortex to drive field evolution.

use serde::{Deserialize, Serialize};

/// Message containing a sensory injection tensor for field evolution.
///
/// Published by sensory sources (synthetic or real) on ZMQ topic "sensory"
/// and consumed by sensory_cortex to step the field forward.
///
/// The injection tensor `inj` is applied additively to the field during
/// the reaction-diffusion step, allowing external control of field dynamics.
///
/// Optional tensor fields (amplitude, saturation, qualia, astrocyte, refractory)
/// allow the generator to provide a fully compliant tensor object specification.
/// When provided, these values can initialize or override field state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensoryTensorMessage {
    /// Grid dimensions [nx, ny, nz] (must match field dims).
    /// Used to validate compatibility with the receiving field.
    pub dims: [u32; 3],
    /// Spatial spacing between grid points (arbitrary units).
    /// Should match field spacing for consistency, but not strictly required.
    pub spacing: f32,
    /// Producer's notion of simulation time in seconds.
    /// Useful for deterministic replay and temporal alignment.
    pub t_sec: f32,
    /// Intended simulation timestep for this tensor (seconds).
    /// Allows Markov-driven temporal delays to be honored by the consumer.
    pub dt_sec: f32,
    /// Injection values per voxel (flattened 3D array, x-fastest order).
    /// Length must equal `dims[0] * dims[1] * dims[2]`.
    /// These values are added to the field during the reaction-diffusion step.
    pub inj: Vec<f32>,
    /// Optional amplitude values per voxel (flattened 3D array, x-fastest order).
    /// When provided, can initialize or set node.a values.
    /// Length must equal `dims[0] * dims[1] * dims[2]` if provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amplitude: Option<Vec<f32>>,
    /// Optional saturation values per voxel (flattened 3D array, x-fastest order).
    /// When provided, can initialize or set node.s values.
    /// Length must equal `dims[0] * dims[1] * dims[2]` if provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saturation: Option<Vec<f32>>,
    /// Optional qualia channel assignments per voxel (flattened 3D array, x-fastest order).
    /// When provided, can initialize or set node.q values (0-7).
    /// Length must equal `dims[0] * dims[1] * dims[2]` if provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualia: Option<Vec<u8>>,
    /// Optional astrocyte state values per voxel (flattened 3D array, x-fastest order).
    /// When provided, can initialize or set astrocyte field values (0-1 range).
    /// Length must equal `dims[0] * dims[1] * dims[2]` if provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub astrocyte: Option<Vec<f32>>,
    /// Optional refractory times per voxel (flattened 3D array, x-fastest order).
    /// When provided, can initialize or set node.r values (seconds).
    /// Length must equal `dims[0] * dims[1] * dims[2]` if provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refractory: Option<Vec<f32>>,
    /// Optional metadata for debugging/monitoring.
    /// May include state index, frequency used, or other diagnostic info.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<SensoryTensorMeta>,
}

/// Optional metadata attached to sensory tensor messages.
///
/// Provides diagnostic information about the generation process,
/// useful for debugging and understanding the synthetic data stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensoryTensorMeta {
    /// Current Markov state index (if using Markov model).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_idx: Option<usize>,
    /// Modulation frequency in Hz (if using sinusoidal modulation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_freq_hz: Option<f32>,
    /// Current amplitude multiplier (if using amplitude modulation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amplitude: Option<f32>,
}
