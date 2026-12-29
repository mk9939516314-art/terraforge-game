use crate::ChunkColumn;
use crate::biome::{BiomeId, classify_surface_biome};
use crate::noise::{fbm_2d, value_noise_3d};
use terraforge_core::{BlockId, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkPos, SplitMix64};

pub const SEA_LEVEL_IDX: usize = 127; // Y = 63

/// Generates a deterministic 16x384x16 chunk column for the Verdant Surface.
#[must_use]
pub fn generate_surface_chunk(seed: u64, pos: ChunkPos) -> ChunkColumn {
    let mut col = ChunkColumn::new_empty(pos);
    let base_wx = pos.x * CHUNK_WIDTH as i32;
    let base_wz = pos.z * CHUNK_WIDTH as i32;

    for lz in 0..CHUNK_WIDTH {
        for lx in 0..CHUNK_WIDTH {
            let wx = (base_wx + lx as i32) as f32;
            let wz = (base_wz + lz as i32) as f32;

            let cont = fbm_2d(seed.wrapping_add(1), wx * 0.003, wz * 0.003, 4);
            let temp = fbm_2d(seed.wrapping_add(2), wx * 0.002, wz * 0.002, 3);
            let hum = fbm_2d(seed.wrapping_add(3), wx * 0.002, wz * 0.002, 3);
            let peaks = fbm_2d(seed.wrapping_add(4), wx * 0.008, wz * 0.008, 4);
            let weird = fbm_2d(seed.wrapping_add(5), wx * 0.004, wz * 0.004, 3);

            let biome = classify_surface_biome(cont, temp, hum, peaks, weird);
            col.set_biome(lx, lz, biome);

            let height_offset = (cont * 28.0 + peaks * 22.0) as i32;
            let surface_y = (SEA_LEVEL_IDX as i32 + 4 + height_offset)
                .clamp(16, CHUNK_HEIGHT as i32 - 32) as usize;

            for y in 0..CHUNK_HEIGHT {
                if y == 0 {
                    col.set(lx, y, lz, BlockId(9)); // Bedrock
                    continue;
                }
                if y <= surface_y {
                    // 3D noise caves & ravines
                    if y > 4 && y < surface_y.saturating_sub(2) {
                        let cave = value_noise_3d(
                            seed.wrapping_add(99),
                            wx * 0.05,
                            y as f32 * 0.07,
                            wz * 0.05,
                        );
                        let ravine =
                            fbm_2d(seed.wrapping_add(101), wx * 0.015, wz * 0.015, 2).abs();
                        if cave > 0.56 || (ravine < 0.025 && y > 40) {
                            if y <= 11 {
                                col.set(lx, y, lz, BlockId(12)); // Lava pool
                            }
                            continue;
                        }
                    }

                    let id = if y == surface_y {
                        if surface_y < SEA_LEVEL_IDX {
                            BlockId(4) // Underwater sand
                        } else {
                            biome.surface_block()
                        }
                    } else if y + 3 >= surface_y {
                        BlockId(3) // Loam
                    } else if (lx + y + lz) % 19 == 0 && y < 110 {
                        BlockId(7) // Copper ore
                    } else {
                        BlockId(1) // Stone
                    };
                    col.set(lx, y, lz, id);
                } else if y <= SEA_LEVEL_IDX {
                    col.set(lx, y, lz, BlockId(8)); // Water
                }
            }

            // Deterministic tree placement on surface turf
            if surface_y > SEA_LEVEL_IDX + 1
                && lx > 2
                && lx < 13
                && lz > 2
                && lz < 13
                && biome.surface_block() == BlockId(2)
            {
                let mut rng = SplitMix64::new(
                    seed ^ ((base_wx + lx as i32) as u64).wrapping_mul(0x9E37_79B9)
                        ^ ((base_wz + lz as i32) as u64).wrapping_mul(0xBF58_476D),
                );
                let density = if matches!(
                    biome,
                    BiomeId::WhisperingWoods
                        | BiomeId::BirchGlade
                        | BiomeId::EmeraldJungle
                        | BiomeId::AncientPinewood
                ) {
                    23
                } else {
                    43
                };
                if rng.next_u64().is_multiple_of(density) {
                    for ty in 1..=4 {
                        col.set(lx, surface_y + ty, lz, BlockId(5));
                    }
                    for dy in 4..=6 {
                        let r: i32 = if dy == 6 { 1 } else { 2 };
                        for dz in -r..=r {
                            for dx in -r..=r {
                                if dx == 0 && dz == 0 && dy < 6 {
                                    continue;
                                }
                                let tx = (lx as i32 + dx) as usize;
                                let tz = (lz as i32 + dz) as usize;
                                col.set(tx, surface_y + dy, tz, BlockId(6));
                            }
                        }
                    }
                }
            }
        }
    }

    col
}
