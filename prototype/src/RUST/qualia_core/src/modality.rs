//! Modality Injectors
//!
//! This module provides injector implementations for different sensory modalities
//! (eye, nose, baseline noise) that generate activity patterns in the qualia field.
//! Injectors are additive and can be combined via CompositeInjector.

use rand::Rng; // Random number generation for noise and random positioning

/// Trait for modality-specific injection generators.
///
/// Each injector writes into the injection buffer `out[n]` (additive).
/// Multiple injectors can be combined by calling inject() sequentially,
/// as each injector adds to the buffer rather than replacing it.
pub trait ModalityInjector {
    /// Generate injection values for the current time step.
    ///
    /// Adds injection values to the output buffer. The buffer is pre-allocated
    /// with length `dims[0] * dims[1] * dims[2]` (total number of voxels).
    /// Injectors should ADD to `out` (not replace), so multiple injectors can be combined.
    ///
    /// # Arguments
    /// * `t_sec` - Current simulation time in seconds
    /// * `dims` - Grid dimensions [nx, ny, nz]
    /// * `spacing` - Spatial spacing between grid points
    /// * `out` - Output buffer to add injection values to (mutable slice)
    fn inject(&mut self, t_sec: f32, dims: [u32; 3], spacing: f32, out: &mut [f32]);
}

/// Eye-like injector: a moving 2D "retina plane" patch mapped into the 3D grid.
/// The patch moves in a pattern (e.g., Lissajous) and projects onto a plane in the field.
pub struct EyeInjector {
    /// Base amplitude of the eye patch.
    amplitude: f32,
    /// Speed of patch movement (Hz).
    speed: f32,
    /// Patch size (radius in grid units).
    patch_radius: f32,
    /// Which plane to project onto (0=x, 1=y, 2=z).
    plane_axis: usize,
    /// Phase offset for movement pattern.
    phase: f32,
}

impl EyeInjector {
    /// Create a new EyeInjector.
    ///
    /// # Arguments
    /// * `amplitude` - Base amplitude of the eye patch injection
    /// * `speed` - Speed of patch movement in Hz (frequency multiplier)
    /// * `patch_radius` - Radius of the patch in grid units
    /// * `plane_axis` - Which plane to project onto (0=x, 1=y, 2=z)
    ///
    /// # Returns
    /// * `EyeInjector` - New eye injector instance
    pub fn new(amplitude: f32, speed: f32, patch_radius: f32, plane_axis: usize) -> Self {
        Self {
            amplitude, // Store amplitude parameter
            speed, // Store speed parameter
            patch_radius, // Store patch radius parameter
            plane_axis: plane_axis.min(2), // Clamp plane_axis to valid range [0, 2]
            phase: 0.0, // Initialize phase offset to zero
        }
    }

    /// Set the phase offset for movement pattern.
    ///
    /// Allows shifting the Lissajous pattern in time.
    ///
    /// # Arguments
    /// * `phase` - Phase offset in radians (or arbitrary units)
    pub fn set_phase(&mut self, phase: f32) {
        self.phase = phase; // Update phase offset
    }
}

