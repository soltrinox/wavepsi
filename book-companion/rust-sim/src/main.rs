// External dependencies for error handling, CLI parsing, random number generation, serialization, and file I/O
use anyhow::Result; // Error handling with context
use clap::{Parser, ValueEnum}; // Command-line argument parsing
use rand::{rngs::SmallRng, Rng, SeedableRng}; // Random number generation with seed support
use serde::{Deserialize, Serialize}; // JSON serialization/deserialization
use std::collections::{HashMap, VecDeque}; // Hash maps and double-ended queues
use std::fs::{create_dir_all, read_to_string, File}; // File system operations
use std::io::{BufWriter}; // Buffered writing for efficient I/O
use std::path::PathBuf; // Cross-platform path handling
use std::sync::{Arc, Mutex}; // Thread-safe writer sharing
use std::sync::mpsc; // Overwatch event channel
use std::thread; // Spawn wave and overwatch threads

// Module decomposition: visualization (frame types/writer), overwatch (merge listener),
// and simulation (wave dynamics and activation) live in their own files.
mod viz;
mod overwatch;
mod sim;

use crate::overwatch::OverwatchMsg;

// Constants defining the simulation dimensions
const DIM: usize = 16; // Dimensionality of the feature space for software clusters
const BASIS_PER_CLUSTER: usize = 3; // Number of basis vectors per cluster for pattern matching
const CENTIMETRES_TO_METRES: f32 = 0.01;
const DEFAULT_QUERY_SPEED_M_PER_S: f32 = 20.0;
const DEFAULT_DAMPING_RATE_PER_S: f32 = 6.0;

/**
 * Command-line scenario selection argument enumeration.
 * 
 * Defines the available simulation scenarios that can be run:
 * - Rose: Runs the synthetic rose-labeled fixture
 * - Parrot: Runs the synthetic parrot-labeled fixture
 * - Both: Runs both fixtures independently and concurrently
 */
#[derive(Copy, Clone, Debug, Serialize, ValueEnum)]
enum ScenarioArg {
    Rose,   // Rose-labeled software fixture
    Parrot, // Parrot-labeled software fixture
    Both,   // Both fixtures concurrently
}

/**
 * Command-line interface configuration structure.
 * 
 * Defines all command-line arguments for the WavePSI software simulation.
 * Uses clap derive macros for automatic argument parsing and help generation.
 */
#[derive(Parser, Debug)]
// Keep the historical binary name so existing launch scripts continue to work.
#[command(name = "conscious-wave-sim")]
#[command(about = "WavePSI query-and-readout simulation streaming JSONL frames")]
struct Cli {
    /// Fixture to simulate: rose, parrot, or both independently and concurrently
    #[arg(short, long, value_enum, default_value_t = ScenarioArg::Both)]
    scenario: ScenarioArg,

    /// Output JSONL file path for streaming simulation frames
    #[arg(short, long, default_value = "../data/stream.jsonl")]
    output: String,

    /// Configuration JSON file path containing scenario definitions and priors
    #[arg(long, default_value = "../scenario.data.001.json")]
    config: String,

    /// Time step in seconds for simulation integration
    #[arg(long, default_value_t = 1.0)]
    dt: f32,

    /// Base time-to-live in milliseconds for wave propagation
    #[arg(long, default_value_t = 3_000.0)]
    ttl_ms: f32,

    /// Random seed for reproducible simulation results
    #[arg(long, default_value_t = 42u64)]
    seed: u64,
}

/**
 * Synthetic modality enumeration for software clusters.
 * 
 * Groups software clusters by fixture-facing labels. These enum values are
 * not measurements or anatomical population identities.
 */
#[derive(Copy, Clone, Debug, Serialize, Eq, PartialEq, Hash)]
#[serde(rename_all = "UPPERCASE")] // Serialize as uppercase strings
enum Modality {
    V, // Visual modality - processing visual features like color, shape
    A, // Auditory modality - processing sound features like pitch, rhythm
    O, // Olfactory modality - processing smell features like scent molecules
    S, // Semantic modality - processing conceptual/linguistic features
    E, // Emotional modality - processing affective/emotional features
}

/**
 * Software cluster representing a specialized processing unit in the simulation.
 * 
 * Each cluster specializes in processing specific features within a sensory modality.
 * Clusters are connected in a network and respond to propagating waves based on
 * pattern matching against their prototype basis vectors.
 */
#[derive(Clone, Debug)]
struct Cluster {
    id: String, // Unique identifier for the cluster
    label: String, // Human-readable label for visualization
    modality: Modality, // Sensory modality this cluster processes
    
    // 2D layout coordinates for visualization (in pixels)
    x: f32, // X coordinate in visualization space
    y: f32, // Y coordinate in visualization space
    
    // 3D location coordinates for query-drive timing, explicitly in centimetres.
    loc3: [f32; 3], // [x, y, z] in cm; reach_time converts to metres
    
    // Prototype basis vectors for pattern matching (each cluster has multiple basis vectors)
    prototype_basis: [Vec<f32>; BASIS_PER_CLUSTER], // Basis vectors defining cluster's feature space
    
