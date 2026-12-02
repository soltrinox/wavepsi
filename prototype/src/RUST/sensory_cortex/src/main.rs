//! Sensory Cortex - Qualia Field Simulator and Publisher
//!
//! This module implements a real-time qualia field simulator that models neural activity
//! using a reaction-diffusion system with saturation gates and refractory periods.
//! It publishes field state updates via ZeroMQ for consumption by downstream processors.

use anyhow::Context as _; // Error context utilities for better error messages
use clap::Parser; // Command-line argument parsing
use qualia_core::{
    clamp01, step_field, CompositeInjector, DecayParams, FieldState, LocalCoeffs, ModalityInjector,
    NodeState, SensoryTensorMessage, TensorArena,
};
use rand::Rng; // Random number generation for initial qualia channel assignment
use std::time::{Duration, Instant}; // Time utilities for pacing and timing

/// Command-line arguments structure for sensory_cortex application.
///
/// This struct defines all configurable parameters for the qualia field simulation,
/// including grid dimensions, simulation parameters, injector settings, and network configuration.
#[derive(Parser, Debug)]
#[command(name = "sensory_cortex", about = "Qualia Field simulator + publisher")]
struct Args {
    /// ZeroMQ PUB socket address to bind for publishing field state updates.
    /// Format: "tcp://host:port" or "ipc://path"
    #[arg(long, default_value = "tcp://127.0.0.1:5555")]
    pub_addr: String,

    /// Grid size in x dimension (number of voxels along x-axis).
    #[arg(long, default_value_t = 32)]
    nx: u32,
    /// Grid size in y dimension (number of voxels along y-axis).
    #[arg(long, default_value_t = 24)]
    ny: u32,
    /// Grid size in z dimension (number of voxels along z-axis).
    #[arg(long, default_value_t = 16)]
    nz: u32,

    /// Spatial spacing between grid points in arbitrary units.
    /// Used for diffusion coefficient calculations.
    #[arg(long, default_value_t = 0.06)]
    spacing: f32,

    /// Simulation timestep in seconds.
    /// Smaller values provide higher temporal resolution but require more computation.
    #[arg(long, default_value_t = 0.02)]
    dt: f32,

    /// Publishing rate in Hz (updates per second).
    /// Controls how frequently field state is published to subscribers.
    #[arg(long, default_value_t = 30.0)]
    hz: f32,

    /// Expected number of random sensory spikes per simulation tick.
    /// These spikes provide baseline noise/activity in the field.
    #[arg(long, default_value_t = 120)]
    spikes_per_tick: usize,

    /// Maximum injection amplitude per random spike.
    /// Each spike's amplitude is randomly chosen from [0, spike_amp_max).
    #[arg(long, default_value_t = 1.2)]
    spike_amp_max: f32,

    /// Enable tensor arena and set capacity (0 disables).
    /// The arena stores field snapshots with simulated physical addresses.
    #[arg(long, default_value_t = 0)]
    arena_cap: usize,

    /// Print tensor addresses to stderr (step -> addr mappings).
    /// Useful for debugging address generation and tracking.
    #[arg(long, default_value_t = false)]
    print_addr: bool,

    /// Enable astrocyte field (LocalCoeffs.astro) to modulate decay/diffusion.
    /// Astrocytes provide local modulation of neural activity parameters.
    #[arg(long, default_value_t = false)]
    enable_astro: bool,

    /// Astrocyte field time constant in seconds for relaxation to target.
    /// Controls how quickly astrocyte state adapts to local amplitude.
    #[arg(long, default_value_t = 1.5)]
    astro_tau: f32,

    /// Astrocyte target gain from amplitude: target = clamp01(astro_gain * a).
    /// Higher values make astrocytes more responsive to local activity.
    #[arg(long, default_value_t = 1.0)]
    astro_gain: f32,

    /// Enable eye injector (moving 2D patch).
    /// Simulates visual input as a moving patch on a plane.
    #[arg(long, default_value_t = false)]
    enable_eye: bool,

