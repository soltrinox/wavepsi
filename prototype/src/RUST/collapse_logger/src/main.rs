//! Collapse Logger - Field and Label Stream Logger
//!
//! This application subscribes to field state and label message streams,
//! combines them, and logs the combined data to a JSONL file for later replay/analysis.

use anyhow::Context as _; // Error context utilities
use clap::Parser; // Command-line argument parsing
use qualia_core::{FieldState, LabelMessage}; // Field state and label message types
use serde::Serialize; // Serialization for JSON output
use std::fs::{create_dir_all, File}; // File system operations
use std::io::{BufWriter, Write}; // Buffered writing
use std::time::Instant; // Time measurement

/// Command-line arguments structure for collapse_logger application.
///
/// Defines network addresses for field and label streams, and output directory.
#[derive(Parser, Debug)]
#[command(name = "collapse_logger", about = "Logs field + label streams for replay")]
struct Args {
    /// ZeroMQ SUB address for field stream (from sensory_cortex).
    /// Format: "tcp://host:port" or "ipc://path"
    #[arg(long, default_value = "tcp://127.0.0.1:5555")]
    field_addr: String,

    /// ZeroMQ SUB address for label stream (from cognitive_labeler).
    /// Format: "tcp://host:port" or "ipc://path"
    #[arg(long, default_value = "tcp://127.0.0.1:5556")]
    label_addr: String,

    /// Output directory for log files.
    /// Log file will be created as "{out_dir}/collapse_log.jsonl"
    #[arg(long, default_value = "logs")]
    out_dir: String,
}

/// Log record structure for JSONL output.
///
/// Combines field state information with cluster labels for each time step.
#[derive(Debug, Serialize)]
struct LogRecord<'a> {
    /// Wall-clock time in milliseconds since logger started
    wall_ms: u128,
    /// Simulation step number
    step: u64,
    /// Simulation time in seconds
    t_sec: f32,
    /// Number of active points (nodes with amplitude >= 0.02)
    active_points: u32,
    /// Top clusters (up to 8) from label message
    top_clusters: &'a [qualia_core::ClusterFeature],
}

/// Main entry point for the collapse logger.
///
/// Sets up ZeroMQ subscribers for field and label streams, creates log file,
/// and runs main loop that combines field and label data into log records.
///
/// # Returns
/// * `Ok(())` - Success (runs indefinitely until interrupted)
/// * `Err` - Error during initialization or runtime
fn main() -> anyhow::Result<()> {
    // Parse command-line arguments
    let args = Args::parse();

    // Create output directory if it doesn't exist
    create_dir_all(&args.out_dir).context("create log dir")?;
    // Construct log file path (remove trailing slash if present)
    let path = format!("{}/collapse_log.jsonl", args.out_dir.trim_end_matches('/'));
    // Create log file (overwrites if exists)
    let f = File::create(&path).with_context(|| format!("create {}", path))?;
    // Create buffered writer for efficient file I/O
    let mut w = BufWriter::new(f);

    // Initialize ZeroMQ context
    let ctx = zmq::Context::new();
    // Create SUB socket for field stream
    let sub_field = ctx.socket(zmq::SUB).context("create SUB field")?;
    // Connect to field publisher
    sub_field
        .connect(&args.field_addr)
        .with_context(|| format!("connect field SUB {}", args.field_addr))?;
    // Subscribe to "field" topic only
    sub_field
        .set_subscribe(b"field")
        .context("subscribe 'field'")?;

    // Create SUB socket for label stream
    let sub_label = ctx.socket(zmq::SUB).context("create SUB label")?;
    // Connect to label publisher
    sub_label
        .connect(&args.label_addr)
        .with_context(|| format!("connect label SUB {}", args.label_addr))?;
    // Subscribe to "label" topic only
    sub_label
        .set_subscribe(b"label")
        .context("subscribe 'label'")?;

    // Create poll items for both sockets (for non-blocking polling)
    let mut items = [
        sub_field.as_poll_item(zmq::POLLIN), // Field socket poll item
        sub_label.as_poll_item(zmq::POLLIN), // Label socket poll item
    ];

    // Record start time for wall-clock timing
    let start = Instant::now();
    // Keep last received label message (labels may arrive less frequently than fields)
    let mut last_labels: Option<LabelMessage> = None;

    // Print startup information
    eprintln!(
        "collapse_logger: logging to {} (field: {}, label: {})",
        path, args.field_addr, args.label_addr
    );

    // Main event loop (runs indefinitely)
    loop {
        // Poll both sockets with 100ms timeout (non-blocking)
        zmq::poll(&mut items, 100).context("poll")?;

        // Check if label socket has data
        if items[1].is_readable() {
            // Receive multipart message (topic + payload)
            let parts = sub_label.recv_multipart(0).context("recv label")?;
            // Validate message format (should be [topic, payload])
            if parts.len() == 2 {
                // Deserialize label message from msgpack
                if let Ok(msg) = rmp_serde::from_slice::<LabelMessage>(&parts[1]) {
                    // Store as last received labels (for pairing with field updates)
                    last_labels = Some(msg);
                }
            }
        }

        // Check if field socket has data
        if items[0].is_readable() {
            // Receive multipart message (topic + payload)
            let parts = sub_field.recv_multipart(0).context("recv field")?;
            // Validate message format (should be [topic, payload])
            if parts.len() != 2 {
                continue; // Skip malformed messages
            }
            // Deserialize field state from msgpack
            let field: FieldState = rmp_serde::from_slice(&parts[1]).context("decode field")?;

            // Count active points (nodes with amplitude >= 0.02 threshold)
            let active_points = field
                .nodes
                .iter() // Iterate over all nodes
                .filter(|n| n.a >= 0.02) // Filter nodes with sufficient amplitude
                .count() // Count matching nodes
                .min(u32::MAX as usize) as u32; // Clamp to u32 max

            // Create empty label message as fallback (if no labels received yet)
            let empty = LabelMessage {
                step: field.step, // Use field step
                t_sec: field.t_sec, // Use field time
                attention_threshold: 0.0, // No threshold
                clusters: Vec::new(), // No clusters
            };
            // Use last received labels, or empty if none received
            let labels = last_labels.as_ref().unwrap_or(&empty);

            // Select top clusters (limit to 8 for log size)
            let top = if labels.clusters.len() > 8 {
                &labels.clusters[..8] // Take first 8 clusters
            } else {
                labels.clusters.as_slice() // Use all clusters if <= 8
            };

            // Create log record combining field and label data
            let rec = LogRecord {
                wall_ms: start.elapsed().as_millis(), // Wall-clock time since start
                step: field.step, // Simulation step
                t_sec: field.t_sec, // Simulation time
                active_points, // Number of active nodes
                top_clusters: top, // Top clusters from labels
            };

            // Write JSON record to file (one line per record)
            serde_json::to_writer(&mut w, &rec).context("write json")?;
            // Write newline to separate records (JSONL format)
            w.write_all(b"\n").context("write newline")?;
            // Flush buffer to ensure data is written (may lose some on crash, but faster)
            w.flush().ok();
        }
    }
}

