use crate::GameMode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PlayerStats {
    pub blocks_mined: u64,
    pub blocks_placed: u64,
    pub distance_walked: f64,
    pub creatures_defeated: u64,
    pub bosses_defeated: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct AchievementTracker {
    pub unlocked: HashSet<String>,
}

impl AchievementTracker {
    pub fn check_and_unlock(&mut self, stats: &PlayerStats) {
        if stats.blocks_mined >= 1 {
            self.unlocked.insert("first_harvest".to_owned());
        }
        if stats.bosses_defeated >= 1 {
            self.unlocked.insert("sovereign_slayer".to_owned());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandResult {
    SetMode(GameMode),
    Teleport { x: i32, y: i32, z: i32 },
    SetTime(u64),
    Unknown(String),
}

#[must_use]
pub fn execute_command(line: &str) -> CommandResult {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        ["/gamemode", "survival"] => CommandResult::SetMode(GameMode::Survival),
        ["/gamemode", "creative"] => CommandResult::SetMode(GameMode::Creative),
        ["/gamemode", "spectator"] => CommandResult::SetMode(GameMode::Spectator),
        ["/tp", xs, ys, zs] => {
            if let (Ok(x), Ok(y), Ok(z)) = (xs.parse(), ys.parse(), zs.parse()) {
                CommandResult::Teleport { x, y, z }
            } else {
                CommandResult::Unknown(line.to_owned())
            }
        }
        ["/time", "set", ts] => {
            if let Ok(t) = ts.parse() {
                CommandResult::SetTime(t)
            } else {
                CommandResult::Unknown(line.to_owned())
            }
        }
        _ => CommandResult::Unknown(line.to_owned()),
    }
}
