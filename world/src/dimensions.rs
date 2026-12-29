use crate::ChunkColumn;
use crate::noise::fbm_2d;
use serde::{Deserialize, Serialize};
use terraforge_core::{BlockId, CHUNK_WIDTH, ChunkPos, DimensionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherKind {
    Clear,
    Rain,
    Thunder,
    Snow,
}

#[derive(Debug, Clone, Copy)]
pub struct WeatherState {
    pub kind: WeatherKind,
    pub ticks_remaining: u32,
}

impl WeatherState {
    #[must_use]
    pub fn effective_for_temp(&self, temp: f32) -> WeatherKind {
        match self.kind {
            WeatherKind::Rain if temp < 0.15 => WeatherKind::Snow,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureKind {
    HomesteadVillage,
    AbandonedMine,
    StoneCrypt,
    DesertSanctum,
    Watchtower,
    SunkenWreck,
    SeaShrine,
    EmberBastion,
    UmbraCitadel,
    PortalStronghold,
}

impl StructureKind {
    pub const ALL: [Self; 10] = [
        Self::HomesteadVillage,
        Self::AbandonedMine,
        Self::StoneCrypt,
        Self::DesertSanctum,
        Self::Watchtower,
        Self::SunkenWreck,
        Self::SeaShrine,
        Self::EmberBastion,
        Self::UmbraCitadel,
        Self::PortalStronghold,
    ];
}

#[must_use]
pub fn generate_dimension_chunk(seed: u64, dim: DimensionId, pos: ChunkPos) -> ChunkColumn {
    let mut col = ChunkColumn::new_empty(pos);
    let base_wx = pos.x * CHUNK_WIDTH as i32;
    let base_wz = pos.z * CHUNK_WIDTH as i32;

    match dim {
        DimensionId::Surface => crate::terrain::generate_surface_chunk(seed, pos),
        DimensionId::EmberDepths => {
            for z in 0..CHUNK_WIDTH {
                for x in 0..CHUNK_WIDTH {
                    let wx = (base_wx + x as i32) as f32;
                    let wz = (base_wz + z as i32) as f32;
                    let floor_h =
                        (40.0 + fbm_2d(seed + 7, wx * 0.02, wz * 0.02, 3) * 18.0) as usize;
                    for y in 0..=floor_h {
                        col.set(x, y, z, if y == 0 { BlockId(9) } else { BlockId(1) });
                    }
                    // Ceiling bedrock + basalt roof
                    for y in 230..256 {
                        col.set(x, y, z, if y == 255 { BlockId(9) } else { BlockId(1) });
                    }
                    if floor_h < 35 {
                        for y in (floor_h + 1)..=35 {
                            col.set(x, y, z, BlockId(12)); // Magma sea
                        }
                    }
                }
            }
            col
        }
        DimensionId::Voidlands => {
            for z in 0..CHUNK_WIDTH {
                for x in 0..CHUNK_WIDTH {
                    let wx = (base_wx + x as i32) as f32;
                    let wz = (base_wz + z as i32) as f32;
                    let island = fbm_2d(seed + 13, wx * 0.025, wz * 0.025, 3);
                    if island > 0.05 || (pos.x == 0 && pos.z == 0) {
                        for y in 58..=66 {
                            col.set(x, y, z, BlockId(13)); // Astral / Lumina island stone
                        }
                    }
                }
            }
            col
        }
    }
}

#[must_use]
pub fn portal_destination(current: DimensionId, portal_block: BlockId) -> Option<DimensionId> {
    match (current, portal_block.0) {
        (DimensionId::Surface, 45) => Some(DimensionId::EmberDepths), // ignition_gate_portal
        (DimensionId::EmberDepths, 45) => Some(DimensionId::Surface),
        (DimensionId::Surface, 47) => Some(DimensionId::Voidlands), // starlight_arch_portal
        (DimensionId::Voidlands, 47) => Some(DimensionId::Surface),
        _ => None,
    }
}