    // Dynamic state variables that change during simulation
    saturation: f32, // Dimensionless history state; lower-bounded but not biologically calibrated
    gate: f32, // Current gating value (0-1) controlling response strength
    amplification_base: f32, // Base amplification factor before recurrent effects
    amplification: f32, // Current amplification including recurrent inputs
    accumulated_response: f32, // Total accumulated response over time
    current_response: f32, // Current instantaneous response value
    flagged: bool, // Whether cluster has exceeded threshold and is "active"
    threshold: f32, // Response threshold for flagging activation
    
    // Network connectivity information
    neighbor_indices: Vec<usize>, // Indices of connected neighbor clusters
    neighbor_weights: Vec<f32>, // Connection weights to neighbor clusters
    
    // Response history for implementing crude temporal delays
    response_history: VecDeque<f32>, // Recent response values for delay effects
}

/**
 * Propagating query-drive structure used by the software model.
 * 
 * Query drive propagates through the software network carrying patterns that
 * influence clusters through pattern matching. This is an abstract runtime
 * signal, not a measured neural, glial, electromagnetic, or conscious state.
 */
#[derive(Clone, Debug)]
struct Wave {
    query: Vec<f32>, // Query pattern vector that clusters match against
    origin3: [f32; 3], // 3D origin point for wave propagation timing
    velocity_m_per_s: f32, // Query-drive speed in m/s; coordinates are converted from cm
    damping_rate_per_s: f32, // Monotone exponential rate in s^-1, not an oscillation frequency
    t: f32, // Current simulation time in seconds
    t_max: f32, // Maximum lifetime before wave termination
    t_eff: Option<f32>, // Effective termination time (set when wave ends)
    evidence: f32, // Accumulated model-response evidence; not evidence of consciousness
    prev_evidence: f32, // Previous evidence value for computing derivatives
    flagged: Vec<usize>, // Indices of clusters that have been activated by this wave
}

/**
 * Software-network structure containing all clusters and their connections.
 * 
 * The network represents the complete software model. Its clusters and links
 * are not asserted to be literal anatomical units or connections.
 */
#[derive(Clone, Debug)]
struct Network {
    clusters: Vec<Cluster>, // All software clusters in the network
}

/**
 * Output structure for individual cluster data in each simulation frame.
 * 
 * This structure represents the serialized state of a single cluster
 * for streaming to visualization tools or analysis software.
 */

/**
 * Complete simulation frame output structure for streaming.
 * 
 * Contains the current software state at one modeled time, including aggregate
 * diagnostics and individual cluster states.
 */
use crate::sim::{run_orchestrated_scenario};

/**
 * Structured log event emitted alongside frames for UI log rendering.
 */
// LogEvent is defined in viz.rs

/**
 * Overwatch aggregation payload for merge/collective events across waves.
 */
// OverwatchOut is defined in viz.rs

/**
 * Scenario definition structure for configuring simulation scenarios.
 * 
 * Defines the parameters for a specific query-response scenario,
 * including which clusters should be dominant and how waves should propagate.
 */
#[derive(Clone)]
struct ScenarioDef {
    name: String, // Human-readable scenario name
    // Labels of clusters expected to be highly matching for this scenario
    dominant_clusters: Vec<String>,
    // Wave origin point (approximate primary sensory area coordinates)
    origin3: [f32; 3],
    // Optional timed stimulus schedule for stepped input injections
    stim_schedule: Vec<StimulusStep>,
    // If true, skip early termination and run full TTL duration
    force_full_ttl: bool,
}

/**
 * Stimulus injection step for timed input to the simulation.
 * 
 * Defines a single stimulus injection event that occurs at a specific time,
 * providing input to specific clusters or modalities.
 */
#[derive(Clone, Deserialize, Default)]
struct StimulusStep {
    #[serde(default)]
    t: f32, // Time in seconds when this stimulus should be applied
    #[serde(default)]
    clusters: HashMap<String, f32>, // Cluster-specific stimulus values by cluster ID
    #[serde(default)]
    modalities: HashMap<String, f32>, // Modality-specific stimulus values (keys: "V","A","O","S","E")
}

// Configuration structures for loading scenarios and priors from JSON files

/**
 * Context priors configuration for scenario-specific bias weights.
 * 
 * Contains weights that bias clusters toward certain activation patterns
 * based on contextual information.
 */
#[derive(Deserialize, Default)]
struct ContextPriorsCfg {
    #[serde(default)]
    weights: HashMap<String, f32>, // Cluster ID -> bias weight mapping
}

/**
 * Scenario configuration structure for JSON deserialization.
 * 
 * Mirrors ScenarioDef but includes additional fields for subject priors
 * and context priors that are processed during configuration loading.
 */
