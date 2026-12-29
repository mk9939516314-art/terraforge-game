use serde::{Deserialize, Serialize};
use terraforge_core::BlockId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BiomeId {
    SunlitPlains = 0,
    WhisperingWoods = 1,
    BirchGlade = 2,
    AncientPinewood = 3,
    GoldenDunes = 4,
    RedMesa = 5,
    FrostTundra = 6,
    GlacialPeaks = 7,
    MistyFen = 8,
    EmeraldJungle = 9,
    AcaciaSteppe = 10,
    DeepOcean = 11,
    CoralShallows = 12,
    FrozenSea = 13,
    WindingRiver = 14,
    PebbleShore = 15,
    FungalIsle = 16,
    BasaltBadlands = 17,
    BlossomGrove = 18,
    LushCavern = 19,
    CrystalGrotto = 20,
    DeepUmbra = 21,
    CinderWastes = 22,
    MagmaBasin = 23,
    AshwoodGrove = 24,
    VoidSpire = 25,
    AstralFlats = 26,
    ShatteredIsles = 27,
}

impl BiomeId {
    pub const ALL: [BiomeId; 28] = [
        Self::SunlitPlains,
        Self::WhisperingWoods,
        Self::BirchGlade,
        Self::AncientPinewood,
        Self::GoldenDunes,
        Self::RedMesa,
        Self::FrostTundra,
        Self::GlacialPeaks,
        Self::MistyFen,
        Self::EmeraldJungle,
        Self::AcaciaSteppe,
        Self::DeepOcean,
        Self::CoralShallows,
        Self::FrozenSea,
        Self::WindingRiver,
        Self::PebbleShore,
        Self::FungalIsle,
        Self::BasaltBadlands,
        Self::BlossomGrove,
        Self::LushCavern,
        Self::CrystalGrotto,
        Self::DeepUmbra,
        Self::CinderWastes,
        Self::MagmaBasin,
        Self::AshwoodGrove,
        Self::VoidSpire,
        Self::AstralFlats,
        Self::ShatteredIsles,
    ];

    #[must_use]
    pub const fn surface_block(self) -> BlockId {
        match self {
            Self::GoldenDunes | Self::CoralShallows | Self::PebbleShore => BlockId(4), // Sand
            Self::RedMesa | Self::BasaltBadlands | Self::DeepUmbra => BlockId(1),      // Stone
            _ => BlockId(2),                                                           // Turf
        }
    }

    #[must_use]
    pub const fn base_temperature(self) -> f32 {
        match self {
            Self::FrostTundra | Self::GlacialPeaks | Self::FrozenSea => -0.5,
            Self::GoldenDunes | Self::RedMesa | Self::AcaciaSteppe | Self::CinderWastes => 1.8,
            Self::EmeraldJungle | Self::MistyFen => 1.1,
            _ => 0.7,
        }
    }
}

#[must_use]
pub fn classify_surface_biome(
    continentalness: f32,
    temperature: f32,
    humidity: f32,
    peaks: f32,
    weirdness: f32,
) -> BiomeId {
    if continentalness < -0.35 {
        if temperature < -0.3 {
            return BiomeId::FrozenSea;
        }
        return if continentalness < -0.55 {
            BiomeId::DeepOcean
        } else {
            BiomeId::CoralShallows
        };
    }
    if continentalness < -0.22 {
        return BiomeId::PebbleShore;
    }
    if weirdness.abs() < 0.04 {
        return BiomeId::WindingRiver;
    }
    if weirdness > 0.65 {
        return BiomeId::FungalIsle;
    }
    if peaks > 0.55 {
        return if temperature < 0.0 {
            BiomeId::GlacialPeaks
        } else {
            BiomeId::BasaltBadlands
        };
    }
    if temperature < -0.25 {
        return if humidity > 0.1 {
            BiomeId::AncientPinewood
        } else {
            BiomeId::FrostTundra
        };
    }
    if temperature > 0.35 {
        if humidity < -0.15 {
            return if peaks > 0.2 {
                BiomeId::RedMesa
            } else {
                BiomeId::GoldenDunes
            };
        }
        if humidity > 0.3 {
            return BiomeId::EmeraldJungle;
        }
        return BiomeId::AcaciaSteppe;
    }
    if humidity > 0.35 {
        return BiomeId::MistyFen;
    }
    if humidity > 0.1 {
        return if weirdness > 0.25 {
            BiomeId::BlossomGrove
        } else if weirdness < -0.2 {
            BiomeId::BirchGlade
        } else {
            BiomeId::WhisperingWoods
        };
    }
    BiomeId::SunlitPlains
}
