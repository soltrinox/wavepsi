// Simulation module: wave dynamics, activation, and frame emission.
// Encapsulates the core simulate_scenario loop and helper types.

use anyhow::Result; // Error handling with context
use std::collections::HashMap; // Priors map
use std::fs::File; // File for writer
use std::io::BufWriter; // Buffered writer
use std::sync::{mpsc::{Sender, self}, Arc, Mutex}; // Channel + synchronized writer
use std::sync::atomic::{AtomicBool, Ordering}; // Run loop control flag

use crate::{
    base_query_drive, normalize, reach_time, squared_projection_match, sigmoid, // math helpers
    modality_to_str, // modality encoding
    Network, ScenarioDef, DIM, DEFAULT_DAMPING_RATE_PER_S, DEFAULT_QUERY_SPEED_M_PER_S, // core types
};
use crate::viz::{FrameClusterOut, FrameOut, LogEvent, write_frame_sync}; // stream types
use crate::overwatch::OverwatchMsg; // termination message for overwatch
use crate::Modality; // modality enum

/**
 * Builds a query vector for a specific scenario by combining dominant cluster features.
 * 
 * Creates a normalized query vector by summing the first basis vector from each
 * dominant cluster specified in the scenario. This query vector represents the
 * pattern that waves will propagate through the network to activate relevant clusters.
 * 
 * @param net The software network containing all clusters
 * @param scen Scenario definition specifying dominant clusters
 * @return Normalized query vector for wave propagation
 */
pub fn build_query_for_scenario(net: &Network, scen: &ScenarioDef) -> Vec<f32> {
    let mut id_to_idx: HashMap<String, usize> = HashMap::new(); // Create ID-to-index mapping
    for (i, c) in net.clusters.iter().enumerate() { id_to_idx.insert(c.id.clone(), i); } // Build lookup table
    let mut q = vec![0.0; DIM]; // Initialize query vector with zeros
    for label in &scen.dominant_clusters { // For each dominant cluster
        if let Some(&idx) = id_to_idx.get(label) { // Find cluster index
            let v = &net.clusters[idx].prototype_basis[0]; // Get first basis vector
            for d in 0..DIM { q[d] += v[d]; } // Add to query vector element-wise
        }
    }
    normalize(q) // Return normalized query vector
}

/**
 * Simulates a single query-response scenario with finite-reach drive and cluster activation.
 * 
 * Runs the core simulation loop for a specific scenario, propagating waves through
 * the software network and computing cluster responses. Handles query-drive propagation,
 * pattern matching, saturation dynamics, and termination conditions.
 * 
 * @param net Mutable reference to the software network
 * @param scen Scenario definition containing dominant clusters and parameters
 * @param priors Prior bias weights for clusters (from previous scenarios)
 * @param dt Time step size for numerical integration
 * @param ttl_ms Base time-to-live for wave propagation in milliseconds
 * @param base_seed Random seed for reproducible simulation
 * @param writer Buffered writer for streaming frame output
 * @param start_frame_idx Starting frame index for this scenario
 * @param wave_id Unique identifier for this wave instance
 * @param term_tx Optional channel sender for overwatch termination notifications
 * @return Tuple of (final_frame_index, updated_priors_for_next_scenario)
 */