#[derive(Deserialize)]
struct ScenarioCfg {
    name: String, // Scenario name
    origin3: [f32; 3], // Wave origin coordinates
    dominant_clusters: Vec<String>, // Expected dominant cluster labels
    #[serde(default)]
    subject_priors: HashMap<String, f32>, // Subject-specific bias weights
    #[serde(default)]
    context_priors: ContextPriorsCfg, // Context-specific bias weights
    #[serde(default)]
    stimulus_schedule: Vec<StimulusStep>, // Timed stimulus injections
    #[serde(default)]
    force_full_ttl: bool, // Whether to force full TTL duration
}

/**
 * Root configuration structure for JSON configuration files.
 * 
 * Contains all scenario definitions and serves as the top-level
 * structure for configuration file parsing.
 */
#[derive(Deserialize)]
struct ConfigRoot {
    #[serde(default)]
    scenarios: Vec<ScenarioCfg>, // List of all scenario configurations
}

/**
 * Logistic helper for the software participation gate.
 * 
 * Maps input values to the range [0, 1] using the standard sigmoid function.
 * Used for computing cluster gating values based on local amplitude and saturation.
 * 
 * @param x Input value to apply sigmoid to
 * @return Sigmoid output in range [0, 1]
 */
fn sigmoid(x: f32) -> f32 { 
    1.0 / (1.0 + (-x).exp()) // Standard sigmoid: maps any real number to (0,1)
}

/**
 * Computes the L2 (Euclidean) norm of a vector.
 * 
 * Calculates the square root of the sum of squared elements,
 * representing the magnitude of the vector.
 * 
 * @param v Vector to compute norm for
 * @return L2 norm of the vector
 */
fn l2_norm(v: &[f32]) -> f32 { 
    (v.iter().map(|x| x * x).sum::<f32>()).sqrt() // Euclidean norm: sqrt(sum of squares)
}

/**
 * Computes the dot product of two vectors.
 * 
 * Calculates the sum of element-wise products of two vectors.
 * Used for pattern matching between query vectors and cluster basis vectors.
 * 
 * @param a First vector
 * @param b Second vector
 * @return Dot product of the two vectors
 */
fn dot(a: &[f32], b: &[f32]) -> f32 { 
    a.iter().zip(b).map(|(x, y)| x * y).sum() // Dot product: sum of element-wise products
}

/**
 * Normalizes a vector to unit length.
 * 
 * Divides each element by the vector's L2 norm to create a unit vector.
 * Handles zero-length vectors by leaving them unchanged.
 * 
 * @param v Vector to normalize (consumed and returned)
 * @return Normalized unit vector
 */
fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let n = l2_norm(&v); // Compute current L2 norm
    if n > 1e-6 { // Avoid division by zero for very small norms
        for x in &mut v { *x /= n; } // Scale each element by norm to get unit vector
    }
    v // Return normalized vector (unchanged if norm was too small)
}

/**
 * Generates a normalized random vector with deterministic seed.
 * 
 * Creates a random vector of specified length using a seeded random number generator,
 * then normalizes it to unit length. Ensures reproducible results for the same seed.
 * 
 * @param seed Random seed for deterministic generation
 * @param len Length of the vector to generate
 * @return Normalized random vector
 */
fn seeded_vec(seed: u64, len: usize) -> Vec<f32> {
    let mut rng = SmallRng::seed_from_u64(seed); // Create seeded RNG for reproducibility
    let mut v = vec![0.0; len]; // Initialize vector with zeros
    for i in 0..len { v[i] = rng.gen_range(-1.0..1.0); } // Fill with random values in [-1,1]
    normalize(v) // Return normalized random vector
}

/**
 * Generates a deterministic seed from a label string.
 * 
 * Uses the FNV-1a hash algorithm to convert a string label into a
 * deterministic 64-bit seed. Ensures consistent cluster initialization
 * for the same label across different runs.
 * 
 * @param label String label to hash
 * @return Deterministic 64-bit hash seed
 */
fn label_seed(label: &str) -> u64 {
    // FNV-1a hash algorithm for deterministic string hashing
    let mut h: u64 = 1469598103934665603; // FNV offset basis (magic constant)
    for b in label.bytes() { 
        h = h ^ (b as u64); // XOR with byte value
        h = h.wrapping_mul(1099511628211); // Multiply by FNV prime (prevents overflow)
    }
    h // Return hash as deterministic seed
}

/**
 * Creates a new software cluster with specified parameters.
 * 
 * Initializes a cluster with deterministic basis vectors generated from the label,
 * and sets up initial state values for simulation. The cluster starts with zero
 * activation and empty neighbor connections.
 * 
 * @param label Human-readable label for the cluster
 * @param modality Sensory modality this cluster processes
 * @param x X coordinate for 2D visualization
 * @param y Y coordinate for 2D visualization
 * @param loc3 3D coordinates for wave propagation timing
 * @return Newly initialized cluster
 */
