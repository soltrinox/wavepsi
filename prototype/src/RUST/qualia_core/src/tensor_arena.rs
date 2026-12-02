//! Tensor Arena - Ring Buffer Storage for Field Snapshots
//!
//! This module provides a ring-buffer arena for storing field state snapshots
//! with simulated physical addresses. The arena uses a fixed-capacity ring buffer
//! that evicts oldest entries when full, and generates addresses that encode
//! region_id, slot index, and generation for future mmap-based upgrades.

use crate::{FieldState, NodeState}; // Field state and node state types
use serde::{Deserialize, Serialize}; // Serialization support
use std::collections::HashMap; // Hash map for address lookup

/// A simulated physical address for a tensor slice.
///
/// Encoded as (region_id, slot_idx, generation) inside u64 for future mmap upgrade.
/// The address is packed into a single u64 value with bit layout:
/// - bits 0-15: region_id (16 bits)
/// - bits 16-47: slot_idx (32 bits)
/// - bits 48-63: generation (16 bits)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TensorAddr(pub u64);

impl TensorAddr {
    /// Create a new packed address from components.
    ///
    /// Packing rule (matches the theory doc):
    /// addr = region_id + (slot_idx << 16) + (generation << 48)
    ///
    /// - region_id:  16 bits (low)
    /// - slot_idx:   32 bits (middle)
    /// - generation: 16 bits (high)
    ///
    /// # Arguments
    /// * `region_id` - Region identifier (16 bits)
    /// * `slot_idx` - Slot index in ring buffer (32 bits)
    /// * `generation` - Generation counter for wraparound detection (16 bits)
    ///
    /// # Returns
    /// * `TensorAddr` - Packed address value
    #[inline]
    pub fn from_components(region_id: u16, slot_idx: u32, generation: u16) -> Self {
        let r = region_id as u64; // Convert region_id to u64
        let s = slot_idx as u64; // Convert slot_idx to u64
        let g = generation as u64; // Convert generation to u64
        // Pack components: region_id (low 16 bits) + slot_idx (middle 32 bits) + generation (high 16 bits)
        TensorAddr(r + (s << 16) + (g << 48))
    }

    /// Extract components (for debugging/future use).
    ///
    /// Unpacks the address into its constituent parts.
    ///
    /// # Returns
    /// * `(u16, u32, u16)` - Tuple of (region_id, slot_idx, generation)
    #[inline]
    pub fn components(self) -> (u16, u32, u16) {
        let v = self.0; // Get raw u64 value
        // Extract region_id from low 16 bits
        let region_id = (v & 0xFFFF) as u16;
        // Extract slot_idx from middle 32 bits (bits 16-47)
        let slot_idx = ((v >> 16) & 0xFFFF_FFFF) as u32;
        // Extract generation from high 16 bits (bits 48-63)
        let generation = ((v >> 48) & 0xFFFF) as u16;
        (region_id, slot_idx, generation) // Return unpacked components
    }

    /// Extract region_id component from address.
    ///
    /// # Returns
    /// * `u16` - Region identifier
    #[inline]
    pub fn region_id(self) -> u16 {
        (self.0 & 0xFFFF) as u16 // Extract low 16 bits
    }

    /// Extract slot_idx component from address.
    ///
    /// # Returns
    /// * `u32` - Slot index in ring buffer
    #[inline]
    pub fn slot_idx(self) -> u32 {
        ((self.0 >> 16) & 0xFFFF_FFFF) as u32 // Extract middle 32 bits
    }

    /// Extract generation component from address.
    ///
    /// # Returns
    /// * `u16` - Generation counter
    #[inline]
    pub fn generation(self) -> u16 {
        ((self.0 >> 48) & 0xFFFF) as u16 // Extract high 16 bits
    }
}

/// Metadata for a tensor slice snapshot.
///
/// Contains information about when and where a field snapshot was taken,
/// along with its address in the arena.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TensorSliceMeta {
    /// Physical address of this slice in the arena
    pub addr: TensorAddr,
    /// Simulation step at which this snapshot was taken
    pub step: u64,
    /// Simulation time in seconds at which this snapshot was taken
    pub t_sec: f32,
    /// Grid dimensions [nx, ny, nz] of the field
    pub dims: [u32; 3],
    /// Spatial spacing between grid points
    pub spacing: f32,
}

/// A stored tensor slice (metadata + node data).
///
/// Internal structure that combines metadata with the actual node state data.
/// This is what gets stored in the arena slots.
struct TensorSlice {
    /// Metadata about the slice (address, time, dimensions, etc.)
    meta: TensorSliceMeta,
    /// Node state data (one NodeState per voxel in the field)
    nodes: Vec<NodeState>,
}

