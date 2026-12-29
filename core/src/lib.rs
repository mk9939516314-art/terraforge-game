use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 384;
pub const MIN_Y: i32 = -64;
pub const MAX_Y: i32 = MIN_Y + CHUNK_HEIGHT as i32; // 320
pub const SUBCHUNK_HEIGHT: usize = 16;
pub const SUBCHUNKS_PER_COLUMN: usize = CHUNK_HEIGHT / SUBCHUNK_HEIGHT; // 24

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlockId(pub u16);

impl BlockId {
    pub const AIR: Self = Self(0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    #[must_use]
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    #[must_use]
    pub fn from_world_pos(wx: i32, wz: i32) -> Self {
        Self {
            x: wx.div_euclid(CHUNK_WIDTH as i32),
            z: wz.div_euclid(CHUNK_WIDTH as i32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DimensionId {
    Surface,
    EmberDepths,
    Voidlands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[derive(Debug, Error)]
pub enum TerraError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Corrupt data: {0}")]
    Corrupt(String),
    #[error("Invalid pack: {0}")]
    InvalidPack(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_pos_negative_coords() {
        assert_eq!(ChunkPos::from_world_pos(-1, -1), ChunkPos::new(-1, -1));
        assert_eq!(ChunkPos::from_world_pos(-16, 0), ChunkPos::new(-1, 0));
        assert_eq!(ChunkPos::from_world_pos(16, 15), ChunkPos::new(1, 0));
    }

    #[test]
    fn prng_is_deterministic() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        for _ in 0..32 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }
}