fn make_cluster(label: &str, modality: Modality, x: f32, y: f32, loc3: [f32; 3]) -> Cluster {
    let id = label.to_string(); // Use label as unique identifier
    let s = label_seed(label); // Generate deterministic seed from label
    let mut basis: [Vec<f32>; BASIS_PER_CLUSTER] = [vec![], vec![], vec![]]; // Initialize basis array
    
    // Generate basis vectors with different seeds for each basis
    for i in 0..BASIS_PER_CLUSTER {
        basis[i] = seeded_vec(s + i as u64 * 9973, DIM); // Use offset seed for each basis (9973 is prime)
    }
    
    Cluster {
        id, // Cluster identifier
        label: label.to_string(), // Human-readable name
        modality, // Sensory modality type
        x, // 2D visualization X coordinate
        y, // 2D visualization Y coordinate
        loc3, // 3D coordinates for wave timing
        prototype_basis: basis, // Pattern matching basis vectors
        saturation: 0.0, // Start with no saturation
        gate: 0.0, // Start with closed gate
        amplification_base: 1.0, // Base amplification factor
        amplification: 1.0, // Current amplification (starts at base)
        accumulated_response: 0.0, // No accumulated response initially
        current_response: 0.0, // No current response initially
        flagged: false, // Not flagged initially
        threshold: 0.35, // Local threshold for flagging activation
        neighbor_indices: vec![], // No neighbors initially
        neighbor_weights: vec![], // No connection weights initially
        response_history: VecDeque::with_capacity(64), // Pre-allocate history buffer
    }
}

/**
 * Builds the complete software network with predefined clusters and connections.
 * 
 * Creates a network of labeled software clusters grouped in 2D layout bands.
 * Establishes hand-authored connections for query-drive and matching fixtures.
 * 
 * @return Complete software network with clusters and connections
 */
fn build_network() -> Network {
    // Define 2D layout bands by modality for visualization
    let band_x: HashMap<Modality, f32> = HashMap::from([
        (Modality::V, 140.0), // Visual clusters at X=140
        (Modality::A, 360.0), // Auditory clusters at X=360
        (Modality::O, 580.0), // Olfactory clusters at X=580
        (Modality::S, 800.0), // Semantic clusters at X=800
        (Modality::E, 1020.0), // Emotional clusters at X=1020
    ]);
    
    // Y-coordinate counters for each modality (incremented as clusters are added)
    let mut y_counters: HashMap<Modality, f32> = HashMap::from([
        (Modality::V, 60.0), // Start visual clusters at Y=60
        (Modality::A, 60.0), // Start auditory clusters at Y=60
        (Modality::O, 60.0), // Start olfactory clusters at Y=60
        (Modality::S, 60.0), // Start semantic clusters at Y=60
        (Modality::E, 60.0), // Start emotional clusters at Y=60
    ]);

    let mut clusters: Vec<Cluster> = vec![]; // Initialize cluster collection
    
    // Helper closure to add clusters with automatic positioning
    let mut add = |label: &str, m: Modality| {
        let x = *band_x.get(&m).unwrap(); // Get X coordinate for modality
        let y = y_counters.get_mut(&m).unwrap(); // Get mutable Y counter
        let cy = *y; // Copy current Y value
        *y += 70.0; // Increment Y counter for next cluster
        let loc3 = [x / 100.0, cy / 100.0, 0.0]; // Convert to 3D coordinates (scale down)
        clusters.push(make_cluster(label, m, x, cy, loc3)); // Create and add cluster
    };

    // Create visual clusters for rose and parrot features
    add("V_Red", Modality::V); // Red color feature (rose petals, parrot beak)
    add("V_PetalShape", Modality::V); // Petal shape feature (rose-specific)
    add("V_GreenStem", Modality::V); // Green stem feature (rose-specific)
    add("V_BirdShape", Modality::V); // Bird shape feature (parrot-specific)
    add("V_GreenFeathers", Modality::V); // Green feathers feature (parrot-specific)
    add("V_RedBeak", Modality::V); // Red beak feature (parrot-specific)

    // Create auditory clusters for sound features
    add("A_ParrotCall", Modality::A); // Parrot vocalization feature
    add("A_AmbientGarden", Modality::A); // Garden ambient sounds

    // Create olfactory clusters for smell features
    add("O_RoseScent", Modality::O); // Rose fragrance feature
    add("O_EarthyGarden", Modality::O); // Garden soil/earth scent

    // Create semantic clusters for conceptual features
    add("S_Rose", Modality::S); // Rose concept
    add("S_Flower", Modality::S); // Flower concept (broader than rose)
    add("S_Parrot", Modality::S); // Parrot concept
    add("S_Bird", Modality::S); // Bird concept (broader than parrot)
    add("S_Tropical", Modality::S); // Tropical concept (parrot habitat)
    add("S_Garden", Modality::S); // Garden concept (shared environment)

    // Create emotional clusters for affective features
    add("E_Pleasant", Modality::E); // Pleasant emotion (rose association)
    add("E_Curious", Modality::E); // Curious emotion (parrot association)

    // Build network connectivity: create mapping from cluster IDs to indices
    let id_to_idx: HashMap<String, usize> = clusters
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.clone(), i)) // Map cluster ID to its index
        .collect();

    // Helper closure to create bidirectional connections between clusters
    let mut connect = |a: &str, b: &str, w: f32| {
        if let (Some(&ia), Some(&ib)) = (id_to_idx.get(a), id_to_idx.get(b)) {
            // Add bidirectional connection with specified weight
            clusters[ia].neighbor_indices.push(ib);
            clusters[ia].neighbor_weights.push(w);
            clusters[ib].neighbor_indices.push(ia);
            clusters[ib].neighbor_weights.push(w);
        }
    };

    // Create within-modality visual associations
    connect("V_Red", "V_PetalShape", 0.6); // Red color connects to petal shape (rose) with weight 0.6
    connect("V_Red", "V_GreenStem", 0.4); // Red color connects to green stem (rose) with weight 0.4
    connect("V_BirdShape", "V_GreenFeathers", 0.6); // Bird shape connects to green feathers (parrot) with weight 0.6
    connect("V_BirdShape", "V_RedBeak", 0.5); // Bird shape connects to red beak (parrot) with weight 0.5

    // Create cross-modal olfactory-visual links (rose/garden associations)
    connect("O_RoseScent", "V_PetalShape", 0.5); // Rose scent connects to petal shape with weight 0.5
    connect("O_EarthyGarden", "V_GreenStem", 0.4); // Earthy scent connects to green stem with weight 0.4

    // Create cross-modal auditory-visual links (parrot associations)
    connect("A_ParrotCall", "V_BirdShape", 0.6); // Parrot call connects to bird shape with weight 0.6
    connect("A_ParrotCall", "V_GreenFeathers", 0.4); // Parrot call connects to green feathers with weight 0.4

    // Create semantic hub connections for rose-related clusters
    for v in ["V_Red", "V_PetalShape", "V_GreenStem"] { // For each rose-related visual cluster
        connect(v, "S_Rose", 0.6); // Connect to rose concept with weight 0.6
        connect(v, "S_Flower", 0.5); // Connect to flower concept with weight 0.5
        connect(v, "S_Garden", 0.3); // Connect to garden concept with weight 0.3
    }
    
    // Create semantic hub connections for parrot-related clusters
    for v in ["V_BirdShape", "V_GreenFeathers", "V_RedBeak"] { // For each parrot-related visual cluster
        connect(v, "S_Parrot", 0.6); // Connect to parrot concept with weight 0.6
        connect(v, "S_Bird", 0.5); // Connect to bird concept with weight 0.5
        connect(v, "S_Tropical", 0.3); // Connect to tropical concept with weight 0.3
    }
    
    // Additional semantic connections
    connect("A_ParrotCall", "S_Parrot", 0.6); // Parrot call connects to parrot concept with weight 0.6
    connect("O_RoseScent", "S_Rose", 0.6); // Rose scent connects to rose concept with weight 0.6

    // Create emotional associations
    for n in ["S_Rose", "S_Flower", "S_Garden"] { // For each rose-related semantic concept
        connect(n, "E_Pleasant", 0.5); // Connect to pleasant emotion with weight 0.5
    }
    for n in ["S_Parrot", "S_Bird", "S_Tropical"] { // For each parrot-related semantic concept
        connect(n, "E_Curious", 0.5); // Connect to curious emotion with weight 0.5
    }

    // Initialize response history buffers with zeros for all clusters
    for c in &mut clusters { // For each cluster in the network
        for _ in 0..8 { c.response_history.push_back(0.0); } // Pre-fill history buffer with 8 zeros
    }

    Network { clusters } // Return complete network with all clusters and connections
}

