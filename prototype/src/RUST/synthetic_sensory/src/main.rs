//! Synthetic Sensory Publisher
//!
//! This application generates synthetic sensory tensor streams with:
//! - Smooth sinusoidal amplitude modulation (oscillates from amp_min to amp_max)
//! - Markov-driven variable timing and frequency
//! - Spatial gradient patterns or Gaussian patches
//!
//! Published on ZMQ topic "sensory" as msgpack-encoded SensoryTensorMessage.

// Import error handling utilities for context-aware error messages
use anyhow::Context as _;
// Import command-line argument parsing library
use clap::Parser;
// Import sensory tensor message types from qualia_core library
use qualia_core::{SensoryTensorMessage, SensoryTensorMeta};
// Import random number generation traits
use rand::Rng;
// Import duration type for time-based operations
use std::time::Duration;

/// Markov state for temporal dynamics.
///
/// Each state defines a modulation frequency and frame delay,
/// allowing the stream to vary both the signal frequency and
/// the temporal cadence of frame emission.
///
/// # Fields
///
/// * `mod_freq_hz` - Modulation frequency in Hz for sinusoidal amplitude modulation
/// * `frame_dt_sec` - Frame delay in seconds between frame emissions
#[derive(Debug, Clone, Copy)]
struct MarkovState {
    /// Modulation frequency in Hz (for sinusoidal amplitude).
    mod_freq_hz: f32,
    /// Frame delay in seconds (time between frame emissions).
    frame_dt_sec: f32,
}

/// Markov chain for state transitions.
///
/// Maintains current state and transition probabilities.
/// High self-transition probability ensures stability.
///
/// # Fields
///
/// * `current_state` - Index of the currently active state in the states vector
/// * `states` - Vector of available Markov states, each defining frequency and delay
/// * `transition_matrix` - 2D probability matrix where [from_state][to_state] = transition probability.
///   Each row must sum to 1.0 to be a valid probability distribution.
struct MarkovChain {
    /// Current state index.
    current_state: usize,
    /// Available states.
    states: Vec<MarkovState>,
    /// Transition matrix: [from_state][to_state] = probability.
    /// Rows must sum to 1.0.
    transition_matrix: Vec<Vec<f32>>,
}

impl MarkovChain {
    /// Create a new Markov chain with default states.
    ///
    /// Default states provide a range of frequencies and delays
    /// with high self-transition probability for stability.
    ///
    /// # Returns
    ///
    /// A new `MarkovChain` instance initialized with default states and
    /// a transition matrix where each state has 85% probability of staying
    /// in the same state and 5% probability of transitioning to each other state.
    fn new() -> Self {
        // Define states: (mod_freq_hz, frame_dt_sec)
        // Create vector of MarkovState instances with varying frequency and delay combinations
        let states = vec![
            MarkovState {
                mod_freq_hz: 0.5,      // 0.5 Hz modulation frequency
                frame_dt_sec: 0.02,    // 20ms frame delay (50 fps)
            }, // Fast modulation, fast frames
            MarkovState {
                mod_freq_hz: 0.2,      // 0.2 Hz modulation frequency
                frame_dt_sec: 0.05,    // 50ms frame delay (20 fps)
            }, // Slow modulation, medium frames
            MarkovState {
                mod_freq_hz: 0.1,      // 0.1 Hz modulation frequency
                frame_dt_sec: 0.1,     // 100ms frame delay (10 fps)
            }, // Very slow modulation, slow frames
            MarkovState {
                mod_freq_hz: 1.0,      // 1.0 Hz modulation frequency
                frame_dt_sec: 0.03,    // 30ms frame delay (~33 fps)
            }, // Fast modulation, medium frames
        ];

        // Get the number of states for matrix dimension
        let num_states = states.len();
        // Create transition matrix with high self-transition probability
        // Each row sums to 1.0 (valid probability distribution)
        // Initialize as num_states x num_states matrix filled with zeros
        let mut transition_matrix = vec![vec![0.0; num_states]; num_states];
        // Populate each row of the transition matrix
        for i in 0..num_states {
            // Self-transition probability: 0.85 (high stability)
            // This means 85% chance of staying in the current state
            transition_matrix[i][i] = 0.85;
            // Remaining probability distributed evenly among other states
            // Calculate remaining probability after self-transition
            let remaining = 1.0 - 0.85;
            // Divide remaining probability equally among all other states
            let per_other = remaining / (num_states - 1) as f32;
            // Set transition probabilities to all other states
            for j in 0..num_states {
                if i != j {
                    // Assign equal probability to transition to each other state
                    transition_matrix[i][j] = per_other;
                }
            }
        }

        // Return new MarkovChain instance with initial state 0
        Self {
            current_state: 0,          // Start at first state (index 0)
            states,                    // Store the states vector
            transition_matrix,         // Store the transition probability matrix
        }
    }