pub fn simulate_scenario(
    net: &mut Network,
    scen: &ScenarioDef,
    priors: &HashMap<String, f32>,
    dt: f32,
    ttl_ms: f32,
    _base_seed: u64,
    writer: &Arc<Mutex<BufWriter<File>>>,
    start_frame_idx: u64,
    wave_id: &str,
    term_tx: Option<&Sender<OverwatchMsg>>,
) -> Result<(u64, HashMap<String, f32>)> {
    // Parameters controlling wave/gate dynamics and TTL rules
    let psi0 = 1.0f32; // Base wave amplitude multiplier
    let zeta_focus = 0.6f32; // Focus injection strength from flagged clusters
    let alpha_sat = 0.9f32; // Saturation uptake rate (how fast clusters saturate)
    let beta_clear = 0.6f32; // Saturation decay rate (how fast saturation clears)
    let kappa_gate = 1.2f32; // Gate suppression factor by saturation
    let beta_recur = 0.03f32; // Recurrent amplification scale from neighbors
    let ecrit = 5.0f32; // Early termination evidence threshold
    let gamma_min = 0.001f32; // Low-yield cutoff threshold
    let gamma_ext = 0.25f32; // TTL extension threshold
    let delta_t_ext = 0.3f32; // TTL extension (seconds)
    let t_min = 0.25f32; // Minimum seconds before low-yield cutoff

    // Wave state for this scenario
    let mut wave = crate::Wave {
        query: build_query_for_scenario(net, scen), // Build query from dominant clusters
        origin3: scen.origin3, // Wave origin coordinates
        velocity_m_per_s: DEFAULT_QUERY_SPEED_M_PER_S, // Illustrative query-drive speed, not a fitted biological parameter
        damping_rate_per_s: DEFAULT_DAMPING_RATE_PER_S, // Monotone decay rate, not a frequency
        t: 0.0, // Current simulation time
        t_max: ttl_ms / 1000.0, // Maximum lifetime in seconds
        t_eff: None, // Effective termination time (set when wave ends)
        evidence: 0.0, // Accumulated software-response evidence
        prev_evidence: 0.0, // Previous evidence value for computing derivatives
        flagged: vec![], // Indices of clusters activated by this wave
    };

    // Apply prior carry-over to gently bias accumulated responses
    if !priors.is_empty() {
        for c in &mut net.clusters { // For each cluster
            if let Some(v) = priors.get(&c.id) { c.accumulated_response += *v * 0.3; } // Add prior bias
        }
    }

    let mut frame_idx = start_frame_idx; // Sequential frame counter
    // Main wave propagation loop
    loop {
        // Track per-iteration events
        let prev_flagged_len = wave.flagged.len(); // Count flagged clusters before this iteration
        let mut ttl_extended = false; // Flag for TTL extension events

        // Focus injection from previously flagged clusters
        let mut focus_injection: Vec<f32> = vec![0.0; net.clusters.len()]; // Initialize injection vector
        for &fj in &wave.flagged { // For each flagged cluster
            let rj = net.clusters[fj].current_response; // Get current response
            for (w_idx, &nb) in net.clusters[fj].neighbor_indices.iter().enumerate() { // For each neighbor
                focus_injection[nb] += zeta_focus * net.clusters[fj].neighbor_weights[w_idx] * rj; // Inject focus
            }
        }

        // Snapshot accumulated responses for stable recurrent readback
        let acc_prev: Vec<f32> = net.clusters.iter().map(|c| c.accumulated_response).collect(); // Capture current state

        // Compute cluster responses at this time step
        let mut d_evidence_dt = 0.0f32; // Initialize evidence derivative
        let mut frame_clusters: Vec<FrameClusterOut> = Vec::with_capacity(net.clusters.len()); // Pre-allocate output
        for (idx, c) in net.clusters.iter_mut().enumerate() { // For each cluster
            // Time for wave to reach this cluster
            let t_reach = reach_time(wave.origin3, c.loc3, wave.velocity_m_per_s); // Compute reach time
            // Piecewise base drive is zero before arrival and for non-finite reach.
            let mut local_amp = base_query_drive(
                wave.t,
                t_reach,
                psi0,
                wave.damping_rate_per_s,
            );
            local_amp += focus_injection[idx]; // Add focus injection from neighbors

            // Optional stepped stimulus schedule
            if !scen.stim_schedule.is_empty() { // If stimulus schedule exists
                let mut inj = 0.0f32; // Initialize injection
                let mod_key = modality_to_str(c.modality); // Get modality string
                for step in &scen.stim_schedule { // For each stimulus step
                    if wave.t >= step.t { // If stimulus time has arrived
                        if let Some(v) = step.clusters.get(&c.id) { inj += *v; } // Add cluster-specific stimulus
                        if let Some(v) = step.modalities.get(mod_key) { inj += *v; } // Add modality-specific stimulus
                    }
                }
                local_amp += inj; // Add stimulus injection
            }

            // Saturation dynamics and gate computation
            let dS_dt = alpha_sat * local_amp.abs() - beta_clear * c.saturation; // Saturation derivative
            c.saturation = (c.saturation + dt * dS_dt).max(0.0); // Update saturation (clamped to 0)
            let gate_input = 1.1 * local_amp.abs() - kappa_gate * c.saturation; // Gate input signal
            c.gate = sigmoid(gate_input); // Apply sigmoid to get gate value

            // Matching and recurrent amplification
            let match_score = squared_projection_match(&wave.query, &c.prototype_basis); // Compute pattern match
            let mut recur_sum = 0.0f32; // Initialize recurrent sum
            for (k, &nb) in c.neighbor_indices.iter().enumerate() { // For each neighbor
                recur_sum += c.neighbor_weights[k] * acc_prev[nb]; // Add weighted neighbor response
            }
            c.amplification = c.amplification_base * (1.0 + beta_recur * recur_sum); // Update amplification

            // Final response and accumulation
            c.current_response = c.gate * match_score * c.amplification; // Compute current response
            c.accumulated_response += c.current_response * dt; // Accumulate response over time
            d_evidence_dt += c.current_response * dt; // Add to evidence derivative

            // Flag newly active clusters
            if !c.flagged && c.current_response > c.threshold { // If cluster becomes active
                c.flagged = true; // Mark as flagged
                wave.flagged.push(idx); // Add to flagged list
            }

            // Visualization radius and cluster output
            let radius = 5.0 + 22.0 * (c.current_response / (1.0 + c.current_response)); // Compute visual radius
            frame_clusters.push(FrameClusterOut { // Create cluster output
                id: c.id.clone(), // Cluster identifier
                label: c.label.clone(), // Human-readable label
                modality: c.modality, // Sensory modality
                x: c.x, // X coordinate
                y: c.y, // Y coordinate
                gate: c.gate, // Current gate value
                match_score, // Pattern matching score
                amplification: c.amplification, // Current amplification
                response: c.current_response, // Current response
                accumulated: c.accumulated_response, // Accumulated response
                flagged: c.flagged, // Active flag
                radius, // Visual radius
            });
        }

        // Evidence update and derivative
        wave.evidence += d_evidence_dt; // Update total evidence
        let dE_dt = if wave.t > 0.0 { (wave.evidence - wave.prev_evidence) / dt } else { 0.0 }; // Compute derivative
        wave.prev_evidence = wave.evidence; // Store for next iteration

        // TTL rules (log ttl_extend in same frame)
        let mut should_terminate = false; // Initialize termination flag
        if !scen.force_full_ttl { // If not forcing full TTL duration
            if wave.evidence > ecrit { should_terminate = true; } // Early termination if evidence threshold exceeded
            if dE_dt < gamma_min && wave.t > t_min { should_terminate = true; } // Low-yield cutoff after minimum time
        }
        if dE_dt > gamma_ext { wave.t_max += delta_t_ext; ttl_extended = true; } // Extend TTL if evidence derivative is high

        // Build per-frame log events
        let mut events: Vec<LogEvent> = Vec::new(); // Initialize events vector
        let new_flags = wave.flagged.len().saturating_sub(prev_flagged_len); // Count newly flagged clusters
        if new_flags > 0 { // If new clusters were flagged
            events.push(LogEvent { t: wave.t, wave_id: wave_id.to_string(), event: "flagged".to_string(), value: new_flags as f32, info: Some(format!("new_flags={}", new_flags)) }); // Add flagged event
        }
        events.push(LogEvent { t: wave.t, wave_id: wave_id.to_string(), event: "valuation".to_string(), value: dE_dt, info: None }); // Always add valuation event
        if ttl_extended { // If TTL was extended
            events.push(LogEvent { t: wave.t, wave_id: wave_id.to_string(), event: "ttl_extend".to_string(), value: delta_t_ext, info: Some("TTL extended".to_string()) }); // Add TTL extension event
        }
        
        // Add activation threshold events for newly activated clusters
        for &cluster_idx in &wave.flagged { // For each flagged cluster
            if cluster_idx >= prev_flagged_len { // If this cluster was newly flagged
                let cluster = &net.clusters[cluster_idx]; // Get cluster reference
                events.push(LogEvent { // Create activation event
                    t: wave.t, // Current time
                    wave_id: wave_id.to_string(), // Wave identifier
                    event: "activation".to_string(), // Event type
                    value: cluster.current_response, // Response value
                    info: Some(format!("cluster={}", cluster.id)) // Cluster identifier
                });
            }
        }

        // Emit running frame
        let frame = FrameOut { // Create frame output
            frame: frame_idx, // Frame number
            t: wave.t, // Current time
            scenario: scen.name.to_string(), // Scenario name
            stage: "running".to_string(), // Current stage
            evidence: wave.evidence, // Total evidence
            d_e_dt: dE_dt, // Evidence derivative
            ttl: wave.t_max, // Time-to-live
            winner_id: None, // No winner yet
            readout_amplitude: None, // No terminal model readout yet
            readout_vector: None, // No terminal model readout vector yet
            legacy_qualia_amplitude: None, // Backward-compatible wire alias
            legacy_qualia_vector: None, // Backward-compatible wire alias
            clusters: frame_clusters, // Cluster states
            wave_id: Some(wave_id.to_string()), // Wave identifier
            events: if events.is_empty() { None } else { Some(events) }, // Optional events
            overwatch: None, // No overwatch data
        };
        write_frame_sync(writer, &frame)?; // Write frame to stream
        frame_idx += 1; // Increment frame counter

        // TTL expiration
        if wave.t >= wave.t_max { should_terminate = true; } // Check if wave has exceeded maximum lifetime
        if should_terminate { wave.t_eff = Some(wave.t); break; } // Set effective termination time and exit loop

        // Advance time
        wave.t += dt; // Increment simulation time by time step
    }

    // Termination readout: winner detection and normalized feature vector
    let mut winner_idx: usize = 0; // Initialize winner index
    let mut max_resp = -f32::INFINITY; // Initialize maximum response
    let mut second_max = -f32::INFINITY; // Initialize second maximum response
    for (i, c) in net.clusters.iter().enumerate() { // For each cluster
        let r = c.accumulated_response; // Get accumulated response
        if r > max_resp { second_max = max_resp; max_resp = r; winner_idx = i; } // Update maximum and winner
        else if r > second_max { second_max = r; } // Update second maximum
    }
    let readout_amplitude: f32 = net.clusters.iter().filter(|c| c.flagged).map(|c| c.accumulated_response).sum(); // Sum responses from flagged clusters
    let mut readout_vector = vec![0.0f32; DIM]; // Initialize model readout vector
    let denom = if readout_amplitude > 1e-6 { readout_amplitude } else { 1.0 }; // Avoid division by zero
    for c in net.clusters.iter().filter(|c| c.flagged) { // For each flagged cluster
        let w = c.accumulated_response / denom; // Compute weight
        for d in 0..DIM { readout_vector[d] += w * c.prototype_basis[0][d]; } // Add weighted basis vector to readout
    }

    // Emit termination frame with collapse event
    let collapse_event = LogEvent { t: wave.t_eff.unwrap_or(wave.t), wave_id: wave_id.to_string(), event: "collapse".to_string(), value: readout_amplitude, info: Some(format!("winner={}", net.clusters[winner_idx].id)) }; // Historical event name; value is a software readout
    let clusters_out: Vec<FrameClusterOut> = net.clusters.iter().map(|c| FrameClusterOut { // Map clusters to output format
        id: c.id.clone(), // Cluster ID
        label: c.label.clone(), // Cluster label
        modality: c.modality, // Modality type
        x: c.x, // X coordinate
        y: c.y, // Y coordinate
        gate: c.gate, // Gate value
        match_score: squared_projection_match(&wave.query, &c.prototype_basis), // Pattern match score
        amplification: c.amplification, // Amplification factor
        response: c.current_response, // Current response
        accumulated: c.accumulated_response, // Accumulated response
        flagged: c.flagged, // Active flag
        radius: 5.0 + 22.0 * (c.current_response / (1.0 + c.current_response)), // Visual radius
    }).collect(); // Collect into vector
    let collapse_frame = FrameOut { // Create collapse frame
        frame: frame_idx, // Frame number
        t: wave.t_eff.unwrap_or(wave.t), // Termination time
        scenario: scen.name.to_string(), // Scenario name
        stage: "terminated".to_string(), // Terminated stage
        evidence: wave.evidence, // Total evidence
        d_e_dt: 0.0, // No evidence derivative at termination
        ttl: wave.t_max, // Time-to-live
        winner_id: Some(net.clusters[winner_idx].id.clone()), // Winner cluster ID
        readout_amplitude: Some(readout_amplitude), // Aggregate software readout
        readout_vector: Some(readout_vector.clone()), // Normalized software readout vector
        legacy_qualia_amplitude: Some(readout_amplitude), // Backward-compatible wire alias
        legacy_qualia_vector: Some(readout_vector), // Backward-compatible wire alias
        clusters: clusters_out, // Cluster states
        wave_id: Some(wave_id.to_string()), // Wave identifier
        events: Some(vec![collapse_event]), // Collapse event
        overwatch: None, // No overwatch data
    };
    write_frame_sync(writer, &collapse_frame)?; // Write collapse frame to stream
    frame_idx += 1; // Increment frame counter

    // Notify overwatch listener
    if let Some(tx) = term_tx { // If overwatch channel exists
        let _ = tx.send(OverwatchMsg::Terminated { wave_id: wave_id.to_string(), t_eff: collapse_frame.t, readout_amplitude }); // Send termination message
    }

    // Carry-forward priors from flagged clusters, lightly decayed
    let mut next_priors: HashMap<String, f32> = HashMap::new(); // Initialize priors map
    for c in &net.clusters { if c.flagged { next_priors.insert(c.id.clone(), c.accumulated_response * 0.5); } } // Add decayed responses as priors
    // Decay/reset network state for future runs
    for c in &mut net.clusters { c.saturation *= 0.6; c.accumulated_response *= 0.4; c.flagged = false; } // Decay state and reset flags

    Ok((frame_idx, next_priors))
}