// Built-in scenario fallback definitions are provided later in this file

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
fn build_query_for_scenario(net: &Network, scen: &ScenarioDef) -> Vec<f32> {
    // Create mapping from cluster IDs to indices for efficient lookup
    let id_to_idx: HashMap<String, usize> = net // Create ID-to-index lookup table
        .clusters // Access clusters vector
        .iter() // Iterate over clusters
        .enumerate() // Get (index, cluster) pairs
        .map(|(i, c)| (c.id.clone(), i)) // Map cluster ID to its index
        .collect(); // Collect into HashMap
    
    let mut q = vec![0.0; DIM]; // Initialize query vector with zeros
    
    // Sum the first basis vector from each dominant cluster
    for label in &scen.dominant_clusters { // For each dominant cluster label
        if let Some(&idx) = id_to_idx.get(label) { // If cluster exists in network
            let v = &net.clusters[idx].prototype_basis[0]; // Get first basis vector
            for d in 0..DIM { q[d] += v[d]; } // Add basis vector elements to query
        }
    }
    
    normalize(q) // Return normalized query vector
}

/**
 * Converts a modality enum to its string representation.
 * 
 * @param m Modality to convert
 * @return String representation of the modality
 */
fn modality_to_str(m: Modality) -> &'static str {
    match m {
        Modality::V => "V", // Visual
        Modality::A => "A", // Auditory
        Modality::O => "O", // Olfactory
        Modality::S => "S", // Semantic
        Modality::E => "E", // Emotional
    }
}