    /// Get the current state.
    ///
    /// Returns a reference to the `MarkovState` that is currently active.
    ///
    /// # Returns
    ///
    /// A reference to the current `MarkovState` containing the modulation
    /// frequency and frame delay for the current state.
    fn current(&self) -> &MarkovState {
        // Return reference to the state at the current state index
        &self.states[self.current_state]
    }

    /// Sample next state from transition probabilities.
    ///
    /// Uses current state's row in transition matrix to select next state
    /// based on cumulative probability distribution. This implements a
    /// standard Markov chain state transition using inverse transform sampling.
    ///
    /// # Arguments
    ///
    /// * `rng` - Mutable reference to a random number generator implementing the `Rng` trait
    ///
    /// # Algorithm
    ///
    /// 1. Get the transition probabilities for the current state
    /// 2. Generate a random number in [0, 1)
    /// 3. Use cumulative sum to find which state to transition to
    /// 4. Update current_state to the selected state
    fn step(&mut self, rng: &mut impl Rng) {
        // Get the row of transition probabilities for the current state
        let row = &self.transition_matrix[self.current_state];
        // Generate a random float in the range [0.0, 1.0)
        let r: f32 = rng.random_range(0.0..1.0);
        // Initialize cumulative sum for inverse transform sampling
        let mut cumsum = 0.0;
        // Iterate through each state's transition probability
        for (i, &prob) in row.iter().enumerate() {
            // Add this state's probability to cumulative sum
            cumsum += prob;
            // If random number falls within this cumulative range, select this state
            if r <= cumsum {
                // Transition to state i
                self.current_state = i;
                // Exit early once state is selected
                return;
            }
        }
        // Fallback: stay in current state (shouldn't happen if matrix is valid)
        // This handles edge cases where floating point precision might cause issues
        self.current_state = self.current_state;
    }
}

/// Command-line arguments for synthetic sensory publisher.
///
/// This struct uses the `clap` derive macro to automatically generate
/// command-line argument parsing. All fields can be set via command-line
/// flags with `--field_name value` syntax.
///
/// # Examples
///
/// ```bash
/// synthetic_sensory --pub_addr tcp://127.0.0.1:5556 --nx 64 --ny 48 --enable_gradient
/// ```
#[derive(Parser, Debug)]
#[command(name = "synthetic_sensory", about = "Synthetic sensory tensor publisher")]
struct Args {
    /// ZeroMQ PUB socket address to bind for publishing sensory tensors.
    /// Format: "tcp://host:port" or "ipc://path"
    #[arg(long, default_value = "tcp://127.0.0.1:5556")]
    pub_addr: String,

    /// Grid size in x dimension (number of voxels along x-axis).
    /// Determines the width of the 3D tensor grid.
    #[arg(long, default_value_t = 32)]
    nx: u32,
    /// Grid size in y dimension (number of voxels along y-axis).
    /// Determines the height of the 3D tensor grid.
    #[arg(long, default_value_t = 24)]
    ny: u32,
    /// Grid size in z dimension (number of voxels along z-axis).
    /// Determines the depth of the 3D tensor grid.
    #[arg(long, default_value_t = 16)]
    nz: u32,

    /// Spatial spacing between grid points in arbitrary units.
    /// Used for distance calculations in spatial pattern generation.
    #[arg(long, default_value_t = 0.06)]
    spacing: f32,

    /// Minimum amplitude (oscillates from this value to amp_max).
    /// The lower bound of the sinusoidal amplitude modulation range.
    #[arg(long, default_value_t = 0.01)]
    amp_min: f32,

