use serde::{Deserialize, Serialize};

pub const TICKS_PER_SECOND: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
    Hardcore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

#[derive(Debug, Clone)]
pub struct SimConfig {
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub tick: u64,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            mode: GameMode::Survival,
            difficulty: Difficulty::Normal,
            tick: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sim_config() {
        let cfg = SimConfig::default();
        assert_eq!(cfg.mode, GameMode::Survival);
        assert_eq!(cfg.difficulty, Difficulty::Normal);
    }
}