/**
 * Calculates the time for a wave to reach a cluster from its origin.
 * 
 * Computes the Euclidean distance between origin and target coordinates in
 * centimetres, converts that distance to metres, and divides by speed in m/s.
 * 
 * @param origin3_cm 3D coordinates of query origin in centimetres
 * @param loc3_cm 3D coordinates of target cluster in centimetres
 * @param velocity_m_per_s Query-drive speed in metres per second
 * @return Time in seconds for wave to reach target
 */
fn reach_time(origin3_cm: [f32; 3], loc3_cm: [f32; 3], velocity_m_per_s: f32) -> f32 {
    if !velocity_m_per_s.is_finite()
        || velocity_m_per_s <= 0.0
        || origin3_cm.iter().chain(loc3_cm.iter()).any(|value| !value.is_finite())
    {
        return f32::INFINITY;
    }

    let dx_cm = origin3_cm[0] - loc3_cm[0];
    let dy_cm = origin3_cm[1] - loc3_cm[1];
    let dz_cm = origin3_cm[2] - loc3_cm[2];
    let distance_cm = (dx_cm * dx_cm + dy_cm * dy_cm + dz_cm * dz_cm).sqrt();
    let distance_m = distance_cm * CENTIMETRES_TO_METRES;
    distance_m / velocity_m_per_s
}

/**
 * Returns the causal base query drive for one location.
 *
 * The explicit branches avoid the indeterminate `0 * exp(+infinity)` form
 * that an indicator-only closed form can produce for unreachable locations.
 * Invalid parameters and infinite reach times are treated as no base arrival.
 * Focus and scheduled stimuli are separate source paths.
 */
fn base_query_drive(
    time_s: f32,
    reach_time_s: f32,
    initial_drive: f32,
    damping_rate_per_s: f32,
) -> f32 {
    if !time_s.is_finite()
        || !reach_time_s.is_finite()
        || !initial_drive.is_finite()
        || !damping_rate_per_s.is_finite()
        || damping_rate_per_s < 0.0
        || time_s < reach_time_s
    {
        return 0.0;
    }

    initial_drive * (-(time_s - reach_time_s) * damping_rate_per_s).exp()
}

/**
 * Computes squared projection match between query vector and cluster basis vectors.
 * 
 * Calculates the sum of squared projections of the query vector onto each
 * basis vector of a cluster. This represents how well the query pattern
 * matches the cluster's feature space.
 * 
 * @param q Query vector to match against
 * @param basis Array of basis vectors defining cluster feature space
 * @return Sum of squared projections (match score)
 */
fn squared_projection_match(q: &[f32], basis: &[Vec<f32>]) -> f32 {
    let mut s = 0.0f32; // Initialize sum
    for mu in basis { // For each basis vector
        let denom = l2_norm(mu) + 1e-6; // Add small epsilon to avoid division by zero
        let proj = dot(q, mu) / denom; // Project query onto basis vector
        s += proj * proj; // Add squared projection to sum
    }
    s // Return total squared projection score
}

/**
 * Writes a simulation frame to the output stream as JSONL.
 * 
 * Serializes the frame to JSON and writes it as a single line to the output file,
 * followed by a newline. Flushes the buffer to ensure immediate visibility
 * for streaming applications.
 * 
 * @param writer Buffered writer for the output file
 * @param frame Frame data to write
 * @return Result indicating success or failure
 */
// JSONL writer is implemented in viz.rs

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
 * @return Tuple of (final_frame_index, updated_priors_for_next_scenario)
 */
// Overwatch termination message (sent once per wave when it collapses)
// OverwatchMsg is implemented in overwatch.rs

/**
 * Provides built-in scenario definitions as fallback when no config file is available.
 * 
 * Returns predefined synthetic rose- and parrot-labeled fixtures, each with
 * dominant cluster labels and a query-drive origin coordinate.
 * 
 * @return Vector of built-in scenario definitions
 */
fn scenario_defs() -> Vec<ScenarioDef> {
    vec![
        // Rose-labeled software fixture
        ScenarioDef {
            name: "rose".to_string(), // Scenario identifier
            dominant_clusters: vec![
                "V_Red".to_string(), // Red color feature
                "V_PetalShape".to_string(), // Petal shape feature
                "V_GreenStem".to_string(), // Green stem feature
                "O_RoseScent".to_string(), // Rose fragrance
                "S_Rose".to_string(), // Rose concept
                "S_Flower".to_string(), // Flower concept
                "E_Pleasant".to_string(), // Pleasant emotion
            ],
            origin3: [1.4, 0.6, 0.0], // Wave origin coordinates
            stim_schedule: Vec::new(), // No timed stimuli
            force_full_ttl: false, // Allow early termination
        },
        // Parrot-labeled software fixture
        ScenarioDef {
            name: "parrot".to_string(), // Scenario identifier
            dominant_clusters: vec![
                "V_BirdShape".to_string(), // Bird shape feature
                "V_GreenFeathers".to_string(), // Green feathers feature
                "V_RedBeak".to_string(), // Red beak feature
                "A_ParrotCall".to_string(), // Parrot vocalization
                "S_Parrot".to_string(), // Parrot concept
                "S_Bird".to_string(), // Bird concept
                "E_Curious".to_string(), // Curious emotion
            ],
            origin3: [1.4, 0.6, 0.0], // Wave origin coordinates
            stim_schedule: Vec::new(), // No timed stimuli
            force_full_ttl: false, // Allow early termination
        },
    ]
}