    /// Maximum amplitude (oscillates from amp_min to this value).
    /// The upper bound of the sinusoidal amplitude modulation range.
    #[arg(long, default_value_t = 0.99)]
    amp_max: f32,

    /// Gaussian patch center X coordinate (normalized [0, 1]).
    /// 0.0 = left edge, 1.0 = right edge of the grid.
    #[arg(long, default_value_t = 0.5)]
    patch_cx: f32,

    /// Gaussian patch center Y coordinate (normalized [0, 1]).
    /// 0.0 = bottom edge, 1.0 = top edge of the grid.
    #[arg(long, default_value_t = 0.5)]
    patch_cy: f32,

    /// Gaussian patch center Z coordinate (normalized [0, 1]).
    /// 0.0 = back edge, 1.0 = front edge of the grid.
    #[arg(long, default_value_t = 0.5)]
    patch_cz: f32,

    /// Gaussian patch radius (in grid units).
    /// Controls the spatial extent of the Gaussian pattern.
    #[arg(long, default_value_t = 0.15)]
    patch_radius: f32,

    /// Enable baseline noise injection at low amplitude.
    /// When true, adds random noise to a subset of voxels.
    #[arg(long, default_value_t = false)]
    enable_noise: bool,

    /// Baseline noise amplitude (if enabled).
    /// Maximum amplitude of injected noise values.
    #[arg(long, default_value_t = 0.05)]
    noise_amp: f32,

    /// Initial phase offset (radians).
    /// Starting phase for the sinusoidal amplitude modulation.
    #[arg(long, default_value_t = 0.0)]
    phase_init: f32,

    /// Enable gradient pattern (linear gradient along specified axis).
    /// When true, uses gradient pattern instead of Gaussian patch.
    #[arg(long, default_value_t = false)]
    enable_gradient: bool,

    /// Gradient axis: 'x', 'y', or 'z' (default: 'x').
    /// Specifies which spatial dimension the gradient varies along.
    #[arg(long, default_value = "x")]
    gradient_axis: String,

    /// Gradient direction: 'forward' (0 to 1) or 'reverse' (1 to 0) (default: 'forward').
    /// Controls whether gradient increases or decreases along the axis.
    #[arg(long, default_value = "forward")]
    gradient_direction: String,

    /// Gradient strength multiplier (default: 1.0).
    /// Scales the gradient pattern intensity.
    #[arg(long, default_value_t = 1.0)]
    gradient_strength: f32,
}

/// Generate base spatial pattern (Gaussian patch).
///
/// Creates a 3D Gaussian pattern centered at the specified location.
/// Returns a vector of weights in [0, 1] for each voxel.
///
/// The pattern uses a Gaussian falloff function: w = exp(-d² / (r² * 0.5))
/// where d is the distance from center and r is the radius.
///
/// # Arguments
///
/// * `dims` - Array of three u32 values representing [nx, ny, nz] grid dimensions
/// * `spacing` - Spatial spacing between grid points (used for radius scaling)
/// * `center` - Tuple of three f32 values (cx, cy, cz) in normalized [0, 1] coordinates
/// * `radius` - Radius of the Gaussian patch in grid units
///
/// # Returns
///
/// A `Vec<f32>` containing pattern weights for each voxel, ordered as:
/// `[x0y0z0, x1y0z0, ..., x(nx-1)y0z0, x0y1z0, ...]`
///
/// # Algorithm
///
/// 1. Convert normalized center coordinates to grid indices
/// 2. Pre-compute squared radius threshold
/// 3. For each voxel, calculate squared distance from center
/// 4. If within radius, apply Gaussian falloff function
fn generate_spatial_pattern(
    dims: [u32; 3],                    // Grid dimensions [nx, ny, nz]
    spacing: f32,                      // Spacing between grid points
    center: (f32, f32, f32),           // Center coordinates (normalized [0, 1])
    radius: f32,                       // Patch radius in grid units
) -> Vec<f32> {
    // Destructure dimensions array into individual components
    let [nx, ny, nz] = dims;
    // Convert u32 dimensions to usize for indexing
    let nx = nx as usize;
    let ny = ny as usize;
    let nz = nz as usize;
    // Calculate total number of voxels in the 3D grid
    let n = nx * ny * nz;

    // Convert normalized center [0, 1] to grid coordinates
    // Multiply normalized coordinate by dimension size to get grid index
    let cx = center.0 * (nx as f32);   // X center in grid coordinates
    let cy = center.1 * (ny as f32);   // Y center in grid coordinates
    let cz = center.2 * (nz as f32);   // Z center in grid coordinates

    // Pre-compute squared radius for distance comparison
    // Divide radius by spacing to convert to grid units, then square it
    // Using squared distance avoids expensive sqrt() operations
    let r_sq = (radius / spacing).powi(2);

    // Initialize pattern vector with zeros for all voxels
    let mut pattern = vec![0.0f32; n];

    // Iterate over all voxels in 3D grid (z, y, x nested loops)
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                // Calculate linear index from 3D coordinates
                // Formula: idx = x + nx * (y + ny * z)
                let idx = x + nx * (y + ny * z);

                // Calculate distance from patch center (squared)
                // Compute differences in each dimension
                let dx = (x as f32) - cx;   // X distance from center
                let dy = (y as f32) - cy;   // Y distance from center
                let dz = (z as f32) - cz;   // Z distance from center
                // Calculate squared Euclidean distance (avoid sqrt for performance)
                let dist_sq = dx * dx + dy * dy + dz * dz;

                // Gaussian falloff within patch radius
                // Only compute weight if voxel is within the patch radius
                if dist_sq <= r_sq {
                    // Apply Gaussian falloff: w = exp(-d² / (r² * 0.5))
                    // The 0.5 factor controls the width of the Gaussian
                    let w = (-dist_sq / (r_sq * 0.5)).exp();
                    // Store the computed weight for this voxel
                    pattern[idx] = w;
                }
                // If outside radius, pattern[idx] remains 0.0 (already initialized)
            }
        }
    }

    // Return the completed pattern vector
    pattern
}