/// Ring-buffer arena for storing tensor time-slices with simulated physical addresses.
/// When capacity is exceeded, oldest slices are evicted and their addresses invalidated.
pub struct TensorArena {
    /// Ring buffer storage (fixed capacity).
    slots: Vec<Option<TensorSlice>>,
    /// Current write position (wraps around).
    write_pos: usize,
    /// Generation counter (increments on wraparound to invalidate old addresses).
    generation: u16,
    /// Region ID (currently always 0 for simulated arena).
    region_id: u16,
    /// Map from address to (slot_idx, generation) for fast lookup.
    /// Used to validate that an address hasn't been evicted.
    addr_map: HashMap<u64, (usize, u16)>,
    /// Total number of slices currently stored.
    count: usize,
}

impl TensorArena {
    /// Create a new arena with the specified capacity (number of slices).
    ///
    /// # Arguments
    /// * `capacity` - Maximum number of slices to store (minimum 1)
    ///
    /// # Returns
    /// * `TensorArena` - New arena instance
    pub fn new(capacity: usize) -> Self {
        // Ensure capacity is at least 1 (avoid zero-sized arena)
        let cap = capacity.max(1);
        Self {
            // Initialize slots as None (empty) for all capacity positions
            slots: (0..cap).map(|_| None).collect(),
            write_pos: 0, // Start writing at position 0
            generation: 0, // Start with generation 0
            region_id: 0, // Currently always 0 (single region)
            // Pre-allocate hash map with capacity for fast lookups
            addr_map: HashMap::with_capacity(cap),
            count: 0, // No slices stored initially
        }
    }

    /// Deposit a field state snapshot into the arena, returning its address.
    ///
    /// If the arena is full, the oldest slice at the current write position is evicted.
    /// The address encodes the slot index and generation for later retrieval.
    ///
    /// # Arguments
    /// * `field` - Field state to snapshot and store
    ///
    /// # Returns
    /// * `TensorAddr` - Address of the stored slice (for later retrieval)
    pub fn deposit(&mut self, field: &FieldState) -> TensorAddr {
        // Get current write position and generation
        let slot_idx = self.write_pos; // Current slot to write to
        let gen = self.generation; // Current generation tag

        // Evict existing slice at this position if present (ring buffer overwrite)
        if let Some(ref old_slice) = self.slots[slot_idx] {
            // Get address of old slice
            let old_addr = old_slice.meta.addr.0;
            // Remove from address map (invalidate old address)
            self.addr_map.remove(&old_addr);
            // Decrement count (one slice being evicted)
            self.count -= 1;
        }

        // Create new slice with address
        // Pack address from components: region_id, slot_idx, generation
        let addr = TensorAddr::from_components(self.region_id, slot_idx as u32, gen);
        // Create metadata for the slice
        let meta = TensorSliceMeta {
            addr, // Store address in metadata
            step: field.step, // Copy simulation step
            t_sec: field.t_sec, // Copy simulation time
            dims: field.dims, // Copy grid dimensions
            spacing: field.spacing, // Copy spatial spacing
        };
        // Create slice with metadata and cloned node data
        let slice = TensorSlice {
            meta: meta.clone(), // Clone metadata
            nodes: field.nodes.clone(), // Clone all node states
        };

        // Store and update maps
        self.slots[slot_idx] = Some(slice); // Store slice in ring buffer slot
        // Add address mapping for fast lookup: addr -> (slot_idx, generation)
        self.addr_map.insert(addr.0, (slot_idx, gen));
        self.count += 1; // Increment stored slice count

        // Advance write position (ring buffer wraparound)
        self.write_pos = (self.write_pos + 1) % self.slots.len();
        // Check if we've wrapped around to the beginning
        if self.write_pos == 0 {
            // Wrapped around: increment generation tag for safety against stale addresses
            // This ensures old addresses from previous wraparound cycle are invalid
            self.generation = self.generation.wrapping_add(1);
        }

        addr // Return address for caller to store/use
    }

    /// Retrieve a tensor slice by address, if it hasn't been evicted.
    ///
    /// Returns None if the address is invalid, from wrong region, or has been evicted.
    ///
    /// # Arguments
    /// * `addr` - Address of the slice to retrieve
    ///
    /// # Returns
    /// * `Option<(&TensorSliceMeta, &[NodeState])>` - Slice metadata and node data if found, None otherwise
    pub fn get(&self, addr: TensorAddr) -> Option<(&TensorSliceMeta, &[NodeState])> {
        // Unpack address components
        let (region_id, slot_idx, gen) = addr.components();
        // Check if address is from correct region
        if region_id != self.region_id {
            return None; // Wrong region, invalid address
        }

        // Check if address is still valid (not evicted)
        match self.addr_map.get(&addr.0) {
            // Address found in map, verify slot and generation match
            Some(&(stored_slot, stored_gen)) if stored_slot == slot_idx as usize && stored_gen == gen => {
                // Valid address, retrieve slice from ring buffer
                self.slots[slot_idx as usize]
                    .as_ref() // Get Option<&TensorSlice>
                    .map(|s| (&s.meta, s.nodes.as_slice())) // Extract metadata and node slice
            }
            // Address not in map or slot/generation mismatch (evicted or invalid)
            _ => None,
        }
    }

