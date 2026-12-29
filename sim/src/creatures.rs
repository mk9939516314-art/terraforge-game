use glam::{IVec3, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BinaryHeap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CreatureKind {
    // Farm & Passive (10)
    MeadowCow,
    WoolyLamb,
    MudBoar,
    CluckHen,
    HoneyBee,
    PondDuck,
    ValleyGoat,
    MossTurtle,
    MeadowHare,
    SongBird,
    // Pets & Mounts (8)
    TimberWolf,
    LynxCat,
    EmberFox,
    SteppeSteed,
    DuneCamel,
    GlideStrider,
    PackMule,
    CaveHound,
    // Aquatic (8)
    RiverCarp,
    ReefSquid,
    GlowRay,
    AbyssalEel,
    CoralCrab,
    FrostSeal,
    KelpDolphin,
    MagmaEel,
    // Villagers & Golems (8)
    SettlerVillager,
    WanderingPeddler,
    IronSentinel,
    FrostSentinel,
    EmberSentinel,
    StoneGolem,
    MossGolem,
    ClockworkScout,
    // Nocturnal & Cave Monsters (16)
    DuskStalker,
    BoneArcher,
    BlightSpider,
    FuseCreeper,
    CaveWarden,
    MireSlime,
    ShadowBat,
    StoneMimic,
    RuinKnight,
    SandWraith,
    FrostStalker,
    BogWitch,
    PhantomMoth,
    EchoLurker,
    SporeHusk,
    RustBeetle,
    // Ember Depths & Voidlands (9)
    CinderImp,
    MagmaBrute,
    AshWraith,
    BasaltHound,
    EmberDrifter,
    VoidMite,
    AstralWatcher,
    StarSerpent,
    RiftStalker,
    // 3 Bosses
    DreadColossus,
    CinderMonarch,
    AstralSovereign,
}

impl CreatureKind {
    pub const ALL: [Self; 62] = [
        Self::MeadowCow,
        Self::WoolyLamb,
        Self::MudBoar,
        Self::CluckHen,
        Self::HoneyBee,
        Self::PondDuck,
        Self::ValleyGoat,
        Self::MossTurtle,
        Self::MeadowHare,
        Self::SongBird,
        Self::TimberWolf,
        Self::LynxCat,
        Self::EmberFox,
        Self::SteppeSteed,
        Self::DuneCamel,
        Self::GlideStrider,
        Self::PackMule,
        Self::CaveHound,
        Self::RiverCarp,
        Self::ReefSquid,
        Self::GlowRay,
        Self::AbyssalEel,
        Self::CoralCrab,
        Self::FrostSeal,
        Self::KelpDolphin,
        Self::MagmaEel,
        Self::SettlerVillager,
        Self::WanderingPeddler,
        Self::IronSentinel,
        Self::FrostSentinel,
        Self::EmberSentinel,
        Self::StoneGolem,
        Self::MossGolem,
        Self::ClockworkScout,
        Self::DuskStalker,
        Self::BoneArcher,
        Self::BlightSpider,
        Self::FuseCreeper,
        Self::CaveWarden,
        Self::MireSlime,
        Self::ShadowBat,
        Self::StoneMimic,
        Self::RuinKnight,
        Self::SandWraith,
        Self::FrostStalker,
        Self::BogWitch,
        Self::PhantomMoth,
        Self::EchoLurker,
        Self::SporeHusk,
        Self::RustBeetle,
        Self::CinderImp,
        Self::MagmaBrute,
        Self::AshWraith,
        Self::BasaltHound,
        Self::EmberDrifter,
        Self::VoidMite,
        Self::AstralWatcher,
        Self::StarSerpent,
        Self::RiftStalker,
        Self::DreadColossus,
        Self::CinderMonarch,
        Self::AstralSovereign,
    ];

    #[must_use]
    pub const fn max_health(self) -> f32 {
        match self {
            Self::DreadColossus => 250.0,
            Self::CinderMonarch => 350.0,
            Self::AstralSovereign => 500.0,
            Self::CaveWarden | Self::IronSentinel => 100.0,
            _ => 20.0,
        }
    }

    #[must_use]
    pub const fn is_boss(self) -> bool {
        matches!(
            self,
            Self::DreadColossus | Self::CinderMonarch | Self::AstralSovereign
        )
    }

    #[must_use]
    pub const fn is_hostile(self) -> bool {
        matches!(
            self,
            Self::DuskStalker
                | Self::BoneArcher
                | Self::BlightSpider
                | Self::FuseCreeper
                | Self::CaveWarden
                | Self::MireSlime
                | Self::RuinKnight
                | Self::SandWraith
                | Self::FrostStalker
                | Self::BogWitch
                | Self::EchoLurker
                | Self::SporeHusk
                | Self::CinderImp
                | Self::MagmaBrute
                | Self::AshWraith
                | Self::VoidMite
                | Self::AstralWatcher
                | Self::RiftStalker
                | Self::DreadColossus
                | Self::CinderMonarch
                | Self::AstralSovereign
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiState {
    Idle,
    Wander,
    Chase,
    Attack,
    Flee,
}

#[derive(Debug, Clone)]
pub struct CreatureEntity {
    pub id: u64,
    pub kind: CreatureKind,
    pub position: Vec3,
    pub health: f32,
    pub ai: AiState,
    pub tamed: bool,
    pub boss_phase: u8,
}

impl CreatureEntity {
    #[must_use]
    pub fn new(id: u64, kind: CreatureKind, position: Vec3) -> Self {
        Self {
            id,
            kind,
            position,
            health: kind.max_health(),
            ai: AiState::Idle,
            tamed: false,
            boss_phase: 1,
        }
    }

    pub fn tick_ai(&mut self, player_pos: Vec3, despawn_dist: f32) -> bool {
        let dist = self.position.distance(player_pos);
        if dist > despawn_dist && !self.tamed && !self.kind.is_boss() {
            return false; // Despawn
        }
        if self.kind.is_boss() && self.health < self.kind.max_health() * 0.5 {
            self.boss_phase = 2;
        }
        if self.kind.is_hostile() {
            if dist <= 2.2 {
                self.ai = AiState::Attack;
            } else if dist <= 24.0 {
                self.ai = AiState::Chase;
                let dir = (player_pos - self.position).normalize_or_zero();
                self.position += dir * 0.15;
            } else {
                self.ai = AiState::Wander;
            }
        }
        true
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Node {
    cost: i32,
    pos: IVec3,
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.cost.cmp(&self.cost)
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Bounded 3D grid A* pathfinder for creature navigation.
#[must_use]
pub fn find_path_astar(
    start: IVec3,
    goal: IVec3,
    max_expansions: usize,
    is_walkable: impl Fn(IVec3) -> bool,
) -> Option<Vec<IVec3>> {
    let mut heap = BinaryHeap::new();
    let mut came_from: HashMap<IVec3, IVec3> = HashMap::new();
    let mut g_score: HashMap<IVec3, i32> = HashMap::new();

    g_score.insert(start, 0);
    heap.push(Node {
        cost: (goal - start).abs().element_sum(),
        pos: start,
    });

    let mut expansions = 0;
    while let Some(Node { pos, .. }) = heap.pop() {
        if pos == goal {
            let mut path = vec![goal];
            let mut cur = goal;
            while let Some(&prev) = came_from.get(&cur) {
                path.push(prev);
                cur = prev;
            }
            path.reverse();
            return Some(path);
        }
        expansions += 1;
        if expansions > max_expansions {
            return None;
        }
        let cur_g = g_score[&pos];
        for d in [
            IVec3::X,
            IVec3::NEG_X,
            IVec3::Z,
            IVec3::NEG_Z,
            IVec3::new(1, 1, 0),
            IVec3::new(-1, 1, 0),
            IVec3::new(0, -1, 1),
        ] {
            let next = pos + d;
            if !is_walkable(next) {
                continue;
            }
            let ng = cur_g + 1;
            if ng < *g_score.get(&next).unwrap_or(&i32::MAX) {
                came_from.insert(next, pos);
                g_score.insert(next, ng);
                let h = (goal - next).abs().element_sum();
                heap.push(Node {
                    cost: ng + h,
                    pos: next,
                });
            }
        }
    }
    None
}