impl ModalityInjector for EyeInjector {
    /// Inject eye-like visual input as a moving 2D patch on a plane.
    ///
    /// The patch moves in a Lissajous pattern and projects onto a selected plane
    /// (x, y, or z plane). Injection follows a Gaussian falloff from the patch center.
    fn inject(&mut self, t_sec: f32, dims: [u32; 3], spacing: f32, out: &mut [f32]) {
        // Extract grid dimensions and convert to usize for indexing
        let [nx, ny, nz] = dims; // Get dimensions as [u32; 3]
        let nx = nx as usize; // Convert to usize
        let ny = ny as usize; // Convert to usize
        let nz = nz as usize; // Convert to usize

        // Lissajous-like movement pattern for patch center
        // Two different frequencies create a figure-8 or more complex pattern
        let freq_x = 0.11; // X-direction frequency (Hz)
        let freq_y = 0.07; // Y-direction frequency (Hz)
        // Compute scaled time with phase offset
        let t = t_sec * self.speed + self.phase;
        // Calculate patch center X coordinate (oscillates in [0.1*nx, 0.9*nx])
        let cx = (0.5 + 0.4 * (2.0 * std::f32::consts::PI * freq_x * t).sin()) * (nx as f32);
        // Calculate patch center Y coordinate (oscillates in [0.1*ny, 0.9*ny])
        let cy = (0.5 + 0.4 * (2.0 * std::f32::consts::PI * freq_y * t).cos()) * (ny as f32);

        // Project onto the selected plane (choose which plane to inject on)
        let plane_coord = match self.plane_axis {
            0 => nx / 2, // x-plane (constant x at center)
            1 => ny / 2, // y-plane (constant y at center)
            _ => nz / 2, // z-plane (constant z at center, default)
        };

        // Pre-compute squared radius for distance comparison (avoids sqrt)
        let r_sq = (self.patch_radius / spacing).powi(2);
        // Store amplitude for use in loop
        let amp = self.amplitude;

        // Iterate over all voxels in 3D grid
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    // Calculate linear index from 3D coordinates
                    let idx = x + nx * (y + ny * z);
                    // Project 3D coordinates to 2D plane coordinates based on plane_axis
                    let (px, py) = match self.plane_axis {
                        0 => {
                            // X-plane: only process voxels at x = plane_coord
                            if x != plane_coord {
                                continue; // Skip voxels not on the plane
                            }
                            (y as f32, z as f32) // Use (y, z) as 2D coordinates
                        }
                        1 => {
                            // Y-plane: only process voxels at y = plane_coord
                            if y != plane_coord {
                                continue; // Skip voxels not on the plane
                            }
                            (x as f32, z as f32) // Use (x, z) as 2D coordinates
                        }
                        _ => {
                            // Z-plane: only process voxels at z = plane_coord
                            if z != plane_coord {
                                continue; // Skip voxels not on the plane
                            }
                            (x as f32, y as f32) // Use (x, y) as 2D coordinates
                        }
                    };

                    // Calculate distance from patch center (squared, avoids sqrt)
                    let dx = px - cx; // X distance
                    let dy = py - cy; // Y distance
                    let dist_sq = dx * dx + dy * dy; // Squared distance
                    // Check if voxel is within patch radius
                    if dist_sq <= r_sq {
                        // Gaussian falloff within patch: weight decreases with distance
                        // w = exp(-dist^2 / (r^2 * 0.5)) gives smooth falloff
                        let w = (-dist_sq / (r_sq * 0.5)).exp();
                        // Add weighted injection to output buffer (additive)
                        out[idx] += amp * w;
                    }
                }
            }
        }
    }
}

/// Nose-like injector: a few slowly drifting Gaussian sources (diffuse bulbs).
pub struct NoseInjector {
    /// Number of Gaussian sources (stored for reference, but positions/directions arrays hold the actual count).
    #[allow(dead_code)]
    num_sources: usize,
    /// Base amplitude per source.
    amplitude: f32,
    /// Speed of drift (Hz).
    drift_speed: f32,
    /// Gaussian radius (in grid units).
    radius: f32,
    /// Source positions (normalized [0,1] in each dimension).
    positions: Vec<[f32; 3]>,
    /// Drift directions (unit vectors).
    directions: Vec<[f32; 3]>,
    /// Seed for RNG (if needed for deterministic behavior).
    _seed: Option<u64>,
}

impl NoseInjector {
    /// Create a new NoseInjector with random source positions and directions.
    ///
    /// # Arguments
    /// * `num_sources` - Number of Gaussian sources to create
    /// * `amplitude` - Base amplitude per source
    /// * `drift_speed` - Speed of drift in Hz (frequency multiplier)
    /// * `radius` - Gaussian radius in grid units
    /// * `seed` - Optional RNG seed for deterministic behavior (currently unused)
    ///
    /// # Returns
    /// * `NoseInjector` - New nose injector instance
    pub fn new(num_sources: usize, amplitude: f32, drift_speed: f32, radius: f32, seed: Option<u64>) -> Self {
        // Initialize random number generator
        let mut rng = rand::rng();

        // Pre-allocate vectors for source positions and directions
        let mut positions = Vec::with_capacity(num_sources);
        let mut directions = Vec::with_capacity(num_sources);

        // Create each source with random position and direction
        for _ in 0..num_sources {
            // Random position in normalized coordinates [0.2, 0.8] (avoid edges)
            positions.push([
                rng.random_range(0.2..0.8), // X position (normalized)
                rng.random_range(0.2..0.8), // Y position (normalized)
                rng.random_range(0.2..0.8), // Z position (normalized)
            ]);
            // Random unit direction for drift (random vector in [-1, 1]^3)
            let dir = [
                rng.random_range(-1.0..1.0), // X component
                rng.random_range(-1.0..1.0), // Y component
                rng.random_range(-1.0..1.0), // Z component
            ];
            // Normalize direction vector to unit length
            let norm = ((dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]) as f32).sqrt().max(1e-6);
            // Store normalized direction (unit vector)
            directions.push([dir[0] / norm, dir[1] / norm, dir[2] / norm]);
        }