    /// Get the current number of slices stored.
    ///
    /// # Returns
    /// * `usize` - Number of slices currently in the arena
    pub fn len(&self) -> usize {
        self.count // Return stored count
    }

    /// Check if the arena is empty.
    ///
    /// # Returns
    /// * `bool` - True if no slices are stored, false otherwise
    pub fn is_empty(&self) -> bool {
        self.count == 0 // Empty if count is zero
    }

    /// Get the capacity (maximum number of slices).
    ///
    /// # Returns
    /// * `usize` - Maximum number of slices the arena can hold
    pub fn capacity(&self) -> usize {
        self.slots.len() // Capacity equals number of slots
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NodeState;

    #[test]
    fn test_tensor_addr_roundtrip() {
        let addr = TensorAddr::from_components(1, 42, 100);
        let (r, s, g) = addr.components();
        assert_eq!(r, 1);
        assert_eq!(s, 42);
        assert_eq!(g, 100);
    }

    #[test]
    fn test_arena_deposit_get() {
        let mut arena = TensorArena::new(4);
        let mut field = FieldState {
            step: 0,
            t_sec: 0.0,
            dims: [2, 2, 2],
            spacing: 0.1,
            nodes: vec![NodeState { a: 0.5, s: 0.3, r: 0.0, q: 1 }; 8],
        };

        // Deposit first slice.
        let addr1 = arena.deposit(&field);
        assert_eq!(arena.len(), 1);
        let (meta1, nodes1) = arena.get(addr1).unwrap();
        assert_eq!(meta1.step, 0);
        assert_eq!(nodes1.len(), 8);
        assert_eq!(nodes1[0].a, 0.5);

        // Deposit second slice.
        field.step = 1;
        field.t_sec = 0.1;
        let addr2 = arena.deposit(&field);
        assert_eq!(arena.len(), 2);
        assert_ne!(addr1, addr2);

        // Both should be retrievable.
        assert!(arena.get(addr1).is_some());
        assert!(arena.get(addr2).is_some());
    }

    #[test]
    fn test_arena_eviction() {
        let mut arena = TensorArena::new(3);
        let mut field = FieldState {
            step: 0,
            t_sec: 0.0,
            dims: [1, 1, 1],
            spacing: 0.1,
            nodes: vec![NodeState { a: 0.0, s: 0.0, r: 0.0, q: 0 }],
        };

        // Fill to capacity.
        let addr0 = arena.deposit(&field);
        field.step = 1;
        let addr1 = arena.deposit(&field);
        field.step = 2;
        let addr2 = arena.deposit(&field);
        assert_eq!(arena.len(), 3);

        // All should be retrievable.
        assert!(arena.get(addr0).is_some());
        assert!(arena.get(addr1).is_some());
        assert!(arena.get(addr2).is_some());

        // Deposit one more: should evict addr0.
        field.step = 3;
        let addr3 = arena.deposit(&field);
        assert_eq!(arena.len(), 3);
        assert!(arena.get(addr0).is_none()); // evicted
        assert!(arena.get(addr1).is_some());
        assert!(arena.get(addr2).is_some());
        assert!(arena.get(addr3).is_some());
    }

    #[test]
    fn test_generation_wrap_invalidation() {
        // With capacity=2, the 2nd deposit wraps write_pos back to 0 and bumps generation.
        let mut arena = TensorArena::new(2);
        let mut field = FieldState {
            step: 0,
            t_sec: 0.0,
            dims: [1, 1, 1],
            spacing: 0.1,
            nodes: vec![NodeState { a: 0.0, s: 0.0, r: 0.0, q: 0 }],
        };

        let addr0 = arena.deposit(&field);
        let (_r0, _s0, g0) = addr0.components();
        assert_eq!(g0, 0);

        field.step = 1;
        let addr1 = arena.deposit(&field);
        let (_r1, _s1, g1) = addr1.components();
        assert_eq!(g1, 0);

        // Next deposit overwrites slot 0 but with a new generation tag.
        field.step = 2;
        let addr2 = arena.deposit(&field);
        let (_r2, s2, g2) = addr2.components();
        assert_eq!(s2, 0);
        assert_eq!(g2, 1);

        // addr0 must be invalid after overwrite; addr1 and addr2 remain valid.
        assert!(arena.get(addr0).is_none());
        assert!(arena.get(addr1).is_some());
        assert!(arena.get(addr2).is_some());
    }
}
