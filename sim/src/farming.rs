use serde::{Deserialize, Serialize};
use terraforge_core::{ItemId, SplitMix64};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VillagerProfession {
    Farmer,
    Smith,
    Librarian,
    Alchemist,
    Armorer,
    Cartographer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeOffer {
    pub cost_item: ItemId,
    pub cost_count: u8,
    pub reward_item: ItemId,
    pub reward_count: u8,
    pub max_uses: u32,
    pub uses: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CropTile {
    pub stage: u8, // 0..=3
    pub hydrated: bool,
    pub light: u8,
}

impl CropTile {
    pub fn random_tick(&mut self, rng: &mut SplitMix64) {
        if self.stage < 3 && self.light >= 9 {
            let chance = if self.hydrated { 3 } else { 7 };
            if rng.next_u64().is_multiple_of(chance) {
                self.stage += 1;
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaidState {
    pub active: bool,
    pub wave: u8,
    pub max_waves: u8,
    pub raiders_remaining: u16,
}

impl RaidState {
    #[must_use]
    pub fn start(waves: u8) -> Self {
        Self {
            active: true,
            wave: 1,
            max_waves: waves,
            raiders_remaining: 4,
        }
    }

    pub fn defeat_raider(&mut self) {
        self.raiders_remaining = self.raiders_remaining.saturating_sub(1);
        if self.raiders_remaining == 0 {
            if self.wave < self.max_waves {
                self.wave += 1;
                self.raiders_remaining = 4 + u16::from(self.wave) * 2;
            } else {
                self.active = false;
            }
        }
    }
}