/**
 * Loads scenario configurations and priors from a JSON configuration file.
 * 
 * Parses a JSON file containing scenario definitions, subject priors, and context priors.
 * Returns scenario definitions and a mapping of scenario names to their prior weights.
 * 
 * @param path Path to the JSON configuration file
 * @return Option containing tuple of (scenarios, priors_by_name) or None if loading fails
 */
fn load_config(path: &str) -> Option<(Vec<ScenarioDef>, HashMap<String, HashMap<String, f32>>)> {
    let text = read_to_string(path).ok()?; // Read file content, return None if fails
    let root: ConfigRoot = serde_json::from_str(&text).ok()?; // Parse JSON, return None if fails
    if root.scenarios.is_empty() { return None; } // Require at least one scenario
    
    let mut scen_defs: Vec<ScenarioDef> = Vec::new(); // Initialize scenario collection
    let mut priors_by_name: HashMap<String, HashMap<String, f32>> = HashMap::new(); // Initialize priors map
    
    // Process each scenario from the configuration
    for sc in root.scenarios.into_iter() {
        let name = sc.name; // Extract scenario name
        let origin3 = sc.origin3; // Extract wave origin coordinates
        let dominant_clusters = sc.dominant_clusters; // Extract dominant cluster labels
        let stim_schedule = sc.stimulus_schedule; // Extract stimulus schedule
        let force_full_ttl = sc.force_full_ttl; // Extract TTL forcing flag
        
        // Merge subject priors with context priors
        let mut pri: HashMap<String, f32> = sc.subject_priors; // Start with subject priors
        for (k, v) in sc.context_priors.weights.into_iter() { // Add context priors
            let e = pri.entry(k).or_insert(0.0); // Get or create entry
            *e += v; // Add context weight
        }
        priors_by_name.insert(name.clone(), pri); // Store priors for this scenario
        
        // Create scenario definition
        scen_defs.push(ScenarioDef { 
            name, 
            dominant_clusters, 
            origin3, 
            stim_schedule, 
            force_full_ttl 
        });
    }
    
    Some((scen_defs, priors_by_name)) // Return loaded data
}

/**
 * Main entry point for the WavePSI software simulation.
 * 
 * Parses command-line arguments, sets up the software network, loads fixtures,
 * and runs either one fixture or two independent concurrent fixtures. Handles
 * output streaming; current dual execution has no context carryover.
 * 
 * @return Result indicating success or failure
 */