/// Generate gradient pattern (linear gradient along specified axis).
///
/// Creates a linear gradient pattern along the specified axis.
/// Returns a vector of weights in [0, 1] for each voxel (scaled by strength).
///
/// The gradient varies linearly from 0 to 1 (or 1 to 0 if reversed) along
/// the specified axis, with all voxels at the same position along that axis
/// having the same value.
///
/// # Arguments
///
/// * `dims` - Array of three u32 values representing [nx, ny, nz] grid dimensions
/// * `axis` - String specifying gradient axis: "x", "y", or "z" (case-insensitive)
/// * `direction` - String: "forward" (0→1) or "reverse" (1→0) (case-insensitive)
/// * `strength` - Multiplier to scale the gradient values (default: 1.0)
///
/// # Returns
///
/// A `Vec<f32>` containing gradient weights for each voxel, ordered as:
/// `[x0y0z0, x1y0z0, ..., x(nx-1)y0z0, x0y1z0, ...]`
///
/// # Examples
///
/// - `axis="x", direction="forward"`: gradient increases from left (0) to right (1)
/// - `axis="z", direction="reverse"`: gradient decreases from back (1) to front (0)
fn generate_gradient_pattern(
    dims: [u32; 3],                    // Grid dimensions [nx, ny, nz]
    axis: &str,                        // Gradient axis: "x", "y", or "z"
    direction: &str,                   // Direction: "forward" or "reverse"
    strength: f32,                     // Strength multiplier for gradient values
) -> Vec<f32> {
    // Destructure dimensions array into individual components
    let [nx, ny, nz] = dims;
    // Convert u32 dimensions to usize for indexing
    let nx = nx as usize;
    let ny = ny as usize;
    let nz = nz as usize;
    // Calculate total number of voxels in the 3D grid
    let n = nx * ny * nz;

    // Initialize pattern vector with zeros for all voxels
    let mut pattern = vec![0.0f32; n];

    // Determine which axis to use for gradient and get dimension size
    // Match axis string (case-insensitive) to get dimension size and axis index
    let (dim_size, axis_idx) = match axis.to_lowercase().as_str() {
        "x" => (nx, 0),                // X-axis: use nx dimension, index 0
        "y" => (ny, 1),                // Y-axis: use ny dimension, index 1
        "z" => (nz, 2),                // Z-axis: use nz dimension, index 2
        _ => {
            // Invalid axis: print warning and default to X-axis
            eprintln!("warning: invalid gradient axis '{}', using 'x'", axis);
            (nx, 0)                    // Default to X-axis
        }
    };

    // Determine gradient direction
    // Check if direction is "reverse" (case-insensitive)
    let reverse = direction.to_lowercase() == "reverse";

    // Iterate over all voxels in 3D grid (z, y, x nested loops)
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                // Calculate linear index from 3D coordinates
                // Formula: idx = x + nx * (y + ny * z)
                let idx = x + nx * (y + ny * z);
                
                // Get coordinate along the specified axis
                // Extract the coordinate value for the gradient axis
                let coord = match axis_idx {
                    0 => x,            // X-axis: use x coordinate
                    1 => y,            // Y-axis: use y coordinate
                    2 => z,            // Z-axis: use z coordinate
                    _ => x,            // Fallback to x (shouldn't happen)
                };

                // Calculate gradient value: normalized position along axis [0, 1]
                // Normalize coordinate to [0, 1] range based on dimension size
                let gradient_value = if dim_size > 1 {
                    // Normal case: divide by (dim_size - 1) to get [0, 1]
                    coord as f32 / (dim_size - 1) as f32
                } else {
                    // Edge case: if dimension is 1, use middle value
                    0.5
                };

                // Apply direction
                // Reverse direction if requested (flip 0↔1)
                let value = if reverse {
                    // Reverse: flip the gradient (1.0 - gradient_value)
                    1.0 - gradient_value
                } else {
                    // Forward: use gradient value as-is
                    gradient_value
                };

                // Apply strength multiplier
                // Scale the gradient value by the strength parameter
                pattern[idx] = value * strength;
            }
        }
    }

    // Return the completed gradient pattern vector
    pattern
}