    /// Enable nose injector (drifting Gaussian sources).
    /// Simulates olfactory input as drifting Gaussian sources in 3D space.
    #[arg(long, default_value_t = false)]
    enable_nose: bool,

    /// ZeroMQ SUB socket address to connect to for receiving external sensory tensors.
    /// If provided, enables consumer mode: field is driven by external sensory stream.
    /// Format: "tcp://host:port" or "ipc://path"
    /// When set, internal injectors are disabled and field steps are event-driven.
    #[arg(long)]
    sensory_sub_addr: Option<String>,
}

/// Main entry point for the sensory cortex simulator.
///
/// Initializes the qualia field, sets up injectors, configures ZeroMQ publisher,
/// and runs the main simulation loop that steps the field and publishes updates.
///
/// # Returns
/// * `Ok(())` - Success (runs indefinitely until interrupted)
/// * `Err` - Error during initialization or runtime
fn main() -> anyhow::Result<()> {
    // Parse command-line arguments into Args structure
    let args = Args::parse();

    // Create dimension array for 3D grid [x, y, z]
    let dims = [args.nx, args.ny, args.nz];
    // Calculate total number of nodes (voxels) in the 3D grid
    let n = (args.nx as usize) * (args.ny as usize) * (args.nz as usize);

    // Initialize random number generator for qualia channel assignment
    let mut rng = rand::rng();
    // Initialize field state with all nodes at zero activity
    let mut field = FieldState {
        step: 0, // Simulation step counter (starts at 0)
        t_sec: 0.0, // Simulation time in seconds (starts at 0.0)
        dims, // Grid dimensions [nx, ny, nz]
        spacing: args.spacing, // Spatial spacing between grid points
        // Initialize all nodes with zero activity and random qualia channels
        nodes: (0..n)
            .map(|_| NodeState {
                a: 0.0, // Amplitude (free Ca-like intensity) - starts at zero
                s: 0.0, // Saturation (buffer capacity fill) - starts at zero
                r: 0.0, // Refractory time remaining - starts at zero (not refractory)
                q: rng.random_range(0u8..=7u8), // Random qualia channel (0-7, 8 channels total)
            })
            .collect(), // Collect iterator into Vec<NodeState>
    };

    // Use default decay parameters (tau_decay, tau_sat, d, theta, k, etc.)
    let params = DecayParams::default();

    // Set up tensor arena if enabled (for storing field snapshots with addresses)
    let mut arena: Option<TensorArena> = if args.arena_cap > 0 {
        // Create arena with specified capacity (ring buffer for field snapshots)
        Some(TensorArena::new(args.arena_cap))
    } else {
        // Arena disabled (capacity = 0)
        None
    };

    // Set up local coefficients if enabled (phase-2 hook for astrocyte modulation)
    let mut local_coeffs: Option<LocalCoeffs> = if args.enable_astro {
        // Create empty local coefficients structure
        let mut lc = LocalCoeffs::empty();
        // Initialize astrocyte field to zero (one value per voxel)
        lc.astro = Some(vec![0.0f32; n]);
        Some(lc) // Return Some with astrocyte field enabled
    } else {
        // Astrocyte modulation disabled
        None
    };

    // Determine if we're in external sensory consumer mode
    let consumer_mode = args.sensory_sub_addr.is_some();

    // Set up modality injectors (only if not in consumer mode)
    let mut injector: Option<CompositeInjector> = if !consumer_mode {
        // Create composite injector to combine multiple sources
        let mut inj = CompositeInjector::new();
        if args.enable_eye {
            // Add eye injector: moving 2D patch on z-plane
            // Parameters: amplitude=0.8, speed=0.5, patch_radius=0.15, plane_axis=2 (z-plane)
            let eye = qualia_core::EyeInjector::new(0.8, 0.5, 0.15, 2);
            inj.add(eye); // Add to composite injector
        }
        if args.enable_nose {
            // Add nose injector: drifting Gaussian sources
            // Parameters: num_sources=3, amplitude=0.6, drift_speed=0.3, radius=0.12, seed=None
            let nose = qualia_core::NoseInjector::new(3, 0.6, 0.3, 0.12, None);
            inj.add(nose); // Add to composite injector
        }
        // Always add baseline noise (provides background activity)
        // Parameters: spikes_per_tick, spike_amp_max
        let noise = qualia_core::BaselineNoiseInjector::new(args.spikes_per_tick, args.spike_amp_max);
        inj.add(noise); // Add to composite injector
        Some(inj)
    } else {
        None // No internal injectors in consumer mode
    };

    // Initialize ZeroMQ context for inter-process communication
    let ctx = zmq::Context::new();
    // Create PUB (publisher) socket for broadcasting field state
    let pub_sock = ctx.socket(zmq::PUB).context("create PUB socket")?;
    // Bind PUB socket to specified address (subscribers will connect to this)
    pub_sock
        .bind(&args.pub_addr)
        .with_context(|| format!("bind PUB to {}", args.pub_addr))?;

    // Set up SUB socket for external sensory input (if in consumer mode)
    let sub_sock: Option<zmq::Socket> = if consumer_mode {
        let sub = ctx.socket(zmq::SUB).context("create SUB socket")?;
        sub.connect(args.sensory_sub_addr.as_ref().unwrap())
            .with_context(|| format!("connect SUB to {}", args.sensory_sub_addr.as_ref().unwrap()))?;
        sub.set_subscribe(b"sensory")
            .context("subscribe to topic 'sensory'")?;
        Some(sub)
    } else {
        None
    };

    // Print startup information to stderr
    eprintln!("sensory_cortex: publishing field on {}", args.pub_addr);
    if consumer_mode {
        eprintln!("  mode: EXTERNAL SENSORY (consumer)");
        eprintln!("  subscribing to: {}", args.sensory_sub_addr.as_ref().unwrap());
    } else {
        eprintln!("  mode: INTERNAL (legacy)");
    }
    // Print tensor arena status if enabled
    if let Some(ref a) = arena {
        eprintln!("  tensor arena: capacity={}", a.capacity());
    }
    // Print astrocyte configuration if enabled
    if args.enable_astro {
        eprintln!(
            "  local coeffs: astro=enabled (tau={}s, gain={})",
            args.astro_tau, args.astro_gain
        );
    }
    // Print injector configuration (only in legacy mode)
    if !consumer_mode {
        eprintln!("  injectors: eye={}, nose={}, noise=always", args.enable_eye, args.enable_nose);
    }

    // Helper function to step field and publish (shared by both modes)
    let step_and_publish = |field: &mut FieldState,
                            dt: f32,
                            inj: &[f32],
                            arena: &mut Option<TensorArena>,
                            local_coeffs: &mut Option<LocalCoeffs>,
                            pub_sock: &zmq::Socket,
                            args: &Args| -> anyhow::Result<()> {
        // Step the field forward one timestep (apply injection, decay, diffusion)
        step_field(field, dt, inj, params, local_coeffs.as_ref())?;

        // Update astrocyte field (bounded low-pass response to amplitude) for next tick
        // Astrocytes adapt to local neural activity with exponential relaxation
        if let Some(ref mut lc) = local_coeffs {
            if let Some(ref mut astro) = lc.astro {
                // Ensure tau is positive (avoid division by zero)
                let tau = args.astro_tau.max(1e-6);
                // Calculate relaxation coefficient (clamped to [0, 1])
                let k = (dt / tau).min(1.0);
                // Update astrocyte state for each voxel
                for (i, node) in field.nodes.iter().enumerate() {
                    // Calculate target astrocyte state from local amplitude (clamped to [0, 1])
                    let target = clamp01(args.astro_gain * node.a);
                    // Exponential relaxation toward target: astro_new = astro + k * (target - astro)
                    astro[i] = clamp01(astro[i] + k * (target - astro[i]));
                }
            }
        }

        // Deposit field snapshot into tensor arena if enabled
        // Arena stores snapshots with simulated physical addresses for later retrieval
        if let Some(ref mut a) = arena {
            // Deposit current field state and get its address
            let addr = a.deposit(field);
            // Optionally print address mapping for debugging
            if args.print_addr {
                eprintln!("step {} -> TensorAddr({})", field.step, addr.0);
            }
        }

        // Publish field state as msgpack payload under topic "field"
        // Serialize FieldState to msgpack binary format
        let payload = rmp_serde::to_vec_named(field).context("serialize FieldState")?;
        // Send multipart message: [topic, payload]
        pub_sock
            .send_multipart([b"field".as_slice(), payload.as_slice()], 0)
            .context("publish FieldState")?;

        Ok(())
    };

    if consumer_mode {
        // CONSUMER MODE: Event-driven loop, wait for sensory tensors
        let sub = sub_sock.as_ref().unwrap();
        loop {
            // Receive multipart message (topic + payload)
            let parts = sub.recv_multipart(0).context("recv sensory tensor")?;
            // Validate message format (should be [topic, payload])
            if parts.len() != 2 {
                eprintln!("warning: unexpected message format, skipping");
                continue;
            }
            // Decode sensory tensor message
            let msg: SensoryTensorMessage = rmp_serde::from_slice(&parts[1])
                .context("deserialize SensoryTensorMessage")?;

            // Validate dimensions match
            if msg.dims != field.dims {
                anyhow::bail!(
                    "dimension mismatch: field {:?} vs sensory {:?}",
                    field.dims,
                    msg.dims
                );
            }
            // Validate injection vector length
            let expected_len = (msg.dims[0] as usize) * (msg.dims[1] as usize) * (msg.dims[2] as usize);
            if msg.inj.len() != expected_len {
                anyhow::bail!(
                    "injection length mismatch: expected {}, got {}",
                    expected_len,
                    msg.inj.len()
                );
            }

            // Validate and apply optional tensor fields if provided
            // These fields allow the generator to provide a fully compliant tensor object
            if let Some(ref amp) = msg.amplitude {
                if amp.len() != expected_len {
                    anyhow::bail!(
                        "amplitude length mismatch: expected {}, got {}",
                        expected_len,
                        amp.len()
                    );
                }
                // Apply amplitude values to field nodes
                for (i, node) in field.nodes.iter_mut().enumerate() {
                    node.a = amp[i].max(0.0); // Ensure non-negative
                }
            }

            if let Some(ref sat) = msg.saturation {
                if sat.len() != expected_len {
                    anyhow::bail!(
                        "saturation length mismatch: expected {}, got {}",
                        expected_len,
                        sat.len()
                    );
                }
                // Apply saturation values to field nodes
                for (i, node) in field.nodes.iter_mut().enumerate() {
                    node.s = sat[i].max(0.0).min(1.0); // Clamp to [0, 1]
                }
            }

            if let Some(ref qual) = msg.qualia {
                if qual.len() != expected_len {
                    anyhow::bail!(
                        "qualia length mismatch: expected {}, got {}",
                        expected_len,
                        qual.len()
                    );
                }
                // Apply qualia channel assignments to field nodes
                for (i, node) in field.nodes.iter_mut().enumerate() {
                    node.q = qual[i] % 8; // Ensure valid qualia channel (0-7)
                }
            }

            if let Some(ref refr) = msg.refractory {
                if refr.len() != expected_len {
                    anyhow::bail!(
                        "refractory length mismatch: expected {}, got {}",
                        expected_len,
                        refr.len()
                    );
                }
                // Apply refractory times to field nodes
                for (i, node) in field.nodes.iter_mut().enumerate() {
                    node.r = refr[i].max(0.0); // Ensure non-negative
                }
            }

            // Apply astrocyte state if provided and astrocyte is enabled
            if let Some(ref astro) = msg.astrocyte {
                if astro.len() != expected_len {
                    anyhow::bail!(
                        "astrocyte length mismatch: expected {}, got {}",
                        expected_len,
                        astro.len()
                    );
                }
                // Apply astrocyte state to local_coeffs if enabled
                if let Some(ref mut lc) = local_coeffs {
                    if let Some(ref mut astro_field) = lc.astro {
                        for (i, &val) in astro.iter().enumerate() {
                            astro_field[i] = val.max(0.0).min(1.0); // Clamp to [0, 1]
                        }
                    } else {
                        // Initialize astrocyte field if not already present
                        lc.astro = Some(astro.iter().map(|&v| v.max(0.0).min(1.0)).collect());
                    }
                }
            }

            // Step field using received sensory tensor
            step_and_publish(
                &mut field,
                msg.dt_sec,
                &msg.inj,
                &mut arena,
                &mut local_coeffs,
                &pub_sock,
                &args,
            )?;
        }
    } else {
        // LEGACY MODE: Internal injectors + fixed rate pacing
        // Calculate target duration between ticks based on publish rate (Hz)
        // Ensure hz is at least 0.001 to avoid division by zero
        let tick_target = Duration::from_secs_f32(1.0 / args.hz.max(1e-3));
        // Track when next tick should occur (start from current time)
        let mut next_tick = Instant::now();

        // Main simulation loop (runs indefinitely until interrupted)
        loop {
            // Build injection vector using modality injectors (eye, nose, noise)
            // Initialize injection buffer to zero for all voxels
            let mut inj = vec![0.0f32; n];
            // Apply all enabled injectors (additive injection into buffer)
            if let Some(ref mut inj_ref) = injector {
                inj_ref.inject(field.t_sec, field.dims, field.spacing, &mut inj);
            }

            // Legacy "spotlight" (kept for backward compatibility if no eye injector)
            // Only add if eye injector is disabled (fallback visual pattern)
            if !args.enable_eye {
                // Calculate phase for moving spotlight pattern (oscillating between 0 and 1)
                let phase = (field.t_sec * 0.8).sin() * 0.5 + 0.5; // Normalize sin to [0, 1]
                // Calculate spotlight center coordinates (moving pattern)
                let cx = (phase * (args.nx as f32 - 1.0)) as i32; // X center oscillates
                let cy = ((1.0 - phase) * (args.ny as f32 - 1.0)) as i32; // Y center oscillates (opposite phase)
                let cz = ((0.3 + 0.7 * (field.t_sec * 0.33).sin().abs()) * (args.nz as f32 - 1.0)) as i32; // Z center oscillates slowly

                // Apply spotlight injection in a 7x7x5 voxel region around center
                for dz in -2..=2 { // Z range: -2 to +2 (5 voxels)
                    for dy in -3..=3 { // Y range: -3 to +3 (7 voxels)
                        for dx in -3..=3 { // X range: -3 to +3 (7 voxels)
                            // Clamp coordinates to grid boundaries (reflecting boundaries)
                            let x = (cx + dx).clamp(0, args.nx as i32 - 1) as usize;
                            let y = (cy + dy).clamp(0, args.ny as i32 - 1) as usize;
                            let z = (cz + dz).clamp(0, args.nz as i32 - 1) as usize;
                            // Calculate linear index from 3D coordinates (x-fastest ordering)
                            let idx = x + (args.nx as usize) * (y + (args.ny as usize) * z);
                            // Add spotlight injection amplitude (0.9)
                            inj[idx] += 0.9;
                        }
                    }
                }
            }

            // Step field and publish
            step_and_publish(
                &mut field,
                args.dt,
                &inj,
                &mut arena,
                &mut local_coeffs,
                &pub_sock,
                &args,
            )?;

            // Rate limiting / pacing: maintain target publish rate
            // Calculate when next tick should occur
            next_tick += tick_target;
            // Get current wall-clock time
            let now = Instant::now();
            if next_tick > now {
                // If we're ahead of schedule, sleep until next tick time
                std::thread::sleep(next_tick - now);
            } else {
                // If we're behind schedule, reset next_tick to now (catch up)
                next_tick = now;
            }
        }
    }
}

