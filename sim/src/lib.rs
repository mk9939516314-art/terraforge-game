pub mod circuitry;
pub mod creatures;
pub mod farming;
pub mod inventory;
pub mod meta;
pub mod physics;
pub mod session;
pub mod stations;
pub mod survival;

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
    use circuitry::{CircuitWorld, SignalComponent};
    use creatures::{CreatureEntity, CreatureKind, find_path_astar};
    use farming::{CropTile, RaidState, VillagerProfession};
    use glam::{IVec3, Vec3};
    use inventory::{CraftRecipe, Inventory, ItemStack, craft_from_inventory};
    use meta::{AchievementTracker, CommandResult, PlayerStats, execute_command};
    use physics::{PhysicsBody, mining_time_secs};
    use stations::{brew_elixir, repair_forge_combine};
    use survival::{GameRules, PlayerVitals, explosion_affected_blocks, spread_fluid};
    use terraforge_core::{BlockId, ItemId, SplitMix64};
    use terraforge_data::registry::{ContentRegistry, ToolKind};

    #[test]
    fn default_sim_config() {
        let cfg = SimConfig::default();
        assert_eq!(cfg.mode, GameMode::Survival);
        assert_eq!(cfg.difficulty, Difficulty::Normal);
    }

    #[test]
    fn physics_and_mining() {
        let mut body = PhysicsBody {
            position: Vec3::new(0.5, 12.0, 0.5),
            ..Default::default()
        };
        for _ in 0..40 {
            body.step(0.05, |p| p.y < 10);
        }
        assert!(body.on_ground);
        assert!((body.position.y - 10.0).abs() < 0.05);

        let reg = ContentRegistry::build_default();
        assert!(mining_time_secs(&reg, BlockId(9), ToolKind::Pickaxe, 5).is_none());
        let t_wood = mining_time_secs(&reg, BlockId(1), ToolKind::Pickaxe, 1).unwrap();
        let t_cobalt = mining_time_secs(&reg, BlockId(1), ToolKind::Pickaxe, 4).unwrap();
        assert!(t_cobalt < t_wood);
    }

    #[test]
    fn inventory_no_dupe_and_craft() {
        let mut inv = Inventory::default();
        inv.add_item(ItemId(4), 10, 64);
        assert_eq!(inv.total_count(ItemId(4)), 10);
        inv.transfer_slot(0, 1, 4, 64);
        assert_eq!(inv.total_count(ItemId(4)), 10);

        let recipe = CraftRecipe {
            id: "oak_planks",
            inputs: &[(ItemId(4), 1)],
            output: (ItemId(9), 4),
        };
        assert!(craft_from_inventory(&mut inv, &recipe, 64));
        assert_eq!(inv.total_count(ItemId(4)), 9);
        assert_eq!(inv.total_count(ItemId(9)), 4);
    }

    #[test]
    fn modes_and_rules() {
        let rules = GameRules::default();
        assert!(rules.do_daylight_cycle);
        let mut v = PlayerVitals::default();
        v.apply_damage(GameMode::Creative, Difficulty::Hard, 100.0, true);
        assert_eq!(v.health, 20.0);
        v.apply_damage(GameMode::Survival, Difficulty::Hard, 20.0, true);
        assert!(v.dead);
        assert!(!v.respawn(GameMode::Hardcore));
        assert!(v.respawn(GameMode::Survival));
    }

    #[test]
    fn survival_vitals() {
        let mut v = PlayerVitals::default();
        v.add_xp(50);
        assert!(v.xp_level >= 2);
        for _ in 0..310 {
            v.tick(GameMode::Survival, Difficulty::Normal, true, false);
        }
        assert!(v.health < 20.0);
    }

    #[test]
    fn fluids_fire_explosions() {
        let water = spread_fluid(&[IVec3::new(0, 5, 0)], 3, |p| p.y < 5);
        assert!(water.len() > 1);
        let blasted = explosion_affected_blocks(IVec3::ZERO, 2, |p| p == IVec3::ZERO);
        assert!(!blasted.contains(&IVec3::ZERO));
        assert!(blasted.contains(&IVec3::new(1, 0, 0)));
    }

    #[test]
    fn creature_registry_and_ai() {
        assert!(CreatureKind::ALL.len() >= 60);
        let mut mob = CreatureEntity::new(1, CreatureKind::DuskStalker, Vec3::new(10.0, 0.0, 0.0));
        assert!(mob.tick_ai(Vec3::ZERO, 64.0));
        assert_eq!(mob.ai, creatures::AiState::Chase);
        let path = find_path_astar(IVec3::ZERO, IVec3::new(4, 0, 0), 200, |p| p.y == 0);
        assert!(path.is_some());
    }

    #[test]
    fn farming_breeding_fishing_and_raids() {
        let mut crop = CropTile {
            stage: 0,
            hydrated: true,
            light: 12,
        };
        let mut rng = SplitMix64::new(9);
        for _ in 0..50 {
            crop.random_tick(&mut rng);
        }
        assert_eq!(crop.stage, 3);
        let _prof = VillagerProfession::Smith;
        let mut raid = RaidState::start(2);
        for _ in 0..12 {
            raid.defeat_raider();
        }
        assert!(!raid.active);
    }

    #[test]
    fn circuitry_deterministic() {
        let mut cw = CircuitWorld::default();
        cw.nodes
            .insert(IVec3::new(0, 0, 0), SignalComponent::Lever { on: true });
        cw.nodes
            .insert(IVec3::new(1, 0, 0), SignalComponent::Wire { power: 0 });
        cw.nodes
            .insert(IVec3::new(2, 0, 0), SignalComponent::Wire { power: 0 });
        cw.nodes.insert(
            IVec3::new(3, 0, 0),
            SignalComponent::Piston {
                sticky: false,
                extended: false,
            },
        );
        cw.tick();
        assert_eq!(
            cw.nodes.get(&IVec3::new(1, 0, 0)),
            Some(&SignalComponent::Wire { power: 15 })
        );
        assert_eq!(
            cw.nodes.get(&IVec3::new(3, 0, 0)),
            Some(&SignalComponent::Piston {
                sticky: false,
                extended: true
            })
        );
    }

    #[test]
    fn enchant_brew_repair() {
        let a = ItemStack {
            item: ItemId(400),
            count: 1,
            durability: 30,
        };
        let b = ItemStack {
            item: ItemId(400),
            count: 1,
            durability: 40,
        };
        let repaired = repair_forge_combine(a, b, 100).expect("combine");
        assert_eq!(repaired.durability, 80);
        assert!(brew_elixir(ItemId(10), ItemId(20), ItemId(30)).is_some());
    }

    #[test]
    fn boss_encounters() {
        let bosses: Vec<_> = CreatureKind::ALL.iter().filter(|c| c.is_boss()).collect();
        assert_eq!(bosses.len(), 3);
        let mut sovereign = CreatureEntity::new(99, CreatureKind::AstralSovereign, Vec3::ZERO);
        sovereign.health = 200.0;
        sovereign.tick_ai(Vec3::new(5.0, 0.0, 0.0), 128.0);
        assert_eq!(sovereign.boss_phase, 2);
    }

    #[test]
    fn commands_achievements_structures() {
        assert_eq!(
            execute_command("/gamemode creative"),
            CommandResult::SetMode(GameMode::Creative)
        );
        assert_eq!(
            execute_command("/tp 10 70 -5"),
            CommandResult::Teleport {
                x: 10,
                y: 70,
                z: -5
            }
        );
        let stats = PlayerStats {
            blocks_mined: 1,
            bosses_defeated: 1,
            ..Default::default()
        };
        let mut ach = AchievementTracker::default();
        ach.check_and_unlock(&stats);
        assert!(ach.unlocked.contains("sovereign_slayer"));
    }
}
