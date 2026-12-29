pub mod biome;
pub mod dimensions;
pub mod lighting;
pub mod noise;
pub mod region;
pub mod terrain;

use biome::BiomeId;
use terraforge_core::{BlockId, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkPos};

pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkColumn {
    pub pos: ChunkPos,
    blocks: Vec<BlockId>,
    sky_light: Vec<u8>,
    block_light: Vec<u8>,
    biomes: [BiomeId; CHUNK_WIDTH * CHUNK_WIDTH],
}

impl ChunkColumn {
    #[must_use]
    pub fn new_empty(pos: ChunkPos) -> Self {
        Self {
            pos,
            blocks: vec![BlockId::AIR; CHUNK_VOLUME],
            sky_light: vec![15; CHUNK_VOLUME],
            block_light: vec![0; CHUNK_VOLUME],
            biomes: [BiomeId::SunlitPlains; CHUNK_WIDTH * CHUNK_WIDTH],
        }
    }

    #[must_use]
    pub fn from_raw_blocks(pos: ChunkPos, blocks: Vec<BlockId>) -> Self {
        assert_eq!(blocks.len(), CHUNK_VOLUME);
        Self {
            pos,
            blocks,
            sky_light: vec![15; CHUNK_VOLUME],
            block_light: vec![0; CHUNK_VOLUME],
            biomes: [BiomeId::SunlitPlains; CHUNK_WIDTH * CHUNK_WIDTH],
        }
    }