/// Main entry point for the synthetic sensory publisher application.
///
/// This function orchestrates the entire synthetic sensory data generation pipeline:
/// 1. Parses command-line arguments
/// 2. Generates spatial patterns (Gaussian patch or gradient)
/// 3. Initializes ZeroMQ publisher socket and Markov chain
/// 4. Enters main loop that:
///    - Gets current Markov state (frequency and timing)
///    - Calculates time-varying amplitude using sinusoidal modulation (oscillates from amp_min to amp_max)
///    - Applies amplitude to spatial pattern
///    - Optionally injects noise
///    - Serializes and publishes sensory tensor messages
///    - Updates phase and simulation time
///    - Transitions Markov chain to next state
///    - Sleeps for variable interval (from Markov state)
///
/// # Returns
///
/// Returns `anyhow::Result<()>` which will be `Ok(())` if the program runs
/// successfully, or an `Err` containing context about what went wrong.
///
/// # Errors
///
/// This function can return errors for:
/// - ZeroMQ socket creation or binding failures
/// - Message serialization failures
/// - Message publishing failures
fn main() -> anyhow::Result<()> {
    // Parse command-line arguments into Args struct
    // Uses clap derive macro to automatically handle argument parsing
    let args = Args::parse();

    // Create dimensions array from parsed arguments
    let dims = [args.nx, args.ny, args.nz];
    // Calculate total number of voxels in the 3D grid
    let n = (args.nx as usize) * (args.ny as usize) * (args.nz as usize);

    // Generate base spatial pattern (Gaussian patch)
    // This creates the underlying spatial structure that will be modulated
    let spatial_pattern = generate_spatial_pattern(
        dims,                                          // Grid dimensions
        args.spacing,                                  // Spacing between grid points
        (args.patch_cx, args.patch_cy, args.patch_cz), // Patch center coordinates
        args.patch_radius,                             // Patch radius
    );

    // Generate gradient pattern if enabled
    // If gradient is enabled, create gradient pattern; otherwise use None
    let gradient_pattern = if args.enable_gradient {
        // Generate gradient pattern with specified parameters
        Some(generate_gradient_pattern(
            dims,                      // Grid dimensions
            &args.gradient_axis,        // Gradient axis ("x", "y", or "z")
            &args.gradient_direction,   // Gradient direction ("forward" or "reverse")
            args.gradient_strength,     // Gradient strength multiplier
        ))
    } else {
        // Gradient disabled: use None to indicate Gaussian patch should be used
        None
    };

    // Initialize phase accumulator (continuous, avoids discontinuities)
    // Phase tracks the current position in the sinusoidal modulation cycle
    // Starts at user-specified initial phase offset
    let mut phase = args.phase_init;

    // Initialize random number generator
    // Used for noise injection if enabled and Markov chain state transitions
    let mut rng = rand::rng();

    // Initialize Markov chain for temporal dynamics
    // Provides fluctuating modulation frequency and frame timing
    let mut markov = MarkovChain::new();

    // Initialize ZeroMQ context and publisher
    // Create new ZeroMQ context (required for creating sockets)
    let ctx = zmq::Context::new();
    // Create PUB (publisher) socket for broadcasting sensory tensor messages
    let pub_sock = ctx.socket(zmq::PUB).context("create PUB socket")?;
    // Bind the publisher socket to the specified address
    // This makes the socket available for subscribers to connect to
    pub_sock
        .bind(&args.pub_addr)
        .with_context(|| format!("bind PUB to {}", args.pub_addr))?;

    // Print configuration information to stderr for user feedback
    eprintln!("synthetic_sensory: publishing on {}", args.pub_addr);
    eprintln!("  dims: {:?}, spacing: {}", dims, args.spacing);
    eprintln!("  amplitude: min={}, max={}", args.amp_min, args.amp_max);
    eprintln!("  patch: center=({}, {}, {}), radius={}", args.patch_cx, args.patch_cy, args.patch_cz, args.patch_radius);
    // Print gradient settings if gradient is enabled
    if args.enable_gradient {
        eprintln!("  gradient: axis={}, direction={}, strength={}", args.gradient_axis, args.gradient_direction, args.gradient_strength);
    }
    eprintln!("  update interval: Markov-driven (variable timing)");

    // Simulation time accumulator
    // Tracks the current simulation time in seconds
    let mut t_sec = 0.0;

    // Main loop: generate and publish sensory tensors
    // This loop runs indefinitely, generating and publishing one frame per iteration
    loop {
        // Get current Markov state for this frame
        // Provides modulation frequency and frame timing for this iteration
        let state = markov.current();
        let mod_freq_hz = state.mod_freq_hz;
        let frame_dt_sec = state.frame_dt_sec;

        // Calculate current amplitude: smooth sinusoidal oscillation from amp_min to amp_max
        // sin(φ) ranges from -1 to +1
        // (sin(φ) + 1) / 2 ranges from 0 to 1
        // Scale to [amp_min, amp_max] range
        let normalized_sin = (phase.sin() + 1.0) / 2.0;  // [0, 1]
        let amplitude = args.amp_min + (args.amp_max - args.amp_min) * normalized_sin;  // [amp_min, amp_max]

        // Build injection tensor
        // Initialize vector to hold the final sensory tensor values
        let mut inj = vec![0.0f32; n];
        
        // Apply spatial pattern with amplitude modulation
        if let Some(ref grad) = gradient_pattern {
            // Use gradient pattern (with optional amplitude modulation)
            // Multiply gradient pattern by current amplitude for each voxel
            for i in 0..n {
                inj[i] = amplitude * grad[i];
            }
        } else {
            // Use Gaussian patch pattern (with amplitude modulation)
            // Multiply Gaussian patch pattern by current amplitude for each voxel
            for i in 0..n {
                inj[i] = amplitude * spatial_pattern[i];
            }
        }

        // Add baseline noise if enabled
        // Inject random noise into a sparse subset of voxels
        if args.enable_noise {
            // Add noise to approximately 5% of voxels (n / 20)
            for _ in 0..(n / 20) {
                // Sparse noise: ~5% of voxels
                // Randomly select a voxel index
                let idx = rng.random_range(0..n);
                // Add random noise value in range [0, noise_amp) to selected voxel
                inj[idx] += rng.random_range(0.0..args.noise_amp);
            }
        }

        // Generate amplitude tensor (same pattern as injection, but as separate field)
        // This represents the amplitude state of each voxel
        let amplitude_tensor: Vec<f32> = inj.clone();

        // Generate saturation tensor (derived from amplitude with saturation mapping)
        // Saturation tracks local buffer/capacity, typically related to amplitude
        // Use a smooth mapping: s = clamp01(amplitude * saturation_gain)
        let saturation_gain = 0.8; // Saturation typically lags behind amplitude
        let saturation_tensor: Vec<f32> = amplitude_tensor
            .iter()
            .map(|&a| (a * saturation_gain).min(1.0).max(0.0))
            .collect();

        // Generate qualia channel assignments (0-7) based on spatial position
        // Use a spatial hash to assign consistent qualia channels per location
        let qualia_tensor: Vec<u8> = (0..n)
            .map(|idx| {
                // Convert linear index to 3D coordinates
                let x = idx % (dims[0] as usize);
                let y = (idx / (dims[0] as usize)) % (dims[1] as usize);
                let z = idx / ((dims[0] * dims[1]) as usize);
                // Hash coordinates to get consistent qualia channel (0-7)
                let hash = (x as u32).wrapping_mul(73856093)
                    ^ (y as u32).wrapping_mul(19349663)
                    ^ (z as u32).wrapping_mul(83492791);
                (hash % 8) as u8
            })
            .collect();

        // Generate astrocyte state tensor (initialized from amplitude with low-pass characteristic)
        // Astrocytes respond to local activity, so initialize based on amplitude
        // Use a lower gain to represent slower astrocyte response
        let astro_gain = 0.6; // Astrocytes respond more slowly than direct amplitude
        let astrocyte_tensor: Vec<f32> = amplitude_tensor
            .iter()
            .map(|&a| (a * astro_gain).min(1.0).max(0.0))
            .collect();

        // Generate refractory times (typically start at 0, but can be set if needed)
        // Refractory period blocks injection, so usually starts at 0 for new activity
        let refractory_tensor: Vec<f32> = vec![0.0; n];

        // Create sensory tensor message
        // Package all the data into a SensoryTensorMessage struct with all tensor fields
        let msg = SensoryTensorMessage {
            dims,                      // Grid dimensions [nx, ny, nz]
            spacing: args.spacing,      // Spatial spacing between grid points
            t_sec,                     // Current simulation time
            dt_sec: frame_dt_sec,      // Time step between frames
            inj,                       // Injection tensor (the actual data values)
            amplitude: Some(amplitude_tensor),      // Amplitude values per voxel
            saturation: Some(saturation_tensor),    // Saturation values per voxel
            qualia: Some(qualia_tensor),            // Qualia channel assignments per voxel
            astrocyte: Some(astrocyte_tensor),      // Astrocyte state values per voxel
            refractory: Some(refractory_tensor),    // Refractory times per voxel
            meta: Some(SensoryTensorMeta {
                state_idx: Some(markov.current_state),  // Current Markov state index
                mod_freq_hz: Some(mod_freq_hz), // Modulation frequency metadata
                amplitude: Some(amplitude),    // Current amplitude metadata
            }),
        };

        // Serialize and publish
        // Convert SensoryTensorMessage to msgpack binary format
        let payload = rmp_serde::to_vec_named(&msg).context("serialize SensoryTensorMessage")?;
        // Publish message on ZeroMQ with topic "sensory" and serialized payload
        // send_multipart sends topic frame first, then data frame
        pub_sock
            .send_multipart([b"sensory".as_slice(), payload.as_slice()], 0)
            .context("publish SensoryTensorMessage")?;

        // Update phase: φ ← φ + 2πf dt (continuous, smooth transitions)
        // Increment phase by the amount corresponding to one time step
        // Formula: phase_change = 2π * frequency * time_step
        // Uses current Markov state's modulation frequency
        phase += 2.0 * std::f32::consts::PI * mod_freq_hz * frame_dt_sec;
        // Keep phase in reasonable range (avoid overflow, but allow continuous accumulation)
        // Periodically reduce phase to prevent unbounded growth while maintaining continuity
        if phase > 1000.0 {
            phase -= 1000.0;
        }

        // Advance simulation time
        // Increment simulation time by the frame interval (from current Markov state)
        t_sec += frame_dt_sec;

        // Transition to next Markov state (may stay in same state with 85% probability)
        // This allows the system to occasionally switch frequency/timing regimes
        markov.step(&mut rng);

        // Sleep for frame_dt_sec (variable interval from Markov state)
        // Block execution for the frame interval to maintain real-time pacing
        std::thread::sleep(Duration::from_secs_f32(frame_dt_sec));
    }
}