        Self {
            num_sources, // Store number of sources
            amplitude, // Store amplitude parameter
            drift_speed, // Store drift speed parameter
            radius, // Store radius parameter
            positions, // Store source positions
            directions, // Store drift directions
            _seed: seed, // Store seed (currently unused but kept for future use)
        }
    }
}

impl ModalityInjector for NoseInjector {
    /// Inject nose-like olfactory input as drifting Gaussian sources in 3D space.
    ///
    /// Each source drifts slowly through the field with periodic boundaries.
    /// Injection follows a 3D Gaussian falloff from each source center.
    fn inject(&mut self, t_sec: f32, dims: [u32; 3], spacing: f32, out: &mut [f32]) {
        // Extract grid dimensions and convert to usize
        let [nx, ny, nz] = dims; // Get dimensions as [u32; 3]
        let nx = nx as usize; // Convert to usize
        let ny = ny as usize; // Convert to usize
        let nz = nz as usize; // Convert to usize

        // Compute scaled time for drift (multiplied by drift speed)
        let dt = t_sec * self.drift_speed;
        // Pre-compute squared radius for distance comparison
        let r_sq = (self.radius / spacing).powi(2);
        // Store amplitude for use in loop
        let amp = self.amplitude;

        // Update each source position and apply injection
        for (pos, dir) in self.positions.iter_mut().zip(self.directions.iter()) {
            // Update position (drift with periodic boundary)
            // Move in direction at scaled speed (0.01 factor slows drift)
            // Use rem_euclid for periodic boundary: wraps to [0, 1)
            pos[0] = (pos[0] + dir[0] * dt * 0.01).rem_euclid(1.0); // X position
            pos[1] = (pos[1] + dir[1] * dt * 0.01).rem_euclid(1.0); // Y position
            pos[2] = (pos[2] + dir[2] * dt * 0.01).rem_euclid(1.0); // Z position

            // Convert normalized position [0, 1] to grid coordinates
            let cx = pos[0] * (nx as f32); // X center in grid units
            let cy = pos[1] * (ny as f32); // Y center in grid units
            let cz = pos[2] * (nz as f32); // Z center in grid units

            // Apply Gaussian to nearby voxels
            // Calculate integer radius for iteration bounds
            let r_int = (self.radius / spacing).ceil() as i32;
            // Convert center to integer coordinates for iteration
            let cx_i = cx as i32; // X center (integer)
            let cy_i = cy as i32; // Y center (integer)
            let cz_i = cz as i32; // Z center (integer)

            // Iterate over voxels in a cube around the source center
            for dz in -r_int..=r_int {
                for dy in -r_int..=r_int {
                    for dx in -r_int..=r_int {
                        // Clamp coordinates to grid boundaries
                        let x = (cx_i + dx).clamp(0, nx as i32 - 1) as usize;
                        let y = (cy_i + dy).clamp(0, ny as i32 - 1) as usize;
                        let z = (cz_i + dz).clamp(0, nz as i32 - 1) as usize;
                        // Calculate linear index from 3D coordinates
                        let idx = x + nx * (y + ny * z);

                        // Calculate distance from source center (squared, avoids sqrt)
                        let dx_f = (x as f32) - cx; // X distance
                        let dy_f = (y as f32) - cy; // Y distance
                        let dz_f = (z as f32) - cz; // Z distance
                        let dist_sq = dx_f * dx_f + dy_f * dy_f + dz_f * dz_f; // Squared 3D distance

                        // Check if voxel is within source radius
                        if dist_sq <= r_sq {
                            // Gaussian falloff: weight decreases with distance
                            // w = exp(-dist^2 / (r^2 * 0.5)) gives smooth 3D falloff
                            let w = (-dist_sq / (r_sq * 0.5)).exp();
                            // Add weighted injection to output buffer (additive)
                            out[idx] += amp * w;
                        }
                    }
                }
            }
        }
    }
}

