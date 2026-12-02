// Visualization/streaming module: frame types, log events and synchronized writer.
// This module encapsulates all serialization details for the frontend visualizer.

use anyhow::Result; // Error handling with context
use serde::Serialize; // JSON serialization
use std::fs::File; // File handle
use std::io::{BufWriter, Write}; // Buffered IO
use std::sync::{Arc, Mutex}; // Thread-safe access to writer

use crate::Modality; // Reuse modality enum defined at crate root

/**
 * Output structure for individual cluster data in each simulation frame.
 * 
 * Contains the visualization-relevant, per-cluster fields rendered in the UI.
 * This structure represents the serialized state of a single cluster for
 * streaming to visualization tools or analysis software.
 */
#[derive(Serialize, Clone)]
pub struct FrameClusterOut {
    pub id: String, // Cluster identifier
    pub label: String, // Human-readable cluster name
    pub modality: Modality, // Sensory modality type
    pub x: f32, // X coordinate for visualization
    pub y: f32, // Y coordinate for visualization
    pub gate: f32, // Current gating value (0-1)
    pub match_score: f32, // Pattern matching score against wave query
    pub amplification: f32, // Current amplification factor
    pub response: f32, // Current instantaneous response
    pub accumulated: f32, // Total accumulated response over time
    pub flagged: bool, // Whether cluster is currently active
    pub radius: f32, // Visual radius based on response strength
}

/**
 * Structured log event emitted alongside frames for UI log rendering.
 * 
 * The frontend displays these in a color-coded, iconized table.
 * Events track important simulation milestones like cluster activations,
 * wave terminations, and evidence accumulation.
 */
#[derive(Serialize)]
pub struct LogEvent {
    pub t: f32, // Simulation time for the event
    pub wave_id: String, // Which wave emitted this event
    pub event: String, // Kind: "flagged", "ttl_extend", "valuation", "merge", "collapse"
    pub value: f32, // Numeric value (e.g., count, delta_t, dE/dt, qualia_amp)
    pub info: Option<String>, // Optional human-readable info (e.g., winner id)
}

/**
 * Overwatch aggregation payload for merge/collective events across waves.
 * 
 * Included in frames whose scenario is "overwatch" or when merges are detected.
 * Represents the aggregated state when multiple waves terminate simultaneously,
 * indicating potential collective consciousness emergence.
 */
#[derive(Serialize)]
pub struct OverwatchOut {
    pub merged: bool,
    pub merged_wave_ids: Vec<String>,
    pub collective_value: f32,
}

/**
 * Complete simulation frame output structure for streaming.
 * 
 * Includes standard state, optional qualia, optional per-frame log events,
 * and optional overwatch aggregation when multiple waves synchronize/merge.
 * This structure represents the complete state of the consciousness simulation
 * at a single time point for streaming to visualization tools.
 */
#[derive(Serialize)]
pub struct FrameOut {
    pub frame: u64, // Sequential frame number
    pub t: f32, // Current simulation time in seconds
    pub scenario: String, // Name of the current scenario being simulated
    pub stage: String, // Current simulation stage ("running" or "terminated")
    pub evidence: f32, // Total accumulated evidence for consciousness emergence
    pub d_e_dt: f32, // Rate of change of evidence (evidence derivative)
    pub ttl: f32, // Current time-to-live for the wave
    pub winner_id: Option<String>, // ID of most active cluster (on termination)
    pub qualia_amplitude: Option<f32>, // Overall qualia strength (on termination)
    pub qualia_vector: Option<Vec<f32>>, // Qualia feature vector (on termination)
    pub clusters: Vec<FrameClusterOut>, // State of all clusters in this frame
    pub wave_id: Option<String>, // Unique identifier for the running wave (thread)
    pub events: Option<Vec<LogEvent>>, // Per-frame log events
    pub overwatch: Option<OverwatchOut>, // Optional overwatch aggregation
}

/**
 * Thread-safe JSONL writer used by all simulation and overwatch threads.
 * 
 * Ensures writes are serialized across threads and flushed for live streaming.
 * This function provides synchronized access to the output stream, preventing
 * interleaved writes from multiple threads.
 * 
 * @param writer Shared buffered writer wrapped in Arc<Mutex<>>
 * @param frame Frame data to serialize and write
 * @return Result indicating success or failure
 */
pub fn write_frame_sync(writer: &Arc<Mutex<BufWriter<File>>>, frame: &FrameOut) -> Result<()> {
    let line = serde_json::to_string(frame)?; // Serialize frame to JSON string
    let mut guard = writer.lock().expect("writer mutex poisoned"); // Acquire writer lock
    guard.write_all(line.as_bytes())?; // Write JSON line
    guard.write_all(b"\n")?; // Write newline separator
    guard.flush()?; // Ensure stream visibility for real-time monitoring
    Ok(()) // Return success
}