fn main() -> Result<()> {
    let cli = Cli::parse(); // Parse command-line arguments using clap

    // Ensure output directory exists and create output file
    let out_path = PathBuf::from(&cli.output); // Convert output path to PathBuf for cross-platform handling
    if let Some(parent) = out_path.parent() { create_dir_all(parent)?; } // Create parent directories if they don't exist
    let file = File::create(&out_path)?; // Create output file for streaming simulation data
    let writer = Arc::new(Mutex::new(BufWriter::new(file))); // Shared buffered writer for thread-safe output

    // Build software network and load scenarios
    let mut net = build_network(); // Create network with clusters and connections
    let (scenarios, priors_by_name) = match load_config(&cli.config) { // Try to load config file
        Some((s, p)) => (s, p), // Use loaded scenarios and priors from JSON file
        None => (scenario_defs(), HashMap::new()), // Fall back to built-in scenarios if config fails
    };

    // Helper function to find scenarios by name (case-insensitive)
    let find_by_name = |nm: &str| scenarios.iter().find(|s| s.name.eq_ignore_ascii_case(nm)); // Closure for scenario lookup
    let mut run_list: Vec<&ScenarioDef> = Vec::new(); // Initialize scenario list for execution
    
    // Select scenarios to run based on command-line argument
    match cli.scenario { // Match on scenario argument
        ScenarioArg::Rose => { // Single rose scenario
            if let Some(s) = find_by_name("rose") { run_list.push(s); } // Find rose scenario by name
            else if let Some(s) = scenarios.get(0) { run_list.push(s); } // Fall back to first scenario if rose not found
        }
        ScenarioArg::Parrot => { // Single parrot scenario
            if let Some(s) = find_by_name("parrot") { run_list.push(s); } // Find parrot scenario by name
            else if let Some(s) = scenarios.get(0) { run_list.push(s); } // Fall back to first scenario if parrot not found
        }
        ScenarioArg::Both => { // Both scenarios in sequence
            if let Some(s) = find_by_name("rose") { run_list.push(s); } // Add rose scenario to run list
            else if let Some(s) = scenarios.get(0) { run_list.push(s); } // Fall back to first scenario if rose not found
            if let Some(s) = find_by_name("parrot") { run_list.push(s); } // Add parrot scenario to run list
            else if scenarios.len() > 1 { run_list.push(&scenarios[1]); } // Fall back to second scenario if parrot not found
        }
    };

    // Overwatch thread to detect near-simultaneous terminations (merge events)
    let (term_tx, term_rx) = mpsc::channel::<OverwatchMsg>(); // Create channel for termination messages
    let writer_for_overwatch = writer.clone(); // Clone writer for overwatch thread
    let overwatch_handle = thread::spawn(move || { // Spawn overwatch thread
        crate::overwatch::run_overwatch(term_rx, writer_for_overwatch); // Run overwatch aggregation loop
    });

    // Run scenarios (spawn threads for independence if Both selected)
    match cli.scenario { // Match on scenario argument
        ScenarioArg::Both => { // Both scenarios mode - run in parallel threads
            let mut handles = Vec::new(); // Vector to store thread handles
            for (i, scen) in run_list.into_iter().enumerate() { // Iterate through scenarios to run
                // Prepare scenario-specific priors (no cross-wave carryover for independence)
                let mut merged_priors: HashMap<String, f32> = HashMap::new(); // Initialize priors map
                if let Some(bias) = priors_by_name.get(&scen.name) { // If priors exist for this scenario
                    merged_priors = bias.clone(); // Clone priors for this scenario
                }
                let writer_clone = writer.clone(); // Clone writer for this thread
                let tx_clone = term_tx.clone(); // Clone termination channel sender
                let dt = cli.dt; // Copy time step parameter
                let ttl = cli.ttl_ms; // Copy time-to-live parameter
                let seed = cli.seed + i as u64 * 1337; // Generate unique seed for this scenario
                let wave_id = format!("{}-{}", scen.name, i); // Create unique wave identifier
                let scen_ref = scen.clone(); // Clone scenario for thread
                handles.push(thread::spawn(move || { // Spawn thread for this scenario
                    let mut local_net = build_network(); // Create local network copy
                    let _ = run_orchestrated_scenario( // Run orchestrated simulation
                        &mut local_net, // Local network reference
                        &scen_ref, // Scenario reference
                        &merged_priors, // Priors reference
                        dt, // Time step
                        ttl, // Time-to-live
                        seed, // Random seed
                        &writer_clone, // Writer reference
                        0, // Starting frame index
                        &wave_id, // Wave identifier
                        Some(&tx_clone), // Termination channel
                    );
                }));
            }
            for h in handles { let _ = h.join(); } // Wait for all threads to complete
            drop(term_tx); // Close channel to stop overwatch
            let _ = overwatch_handle.join(); // Wait for overwatch thread to finish
        }
        _ => { // Single-scenario mode
            // One fixture runs within this thread
            let scen = run_list[0]; // Get first (and only) scenario
            let mut merged_priors: HashMap<String, f32> = HashMap::new(); // Initialize priors map
            if let Some(bias) = priors_by_name.get(&scen.name) { merged_priors = bias.clone(); } // Load priors if available
            let mut local_net = build_network(); // Create local network copy
            let wave_id = format!("{}-{}", scen.name, 0); // Create wave identifier
            let _ = run_orchestrated_scenario( // Run orchestrated simulation
                &mut local_net, // Local network reference
                scen, // Scenario reference
                &merged_priors, // Priors reference
                cli.dt, // Time step from CLI
                cli.ttl_ms, // Time-to-live from CLI
                cli.seed, // Random seed from CLI
                &writer, // Writer reference
                0, // Starting frame index
                &wave_id, // Wave identifier
                Some(&term_tx), // Termination channel
            );
            drop(term_tx); // Close channel to stop overwatch
            let _ = overwatch_handle.join(); // Wait for overwatch thread to finish
        }
    }

    Ok(()) // Return success
}

#[cfg(test)]
mod tests {
    use super::{base_query_drive, reach_time};

    #[test]
    fn reach_time_converts_centimetres_to_metres() {
        let arrival_s = reach_time([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], 20.0);
        assert!((arrival_s - 0.05).abs() < 1.0e-6);
    }

    #[test]
    fn invalid_speed_has_no_finite_arrival() {
        assert!(reach_time([0.0; 3], [1.0, 0.0, 0.0], 0.0).is_infinite());
        assert!(reach_time([0.0; 3], [1.0, 0.0, 0.0], -1.0).is_infinite());
    }

    #[test]
    fn base_drive_is_zero_before_arrival_and_at_unreachable_locations() {
        assert_eq!(base_query_drive(0.49, 0.5, 1.0, 6.0), 0.0);
        assert_eq!(base_query_drive(1.0, f32::INFINITY, 1.0, 6.0), 0.0);
    }

    #[test]
    fn base_drive_is_right_continuous_and_decays_after_arrival() {
        let at_arrival = base_query_drive(0.5, 0.5, 1.0, 6.0);
        let later = base_query_drive(0.6, 0.5, 1.0, 6.0);
        assert_eq!(at_arrival, 1.0);
        assert!(later > 0.0 && later < at_arrival);
        assert!((later - (-0.6f32).exp()).abs() < 1.0e-6);
    }
}