/**
 * Output payload from a modality worker for a single orchestrator tick.
 * 
 * Contains the aggregated results from a single modality worker thread
 * after processing clusters for one orchestrator time step.
 */
struct WorkerOut {
    modality: Modality,
    clusters_out: Vec<FrameClusterOut>,
    d_evidence_dt: f32,
    new_flagged: u32,
}

/**
 * Per-modality worker thread for parallel cluster processing.
 * 
 * Simulates only clusters belonging to a specific modality with its own
 * internal time step dt_mod, until the running flag becomes false. At the end
 * of each orchestrator tick duration (tick_sec), it sends a WorkerOut snapshot
 * containing the aggregated results for that modality.
 * 
 * @param modality The sensory modality this worker processes
 * @param local_net Local copy of the software network for this worker
 * @param query Query vector for pattern matching
 * @param origin3 3D origin coordinates for wave propagation
 * @param dt_mod Time step size for this modality's simulation
 * @param tick_sec Duration between orchestrator sampling ticks
 * @param running Atomic flag controlling worker thread lifecycle
 * @param tx Channel sender for sending WorkerOut results
 * @param seed Random seed for reproducible variance simulation
 */
fn modality_worker(
    modality: Modality,
    mut local_net: Network,
    query: Vec<f32>,
    origin3: [f32; 3],
    dt_mod: f32,
    tick_sec: f32,
    running: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerOut>,
    _seed: u64,
) {
    // Simulation parameters (same as main simulation)
    let psi0 = 1.0f32; // Base wave amplitude
    let zeta_focus = 0.6f32; // Focus injection strength
    let alpha_sat = 0.9f32; // Saturation uptake rate
    let beta_clear = 0.6f32; // Saturation decay rate
    let kappa_gate = 1.2f32; // Gate suppression factor
    let beta_recur = 0.03f32; // Recurrent amplification scale
    let damping_rate_per_s = DEFAULT_DAMPING_RATE_PER_S; // Monotone query-drive decay rate
    let velocity_m_per_s = DEFAULT_QUERY_SPEED_M_PER_S; // Coordinates are converted from cm

    let mut t: f32 = 0.0; // Current simulation time
    let mut t_next: f32 = tick_sec; // Next orchestrator tick time
    // Keep simple last-seen response per cluster to enforce visible deltas
    let mut last_resp: Vec<f32> = vec![0.0; local_net.clusters.len()]; // Track previous responses for variance
    while running.load(Ordering::Relaxed) { // Main worker loop
        let mut accum_d_evidence = 0.0f32; // Accumulate evidence derivative
        let start_flagged: usize = local_net.clusters.iter().filter(|c| c.modality == modality && c.flagged).count(); // Count flagged clusters at start
        while t < t_next && running.load(Ordering::Relaxed) { // Inner simulation loop until next tick
            // Snapshot accumulated responses for recurrence
            let acc_prev: Vec<f32> = local_net.clusters.iter().map(|c| c.accumulated_response).collect(); // Capture current accumulated responses
            // Compute focus injection from flagged (within same modality)
            let mut focus_injection: Vec<f32> = vec![0.0; local_net.clusters.len()]; // Initialize focus injection vector
            for (j, fc) in local_net.clusters.iter().enumerate() { // For each cluster
                if fc.flagged && fc.modality == modality { // If flagged and same modality
                    let rj = fc.current_response; // Get current response
                    for (w_idx, &nb) in fc.neighbor_indices.iter().enumerate() { // For each neighbor
                        focus_injection[nb] += zeta_focus * fc.neighbor_weights[w_idx] * rj; // Inject focus to neighbor
                    }
                }
            }

            // Process clusters of this modality only
            for (idx, c) in local_net.clusters.iter_mut().enumerate() { // For each cluster
                if c.modality != modality { continue; } // Skip clusters not of this modality
                let t_reach = crate::reach_time(origin3, c.loc3, velocity_m_per_s); // Compute wave reach time
                let time_since_reach = t - t_reach;
                let base_drive = crate::base_query_drive(
                    t,
                    t_reach,
                    psi0,
                    damping_rate_per_s,
                );
                // Optional software-only envelope; it is evaluated only after a finite arrival.
                let attractor_decay = if base_drive > 0.0 && time_since_reach > 0.5 {
                    let collapse_rate_per_s = 0.8;
                    (-(time_since_reach - 0.5) * collapse_rate_per_s).exp()
                } else {
                    1.0
                };
                let mut local_amp = base_drive * attractor_decay;
                local_amp += focus_injection[idx]; // Add focus injection from neighbors

                // Saturation and gate
                let dS_dt = alpha_sat * local_amp.abs() - beta_clear * c.saturation; // Saturation derivative
                c.saturation = (c.saturation + dt_mod * dS_dt).max(0.0); // Update saturation (clamped to 0)
                let gate_input = 1.1 * local_amp.abs() - kappa_gate * c.saturation; // Gate input signal
                c.gate = crate::sigmoid(gate_input); // Apply sigmoid to get gate value

                // Matching and recurrence (within subset via acc_prev)
                let match_score = crate::squared_projection_match(&query, &c.prototype_basis); // Compute pattern match
                let mut recur_sum = 0.0f32; // Initialize recurrent sum
                for (k, &nb) in c.neighbor_indices.iter().enumerate() { // For each neighbor
                    recur_sum += c.neighbor_weights[k] * acc_prev[nb]; // Add weighted neighbor response
                }
                c.amplification = c.amplification_base * (1.0 + beta_recur * recur_sum); // Update amplification

                c.current_response = c.gate * match_score * c.amplification; // Compute base response
                
                // Smooth response transitions with gradual changes
                let prev = last_resp[idx]; // Get previous response
                let target = c.current_response; // Target response
                let delta = target - prev; // Compute delta from previous
                
                // Apply smooth interpolation instead of random variance
                let smoothing_factor = 0.3; // Controls smoothness (0.1 = very smooth, 0.9 = more responsive)
                let smoothed_response = prev + delta * smoothing_factor;
                
                // Apply gradual decay if response is decreasing
                let final_response = if delta < 0.0 {
                    // Gradual decay for decreasing responses
                    let decay_factor = 0.8; // Gradual decay rate
                    prev * decay_factor + target * (1.0 - decay_factor)
                } else {
                    // Normal smoothing for increasing responses
                    smoothed_response
                };
                
                c.current_response = final_response.clamp(0.0, 1.0); // Clamp to valid range
                last_resp[idx] = c.current_response; // Update previous response
                c.accumulated_response += c.current_response * dt_mod; // Accumulate response
                accum_d_evidence += c.current_response * dt_mod; // Add to evidence derivative

                if !c.flagged && c.current_response > c.threshold { // If cluster becomes active
                    c.flagged = true; // Mark as flagged
                }
            }

            t += dt_mod; // Advance time by modality time step
        }

        // Prepare clusters_out for this modality
        let clusters_out: Vec<FrameClusterOut> = local_net.clusters.iter().filter(|c| c.modality == modality).map(|c| FrameClusterOut { // Filter and map clusters
            id: c.id.clone(), // Cluster ID
            label: c.label.clone(), // Cluster label
            modality: c.modality, // Modality type
            x: c.x, // X coordinate
            y: c.y, // Y coordinate
            gate: c.gate, // Gate value
            match_score: crate::squared_projection_match(&query, &c.prototype_basis), // Pattern match score
            amplification: c.amplification, // Amplification factor
            response: c.current_response, // Current response
            accumulated: c.accumulated_response, // Accumulated response
            flagged: c.flagged, // Active flag
            radius: 5.0 + 22.0 * (c.current_response / (1.0 + c.current_response)), // Visual radius
        }).collect(); // Collect into vector
        let end_flagged: usize = local_net.clusters.iter().filter(|c| c.modality == modality && c.flagged).count(); // Count flagged clusters at end
        let _ = tx.send(WorkerOut { modality, clusters_out, d_evidence_dt: accum_d_evidence, new_flagged: (end_flagged.saturating_sub(start_flagged)) as u32 }); // Send results to orchestrator

        t_next += tick_sec; // Advance to next tick
    }
}

