// Overwatch module: collect and merge independent wave terminations.
// Spawns a listener that aggregates near-simultaneous collapses into a
// single overwatch frame emitted to the shared stream.

use std::fs::File; // File handle type for BufWriter
use std::io::BufWriter; // Buffered writer
use std::sync::{mpsc::Receiver, Arc, Mutex}; // Channel and synchronization

use crate::viz::{write_frame_sync, FrameOut, LogEvent, OverwatchOut}; // Stream types

/**
 * Message sent from simulation threads to the overwatch listener when a wave terminates.
 * 
 * Carries timing and model-readout information to detect near-simultaneous
 * software terminations. The aggregate is a diagnostic, not a consciousness
 * or biological measurement.
 */
pub enum OverwatchMsg {
    Terminated { wave_id: String, t_eff: f32, readout_amplitude: f32 },
}

/**
 * Runs the overwatch aggregation loop for detecting wave merges.
 * 
 * Blocks on the receiver channel; for each termination message, it checks
 * a short time window for other terminations and emits a synthetic
 * "overwatch" frame to the stream when merges occur. This enables
 * inspection of synchronized software terminations without assigning them a
 * phenomenal interpretation.
 * 
 * @param term_rx Receiver channel for termination messages from simulation threads
 * @param writer Shared buffered writer for emitting overwatch frames
 */
pub fn run_overwatch(
    term_rx: Receiver<OverwatchMsg>,
    writer: Arc<Mutex<BufWriter<File>>>,
) {
    // Keep a short buffer of recent terminations (wave_id, t_eff, readout amplitude)
    let mut recent: Vec<(String, f32, f32)> = Vec::new(); // Buffer for recent terminations
    let mut frame_counter: u64 = 0; // Frame counter for overwatch frames
    while let Ok(msg) = term_rx.recv() { // Block on termination messages
        match msg {
            OverwatchMsg::Terminated { wave_id, t_eff, readout_amplitude } => {
                // Window (in seconds) within which two terminations are considered merged
                let window = 0.05f32; // 50ms merge window
                // Accumulate merges with this termination
                let mut merged_ids: Vec<String> = vec![wave_id.clone()]; // Start with current wave
                let mut collective = readout_amplitude; // Start with current readout
                let mut survivors: Vec<(String, f32, f32)> = Vec::new(); // Waves outside window
                for (wid, tt, qa) in recent.drain(..) { // Check all recent terminations
                    if (tt - t_eff).abs() <= window { // If within merge window
                        merged_ids.push(wid); // Add to merged list
                        collective += qa; // Add to collective amplitude
                    } else {
                        survivors.push((wid, tt, qa)); // Keep for future comparisons
                    }
                }
                recent = survivors; // Update recent buffer
                // Record this termination for future comparisons
                recent.push((wave_id.clone(), t_eff, readout_amplitude)); // Add current termination

                if merged_ids.len() > 1 { // If merge detected
                    // Emit a synthetic overwatch frame to the stream
                    let ow = OverwatchOut { merged: true, merged_wave_ids: merged_ids.clone(), collective_value: collective }; // Create overwatch output
                    let events = vec![LogEvent { t: t_eff, wave_id: "overwatch".to_string(), event: "merge".to_string(), value: collective, info: Some(format!("waves={}", merged_ids.join(","))) }]; // Create merge event
                    let frame = FrameOut { // Create overwatch frame
                        frame: frame_counter, // Frame number
                        t: t_eff, // Termination time
                        scenario: "overwatch".to_string(), // Overwatch scenario
                        stage: "terminated".to_string(), // Terminated stage
                        evidence: 0.0, // No evidence for overwatch
                        d_e_dt: 0.0, // No evidence derivative
                        ttl: 0.0, // No TTL for overwatch
                        winner_id: None, // No winner for overwatch
                        readout_amplitude: Some(collective), // Collective model readout
                        readout_vector: None, // No vector for aggregate event
                        legacy_qualia_amplitude: Some(collective), // Backward-compatible wire alias
                        legacy_qualia_vector: None, // Backward-compatible wire alias
                        clusters: vec![], // No clusters for overwatch
                        wave_id: Some("overwatch".to_string()), // Overwatch wave ID
                        events: Some(events), // Merge events
                        overwatch: Some(ow), // Overwatch data
                    };
                    let _ = write_frame_sync(&writer, &frame); // Write frame to stream
                    frame_counter += 1; // Increment frame counter
                }
            }
        }
    }
}