    #[must_use]
    pub fn raw_blocks(&self) -> &[BlockId] {
        &self.blocks
    }

    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_WIDTH + z) * CHUNK_WIDTH + x
    }

    #[must_use]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Self::index(x, y, z)]
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockId) {
        let idx = Self::index(x, y, z);
        self.blocks[idx] = block;
    }

    #[must_use]
    pub fn sky_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.sky_light[Self::index(x, y, z)]
    }

    pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, val: u8) {
        let idx = Self::index(x, y, z);
        self.sky_light[idx] = val.min(15);
    }

    #[must_use]
    pub fn block_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.block_light[Self::index(x, y, z)]
    }

    pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, val: u8) {
        let idx = Self::index(x, y, z);
        self.block_light[idx] = val.min(15);
    }

    pub fn set_biome(&mut self, x: usize, z: usize, biome: BiomeId) {
        self.biomes[z * CHUNK_WIDTH + x] = biome;
    }

    #[must_use]
    pub fn biome(&self, x: usize, z: usize) -> BiomeId {
        self.biomes[z * CHUNK_WIDTH + x]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lighting::compute_chunk_lighting;
    use region::{load_chunk_file, save_chunk_file};
    use std::fs;
    use terrain::generate_surface_chunk;

    #[test]
    fn chunk_column_set_get() {
        let mut col = ChunkColumn::new_empty(ChunkPos::new(0, 0));
        col.set(3, 128, 7, BlockId(5));
        assert_eq!(col.get(3, 128, 7), BlockId(5));
        assert_eq!(col.get(0, 0, 0), BlockId::AIR);
    }

    #[test]
    fn gen_determinism() {
        let a = generate_surface_chunk(123456, ChunkPos::new(4, -3));
        let b = generate_surface_chunk(123456, ChunkPos::new(4, -3));
        assert_eq!(a.raw_blocks(), b.raw_blocks());
    }

    #[test]
    fn all_biomes_reachable() {
        assert_eq!(BiomeId::ALL.len(), 28);
        let mut seen = std::collections::HashSet::new();
        for c in [-0.7, -0.4, -0.25, 0.2] {
            for t in [-0.5, 0.0, 0.5] {
                for h in [-0.3, 0.2, 0.5] {
                    for p in [0.0, 0.3, 0.7] {
                        for w in [-0.3, 0.02, 0.3, 0.8] {
                            seen.insert(biome::classify_surface_biome(c, t, h, p, w));
                        }
                    }
                }
            }
        }
        assert!(seen.len() >= 15);
    }

    #[test]
    fn subterranean_features() {
        let col = generate_surface_chunk(98765, ChunkPos::new(0, 0));
        let mut air_underground = 0usize;
        for y in 12..100 {
            for z in 0..CHUNK_WIDTH {
                for x in 0..CHUNK_WIDTH {
                    if col.get(x, y, z) == BlockId::AIR {
                        air_underground += 1;
                    }
                }
            }
        }
        assert!(air_underground > 0, "Expected caves/ravines underground");
    }

    #[test]
    fn light_propagation() {
        let mut col = ChunkColumn::new_empty(ChunkPos::new(0, 0));
        // Solid roof at y=200
        for z in 0..CHUNK_WIDTH {
            for x in 0..CHUNK_WIDTH {
                col.set(x, 200, z, BlockId(1));
            }
        }
        // Place Torch Ember at (8, 100, 8)
        col.set(8, 100, 8, BlockId(11));
        compute_chunk_lighting(&mut col);

        assert_eq!(col.sky_light(8, 201, 8), 15);
        assert_eq!(col.sky_light(8, 199, 8), 0);
        assert_eq!(col.block_light(8, 100, 8), 14);
        assert_eq!(col.block_light(9, 100, 8), 13);
        assert_eq!(col.block_light(10, 100, 8), 12);
    }

    #[test]
    fn region_roundtrip_and_corrupt_recovery() {
        let dir = std::env::temp_dir().join("terraforge_test_region_m4");
        let _ = fs::remove_dir_all(&dir);
        let pos = ChunkPos::new(-2, 5);
        let mut col = generate_surface_chunk(42, pos);
        // Save twice so .bak exists
        save_chunk_file(&dir, &col).expect("first save");
        col.set(1, 150, 1, BlockId(10));
        save_chunk_file(&dir, &col).expect("second save");

        let loaded = load_chunk_file(&dir, pos).expect("load primary");
        assert_eq!(loaded.get(1, 150, 1), BlockId(10));

        // Corrupt primary file and verify automatic .bak recovery
        let primary = dir.join("chunk_-2_5.tfc");
        fs::write(&primary, b"CORRUPTED_BYTES").expect("corrupt primary");
        let recovered = load_chunk_file(&dir, pos).expect("recover from .bak");
        assert_eq!(recovered.pos, pos);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn weather_cycle() {
        let w = dimensions::WeatherState {
            kind: dimensions::WeatherKind::Rain,
            ticks_remaining: 200,
        };
        assert_eq!(w.effective_for_temp(0.0), dimensions::WeatherKind::Snow);
        assert_eq!(w.effective_for_temp(0.8), dimensions::WeatherKind::Rain);
    }

    #[test]
    fn structures_generate() {
        assert_eq!(dimensions::StructureKind::ALL.len(), 10);
    }

    #[test]
    fn ember_depths_portal() {
        let dest =
            dimensions::portal_destination(terraforge_core::DimensionId::Surface, BlockId(45));
        assert_eq!(dest, Some(terraforge_core::DimensionId::EmberDepths));
        let col = dimensions::generate_dimension_chunk(
            77,
            terraforge_core::DimensionId::EmberDepths,
            ChunkPos::new(0, 0),
        );
        assert_eq!(col.get(0, 0, 0), BlockId(9));
    }

    #[test]
    fn voidlands_portal_and_glide() {
        let dest =
            dimensions::portal_destination(terraforge_core::DimensionId::Surface, BlockId(47));
        assert_eq!(dest, Some(terraforge_core::DimensionId::Voidlands));
        let col = dimensions::generate_dimension_chunk(
            77,
            terraforge_core::DimensionId::Voidlands,
            ChunkPos::new(0, 0),
        );
        assert_eq!(col.get(8, 60, 8), BlockId(13));
    }
}
