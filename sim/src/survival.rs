use crate::{Difficulty, GameMode};
use glam::IVec3;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRules {
    pub do_daylight_cycle: bool,
    pub do_weather_cycle: bool,
    pub keep_inventory: bool,
    pub mob_griefing: bool,
    pub natural_regen: bool,
    pub pvp: bool,
}

impl Default for GameRules {
    fn default() -> Self {
        Self {
            do_daylight_cycle: true,
            do_weather_cycle: true,
            keep_inventory: false,
            mob_griefing: true,
            natural_regen: true,
            pvp: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatusKind {
    Regeneration,
    Swiftness,
    FireWard,
    NightSight,
    Strength,
    Poison,
    Hunger,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct StatusEffect {
    pub kind: StatusKind,
    pub ticks_remaining: u32,
    pub amplifier: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerVitals {
    pub health: f32,
    pub max_health: f32,
    pub hunger: f32,
    pub saturation: f32,
    pub armor: f32,
    pub air_ticks: u16,
    pub xp_points: u32,
    pub xp_level: u32,
    pub fire_ticks: u16,
    pub spawn_point: IVec3,
    pub dead: bool,
    pub effects: Vec<StatusEffect>,
}

impl Default for PlayerVitals {
    fn default() -> Self {
        Self {
            health: 20.0,
            max_health: 20.0,
            hunger: 20.0,
            saturation: 5.0,
            armor: 0.0,
            air_ticks: 300,
            xp_points: 0,
            xp_level: 0,
            fire_ticks: 0,
            spawn_point: IVec3::new(0, 70, 0),
            dead: false,
            effects: Vec::new(),
        }
    }
}

impl PlayerVitals {
    pub fn apply_damage(
        &mut self,
        mode: GameMode,
        difficulty: Difficulty,
        raw: f32,
        bypass_armor: bool,
    ) {
        if matches!(mode, GameMode::Creative | GameMode::Spectator) || self.dead {
            return;
        }
        let diff_mult = match difficulty {
            Difficulty::Peaceful => 0.0,
            Difficulty::Easy => 0.75,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.5,
        };
        let mitigated = if bypass_armor {
            raw * diff_mult
        } else {
            let reduction = (self.armor * 0.035).clamp(0.0, 0.8);
            raw * diff_mult * (1.0 - reduction)
        };
        self.health = (self.health - mitigated).max(0.0);
        if self.health <= 0.0 {
            self.dead = true;
        }
    }

    pub fn add_xp(&mut self, amount: u32) {
        self.xp_points += amount;
        while self.xp_points >= (self.xp_level + 1) * 15 {
            self.xp_points -= (self.xp_level + 1) * 15;
            self.xp_level += 1;
        }
    }

    pub fn tick(
        &mut self,
        mode: GameMode,
        difficulty: Difficulty,
        underwater: bool,
        in_fire: bool,
    ) {
        if self.dead {
            return;
        }
        if underwater {
            self.air_ticks = self.air_ticks.saturating_sub(1);
            if self.air_ticks == 0 {
                self.apply_damage(mode, difficulty, 1.0, true);
            }
        } else {
            self.air_ticks = (self.air_ticks + 4).min(300);
        }

        let fire_ward = self.effects.iter().any(|e| e.kind == StatusKind::FireWard);
        if in_fire && !fire_ward {
            self.fire_ticks = 80;
        }
        if self.fire_ticks > 0 {
            self.fire_ticks -= 1;
            if self.fire_ticks.is_multiple_of(20) && !fire_ward {
                self.apply_damage(mode, difficulty, 1.0, false);
            }
        }

        self.effects.retain_mut(|e| {
            e.ticks_remaining = e.ticks_remaining.saturating_sub(1);
            e.ticks_remaining > 0
        });
    }

    pub fn respawn(&mut self, mode: GameMode) -> bool {
        if mode == GameMode::Hardcore {
            return false; // Permadeath
        }
        self.health = self.max_health;
        self.hunger = 20.0;
        self.air_ticks = 300;
        self.fire_ticks = 0;
        self.dead = false;
        self.effects.clear();
        true
    }
}

/// Simple deterministic BFS fluid spread within a bounded local grid.
#[must_use]
pub fn spread_fluid(
    sources: &[IVec3],
    max_distance: i32,
    is_solid: impl Fn(IVec3) -> bool,
) -> Vec<IVec3> {
    let mut visited = std::collections::HashSet::new();
    let mut q = VecDeque::new();
    for &s in sources {
        visited.insert(s);
        q.push_back((s, 0));
    }
    let mut out = Vec::new();
    while let Some((pos, dist)) = q.pop_front() {
        out.push(pos);
        if dist >= max_distance {
            continue;
        }
        let down = pos + IVec3::NEG_Y;
        if !is_solid(down) && visited.insert(down) {
            q.push_back((down, dist + 1));
            continue;
        }
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let next = pos + d;
            if !is_solid(next) && visited.insert(next) {
                q.push_back((next, dist + 1));
            }
        }
    }
    out
}

/// Computes blocks destroyed by an explosion of `radius` at `center`.
#[must_use]
pub fn explosion_affected_blocks(
    center: IVec3,
    radius: i32,
    blast_resistant: impl Fn(IVec3) -> bool,
) -> Vec<IVec3> {
    let mut destroyed = Vec::new();
    for dy in -radius..=radius {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy + dz * dz <= radius * radius {
                    let p = center + IVec3::new(dx, dy, dz);
                    if !blast_resistant(p) {
                        destroyed.push(p);
                    }
                }
            }
        }
    }
    destroyed
}