/// Baseline noise injector: sparse random spikes (similar to what sensory_cortex already does).
pub struct BaselineNoiseInjector {
    /// Expected number of spikes per tick.
    spikes_per_tick: usize,
    /// Maximum amplitude per spike.
    spike_amp_max: f32,
}

impl BaselineNoiseInjector {
    /// Create a new BaselineNoiseInjector.
    ///
    /// # Arguments
    /// * `spikes_per_tick` - Expected number of random spikes per injection call
    /// * `spike_amp_max` - Maximum amplitude per spike (random in [0, spike_amp_max))
    ///
    /// # Returns
    /// * `BaselineNoiseInjector` - New baseline noise injector instance
    pub fn new(spikes_per_tick: usize, spike_amp_max: f32) -> Self {
        Self {
            spikes_per_tick, // Store spikes per tick parameter
            spike_amp_max, // Store maximum spike amplitude parameter
        }
    }
}

impl ModalityInjector for BaselineNoiseInjector {
    /// Inject baseline noise as sparse random spikes throughout the field.
    ///
    /// Generates random spikes at random locations with random amplitudes.
    /// This provides background activity/noise in the field.
    fn inject(&mut self, _t_sec: f32, dims: [u32; 3], _spacing: f32, out: &mut [f32]) {
        // Extract grid dimensions
        let [nx, ny, nz] = dims; // Get dimensions as [u32; 3]
        // Calculate total number of voxels
        let n = (nx as usize) * (ny as usize) * (nz as usize);
        // Initialize random number generator
        let mut rng = rand::rng();

        // Generate specified number of random spikes
        for _ in 0..self.spikes_per_tick {
            // Choose random voxel index
            let idx = rng.random_range(0..n);
            // Choose random amplitude in [0, spike_amp_max)
            let amp = rng.random_range(0.0..self.spike_amp_max);
            // Add spike injection to output buffer (additive)
            out[idx] += amp;
        }
    }
}

/// Composite injector that combines multiple modality injectors.
pub struct CompositeInjector {
    injectors: Vec<Box<dyn ModalityInjector>>,
}

impl CompositeInjector {
    /// Create a new empty CompositeInjector.
    ///
    /// # Returns
    /// * `CompositeInjector` - New composite injector with no sub-injectors
    pub fn new() -> Self {
        Self {
            injectors: Vec::new(), // Initialize empty vector of injectors
        }
    }

    /// Add an injector to the composite.
    ///
    /// The injector will be called during inject() calls, adding its contribution
    /// to the output buffer along with all other injectors.
    ///
    /// # Arguments
    /// * `injector` - Injector to add (must implement ModalityInjector and be 'static)
    pub fn add<I: ModalityInjector + 'static>(&mut self, injector: I) {
        // Box the injector to store as trait object in Vec
        self.injectors.push(Box::new(injector));
    }

    /// Clear all injectors from the composite.
    ///
    /// After calling this, the composite injector will have no effect.
    pub fn clear(&mut self) {
        self.injectors.clear(); // Remove all injectors
    }
}

impl ModalityInjector for CompositeInjector {
    /// Inject using all registered injectors (additive combination).
    ///
    /// Calls inject() on each registered injector sequentially.
    /// Since injectors are additive, their contributions combine in the output buffer.
    fn inject(&mut self, t_sec: f32, dims: [u32; 3], spacing: f32, out: &mut [f32]) {
        // Iterate over all registered injectors
        for injector in &mut self.injectors {
            // Call inject on each injector (additive to out buffer)
            injector.inject(t_sec, dims, spacing, out);
        }
    }
}

/// Default implementation for CompositeInjector.
///
/// Creates an empty composite injector (no sub-injectors).
impl Default for CompositeInjector {
    fn default() -> Self {
        Self::new() // Delegate to new()
    }
}