/**
 * Orchestrated multi-threaded simulation with per-modality workers.
 * 
 * Runs a parallel simulation where each sensory modality processes its clusters
 * in its own worker thread with modality-specific time steps. The orchestrator
 * samples results from all workers at regular intervals to emit unified frames.
 * This approach allows for different temporal dynamics per modality while
 * maintaining synchronized output.
 * 
 * @param net Mutable reference to the software network
 * @param scen Scenario definition containing dominant clusters and parameters
 * @param priors Prior bias weights for clusters (from previous scenarios)
 * @param _dt Time step size (unused in orchestrated mode)
 * @param ttl_ms Base time-to-live for wave propagation in milliseconds
 * @param _base_seed Random seed (unused in orchestrated mode)
 * @param writer Buffered writer for streaming frame output
 * @param start_frame_idx Starting frame index for this scenario
 * @param wave_id Unique identifier for this wave instance
 * @param term_tx Optional channel sender for overwatch termination notifications
 * @return Tuple of (final_frame_index, updated_priors_for_next_scenario)
 */
pub fn run_orchestrated_scenario(
    net: &mut Network,
    scen: &ScenarioDef,
    priors: &HashMap<String, f32>,
    _dt: f32,
    ttl_ms: f32,
    _base_seed: u64,
    writer: &Arc<Mutex<BufWriter<File>>>,
    start_frame_idx: u64,
    wave_id: &str,
    term_tx: Option<&Sender<OverwatchMsg>>,
) -> Result<(u64, HashMap<String, f32>)> {
    // Orchestrator parameters
    let tick_sec = 0.5f32; // orchestrator samples every 0.5 seconds to match visualizer
    let mut frame_idx = start_frame_idx; // Frame counter
    let mut evidence: f32 = 0.0; // Total evidence accumulator
    let mut prev_evidence: f32 = 0.0; // Previous evidence for derivative
    let ecrit = 5.0f32; // Early termination evidence threshold
    let gamma_min = 0.001f32; // Low-yield cutoff threshold
    let gamma_ext = 0.25f32; // TTL extension threshold
    let delta_t_ext = 0.3f32; // TTL extension duration
    let mut ttl_sec = ttl_ms / 1000.0; // Convert TTL to seconds
    let mut t: f32 = 0.0; // Current simulation time
    let mut stage_running = true; // Main loop control flag

    // Prepare per-modality nets
    let query = build_query_for_scenario(net, scen); // Build query vector
    let origin3 = scen.origin3; // Wave origin coordinates
    // Clone network per modality for independent updates
    let mut nets_by_mod: Vec<(Modality, Network)> = Vec::new(); // Initialize modality networks
    for m in [Modality::V, Modality::A, Modality::O, Modality::S, Modality::E] { // For each modality
        let mut clone = net.clone(); // Clone the network
        // Zero out states for other modalities to reduce noise
        for c in &mut clone.clusters { if c.modality != m { c.current_response = 0.0; c.accumulated_response = 0.0; c.flagged = false; c.gate = 0.0; } } // Reset non-matching modalities
        nets_by_mod.push((m, clone)); // Add to modality networks
    }
    // Apply priors to all clones
    if !priors.is_empty() { // If priors exist
        for (_, cn) in &mut nets_by_mod { for c in &mut cn.clusters { if let Some(v) = priors.get(&c.id) { c.accumulated_response += *v * 0.3; } } } // Apply prior bias
    }

    // dt per modality - adjusted for smoother signal generation
    let dt_for = |m: Modality| -> f32 {
        match m {
            Modality::V => 0.05,  // Visual: slower updates for smoother signals
            Modality::A => 0.08,  // Auditory: slower updates
            Modality::O => 0.06,  // Olfactory: slower updates
            Modality::S => 0.1,   // Semantic: slower updates
            Modality::E => 0.12,  // Emotional: slowest updates
        }
    };

    // Start workers
    let running = Arc::new(AtomicBool::new(true)); // Shared running flag
    let (tx, rx) = mpsc::channel::<WorkerOut>(); // Create communication channel
    let mut handles = Vec::new(); // Thread handles
    for (i_m, (m, cn)) in nets_by_mod.into_iter().enumerate() { // For each modality network
        let txc = tx.clone(); // Clone channel sender
        let run_flag = running.clone(); // Clone running flag
        let q = query.clone(); // Clone query vector
        let o = origin3; // Copy origin coordinates
        let dtm = dt_for(m); // Get modality-specific time step
        let seed = (0xC0DE_CAFEu64).wrapping_add(i_m as u64 * 1337); // Generate unique seed
        handles.push(std::thread::spawn(move || { // Spawn worker thread
            modality_worker(m, cn, q, o, dtm, tick_sec, run_flag, txc, seed); // Run worker
        }));
    }
    drop(tx); // orchestrator holds rx only

    let mut ttl_extended_this_tick = false; // TTL extension flag for this tick
    while stage_running { // Main orchestrator loop
        // Collect one payload per modality per tick
        let mut outs: Vec<WorkerOut> = Vec::new(); // Initialize output vector
        for _ in 0..5 { // Collect from 5 modalities
            if let Ok(out) = rx.recv() { outs.push(out); } // Receive worker output
        }
        // Merge clusters and evidence
        let mut clusters_map: HashMap<String, FrameClusterOut> = HashMap::new(); // Cluster output map
        let mut new_flags_total: u32 = 0; // Total new flags
        let mut d_evidence_dt_sum: f32 = 0.0; // Total evidence derivative
        for out in outs.into_iter() { // For each worker output
            new_flags_total += out.new_flagged; // Sum new flags
            d_evidence_dt_sum += out.d_evidence_dt; // Sum evidence derivatives
            for c in out.clusters_out.into_iter() { clusters_map.insert(c.id.clone(), c); } // Insert clusters
        }
        evidence += d_evidence_dt_sum; // Update total evidence
        let dE_dt = if t > 0.0 { (evidence - prev_evidence) / tick_sec } else { 0.0 }; // Compute evidence derivative
        prev_evidence = evidence; // Store for next iteration

        // TTL logic
        let mut should_terminate = false; // Initialize termination flag
        if evidence > ecrit { should_terminate = true; } // Early termination if evidence threshold exceeded
        if dE_dt < gamma_min && t > 0.25 { should_terminate = true; } // Low-yield cutoff after minimum time
        if dE_dt > gamma_ext { ttl_sec += delta_t_ext; ttl_extended_this_tick = true; } // Extend TTL if evidence derivative is high
        if t >= ttl_sec { should_terminate = true; } // Check if TTL has expired

        // Events for this frame
        let mut events: Vec<LogEvent> = Vec::new(); // Initialize events vector
        if new_flags_total > 0 { events.push(LogEvent { t, wave_id: wave_id.to_string(), event: "flagged".to_string(), value: new_flags_total as f32, info: Some(format!("new_flags={}", new_flags_total)) }); } // Add flagged event
        events.push(LogEvent { t, wave_id: wave_id.to_string(), event: "valuation".to_string(), value: dE_dt, info: None }); // Always add valuation event
        if ttl_extended_this_tick { events.push(LogEvent { t, wave_id: wave_id.to_string(), event: "ttl_extend".to_string(), value: delta_t_ext, info: Some("TTL extended".to_string()) }); ttl_extended_this_tick = false; } // Add TTL extension event
        
        // Add activation events for clusters that just became active
        for cluster_out in clusters_map.values() { // For each cluster output
            if cluster_out.flagged && cluster_out.response > 0.35 { // threshold check
                events.push(LogEvent { // Create activation event
                    t, // Current time
                    wave_id: wave_id.to_string(), // Wave identifier
                    event: "activation".to_string(), // Event type
                    value: cluster_out.response, // Response value
                    info: Some(format!("cluster={}", cluster_out.id)) // Cluster identifier
                });
            }
        }

        // Emit running frame
        let frame = FrameOut { // Create frame output
            frame: frame_idx, // Frame number
            t, // Current time
            scenario: scen.name.to_string(), // Scenario name
            stage: if should_terminate { "terminated".to_string() } else { "running".to_string() }, // Current stage
            evidence, // Total evidence
            d_e_dt: dE_dt, // Evidence derivative
            ttl: ttl_sec, // Time-to-live
            winner_id: None, // No winner yet
            readout_amplitude: None, // Orchestrated path currently emits no terminal vector
            readout_vector: None, // Orchestrated path currently emits no terminal vector
            legacy_qualia_amplitude: None, // Backward-compatible wire alias
            legacy_qualia_vector: None, // Backward-compatible wire alias
            clusters: clusters_map.into_values().collect(), // Cluster states
            wave_id: Some(wave_id.to_string()), // Wave identifier
            events: if events.is_empty() { None } else { Some(events) }, // Optional events
            overwatch: None, // No overwatch data
        };
        write_frame_sync(writer, &frame)?; // Write frame to stream
        frame_idx += 1; // Increment frame counter

        if should_terminate { stage_running = false; break; } // Exit loop if terminating
        t += tick_sec; // Advance time by tick duration
    }

    // Stop workers
    running.store(false, Ordering::Relaxed); // Signal workers to stop
    for h in handles { let _ = h.join(); } // Wait for all workers to finish

    // Termination: this orchestrated path currently emits no winner/vector readout.
    // For priors, we send back scaled accumulated values for clusters present in the last frame; the caller will have these in the stream already.
    // No extra frame needed; notify overwatch of termination
    if let Some(tx) = term_tx { let _ = tx.send(OverwatchMsg::Terminated { wave_id: wave_id.to_string(), t_eff: t, readout_amplitude: evidence }); } // Send diagnostic aggregate

    // Build priors from latest (cannot access clusters_map here). As a simple proxy, return empty priors; caller resets state anyway when orchestrated.
    let next_priors: HashMap<String, f32> = HashMap::new(); // Return empty priors for orchestrated mode
    Ok((frame_idx, next_priors)) // Return frame index and priors
}
