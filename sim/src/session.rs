use crate::creatures::{CreatureEntity, CreatureKind};
use crate::inventory::{CraftRecipe, Inventory, craft_from_inventory};
use crate::physics::{Aabb, PhysicsBody};
use crate::survival::PlayerVitals;
use crate::{Difficulty, GameMode};
use glam::{IVec3, Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use terraforge_core::{BlockId, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkPos, ItemId, MIN_Y, SplitMix64};
use terraforge_world::ChunkColumn;
use terraforge_world::lighting::compute_chunk_lighting;
use terraforge_world::terrain::generate_surface_chunk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiScreenMode {
    Title,
    Playing,
    Inventory,
}

#[derive(Debug, Clone, Copy)]
pub struct RaycastHit {
    pub block: IVec3,
    pub place_pos: IVec3,
    pub block_id: BlockId,
}

pub struct GameSession {
    pub seed: u64,
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub ui_mode: UiScreenMode,
    pub chunks: HashMap<ChunkPos, ChunkColumn>,
    pub dirty_chunks: HashSet<ChunkPos>,
    pub player: PhysicsBody,
    pub vitals: PlayerVitals,
    pub inventory: Inventory,
    pub creatures: Vec<CreatureEntity>,
    pub yaw: f32,
    pub pitch: f32,
    pub world_time: f32,
    pub swing_timer: f32,
    pub move_input: Vec2,
    pub view_radius: i32,
    rng: SplitMix64,
}

impl GameSession {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            seed,
            mode: GameMode::Survival,
            difficulty: Difficulty::Normal,
            ui_mode: UiScreenMode::Playing,
            chunks: HashMap::new(),
            dirty_chunks: HashSet::new(),
            player: PhysicsBody::default(),
            vitals: PlayerVitals::default(),
            inventory: Inventory::default(),
            creatures: Vec::new(),
            yaw: 0.4,
            pitch: -0.15,
            world_time: 0.2,
            swing_timer: 0.0,
            move_input: Vec2::ZERO,
            view_radius: 2, // 5x5 chunks = 80x80 blocks live around player
            rng: SplitMix64::new(seed ^ 0x51A7_9001),
        };

        // Starter hotbar items (blocks & tools)
        s.inventory.add_item(ItemId(9), 16, 64); // Oakwood Planks
        s.inventory.add_item(ItemId(1), 16, 64); // Stone
        s.inventory.add_item(ItemId(2), 16, 64); // Turf
        s.inventory.add_item(ItemId(4), 8, 64); // Oakwood Log
        s.inventory.add_item(ItemId(10), 8, 64); // Ember Torch

        s.stream_chunks_around_player();

        // Spawn player on solid ground at (8, surface, 8)
        let spawn_y = s.find_surface_y(8, 8) as f32 + 1.0;
        s.player.position = Vec3::new(8.5, spawn_y, 8.5);
        s.vitals.spawn_point = IVec3::new(8, spawn_y as i32, 8);

        // Spawn initial farm & nocturnal creatures around player
        s.spawn_nearby_creatures();
        s
    }

    pub fn stream_chunks_around_player(&mut self) {
        let center = ChunkPos::from_world_pos(
            self.player.position.x.floor() as i32,
            self.player.position.z.floor() as i32,
        );
        for dz in -self.view_radius..=self.view_radius {
            for dx in -self.view_radius..=self.view_radius {
                let pos = ChunkPos::new(center.x + dx, center.z + dz);
                if !self.chunks.contains_key(&pos) {
                    let mut col = generate_surface_chunk(self.seed, pos);
                    compute_chunk_lighting(&mut col);
                    self.chunks.insert(pos, col);
                    self.dirty_chunks.insert(pos);
                }
            }
        }
    }

    fn spawn_nearby_creatures(&mut self) {
        let kinds = [
            CreatureKind::MeadowCow,
            CreatureKind::WoolyLamb,
            CreatureKind::MudBoar,
            CreatureKind::TimberWolf,
            CreatureKind::DuskStalker,
            CreatureKind::SettlerVillager,
        ];
        for i in 0..12 {
            let angle = (i as f32) * 0.52;
            let dist = 7.0 + (i % 4) as f32 * 4.5;
            let wx = (self.player.position.x + angle.cos() * dist).round() as i32;
            let wz = (self.player.position.z + angle.sin() * dist).round() as i32;
            let wy = self.find_surface_y(wx, wz) as f32 + 1.0;
            let kind = kinds[i % kinds.len()];
            self.creatures.push(CreatureEntity::new(
                (i + 1) as u64,
                kind,
                Vec3::new(wx as f32 + 0.5, wy, wz as f32 + 0.5),
            ));
        }
    }

    #[must_use]
    pub fn block_at_world(&self, p: IVec3) -> BlockId {
        let y_idx = p.y - MIN_Y;
        if y_idx < 0 || y_idx >= CHUNK_HEIGHT as i32 {
            return BlockId::AIR;
        }
        let cp = ChunkPos::from_world_pos(p.x, p.z);
        let Some(col) = self.chunks.get(&cp) else {
            return BlockId::AIR;
        };
        let lx = p.x.rem_euclid(CHUNK_WIDTH as i32) as usize;
        let lz = p.z.rem_euclid(CHUNK_WIDTH as i32) as usize;
        col.get(lx, y_idx as usize, lz)
    }

    pub fn set_block_world(&mut self, p: IVec3, id: BlockId) {
        let y_idx = p.y - MIN_Y;
        if y_idx < 0 || y_idx >= CHUNK_HEIGHT as i32 {
            return;
        }
        let cp = ChunkPos::from_world_pos(p.x, p.z);
        if let Some(col) = self.chunks.get_mut(&cp) {
            let lx = p.x.rem_euclid(CHUNK_WIDTH as i32) as usize;
            let lz = p.z.rem_euclid(CHUNK_WIDTH as i32) as usize;
            col.set(lx, y_idx as usize, lz, id);
            compute_chunk_lighting(col);
            self.dirty_chunks.insert(cp);
        }
    }

    #[must_use]
    pub fn is_solid_world(&self, p: IVec3) -> bool {
        let b = self.block_at_world(p);
        b != BlockId::AIR && b != BlockId(8)
    }

    #[must_use]
    pub fn find_surface_y(&self, wx: i32, wz: i32) -> i32 {
        for y in (0..220).rev() {
            if self.is_solid_world(IVec3::new(wx, y, wz)) {
                return y;
            }
        }
        68
    }

    #[must_use]
    pub fn camera_eye(&self) -> Vec3 {
        self.player.position + Vec3::new(0.0, 1.62, 0.0)
    }

    #[must_use]
    pub fn camera_forward(&self) -> Vec3 {
        Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        )
        .normalize()
    }

    #[must_use]
    pub fn raycast(&self, max_dist: f32) -> Option<RaycastHit> {
        let origin = self.camera_eye();
        let dir = self.camera_forward();
        let mut prev = origin.floor().as_ivec3();
        let steps = (max_dist / 0.08) as i32;
        for i in 1..=steps {
            let pos = (origin + dir * (i as f32 * 0.08)).floor().as_ivec3();
            if pos != prev {
                let b = self.block_at_world(pos);
                if b != BlockId::AIR && b != BlockId(8) {
                    return Some(RaycastHit {
                        block: pos,
                        place_pos: prev,
                        block_id: b,
                    });
                }
                prev = pos;
            }
        }
        None
    }

    pub fn mine_targeted(&mut self) -> bool {
        self.swing_timer = 0.25;
        if let Some(hit) = self.raycast(5.5)
            && hit.block_id != BlockId(9)
        {
            self.set_block_world(hit.block, BlockId::AIR);
            // Drop block item into inventory (ItemId matches BlockId - 1 for core blocks)
            let item_id = ItemId(hit.block_id.0.saturating_sub(1));
            self.inventory.add_item(item_id, 1, 64);
            self.vitals.add_xp(1);
            return true;
        }
        false
    }

    pub fn place_selected(&mut self) -> bool {
        self.swing_timer = 0.25;
        let slot = self.inventory.selected_hotbar.min(8);
        let Some(stack) = self.inventory.slots[slot] else {
            return false;
        };
        let Some(hit) = self.raycast(5.5) else {
            return false;
        };
        let player_box = Aabb::from_feet(
            self.player.position,
            self.player.half_width,
            self.player.height,
        );
        let block_box = Aabb {
            min: hit.place_pos.as_vec3(),
            max: hit.place_pos.as_vec3() + Vec3::ONE,
        };
        if player_box.intersects(&block_box) {
            return false;
        }
        let block_id = BlockId(stack.item.0 + 1);
        self.set_block_world(hit.place_pos, block_id);
        if let Some(st) = &mut self.inventory.slots[slot] {
            st.count = st.count.saturating_sub(1);
            if st.count == 0 {
                self.inventory.slots[slot] = None;
            }
        }
        true
    }

    pub fn craft_quick(&mut self, recipe_idx: usize) -> bool {
        let recipes = [
            CraftRecipe {
                id: "planks",
                inputs: &[(ItemId(4), 1)],
                output: (ItemId(9), 4),
            },
            CraftRecipe {
                id: "torches",
                inputs: &[(ItemId(9), 1)],
                output: (ItemId(10), 4),
            },
            CraftRecipe {
                id: "stone_brick",
                inputs: &[(ItemId(0), 2)],
                output: (ItemId(9), 2),
            },
        ];
        if let Some(r) = recipes.get(recipe_idx) {
            craft_from_inventory(&mut self.inventory, r, 64)
        } else {
            false
        }
    }

    pub fn jump(&mut self) {
        if self.player.on_ground {
            self.player.velocity.y = 9.2;
            self.player.on_ground = false;
        }
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.min(0.05);
        self.world_time += dt * 0.01;
        self.swing_timer = (self.swing_timer - dt).max(0.0);

        if self.ui_mode != UiScreenMode::Playing {
            return;
        }

        let fwd_xz = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()).normalize_or_zero();
        let right_xz = Vec3::new(-self.yaw.cos(), 0.0, self.yaw.sin()).normalize_or_zero();
        let wish = fwd_xz * (-self.move_input.y) + right_xz * self.move_input.x;
        let speed = 5.4;
        self.player.velocity.x = wish.x * speed;
        self.player.velocity.z = wish.z * speed;

        // Snapshot solid lookup via local copy to satisfy closure borrow
        let pos_before = self.player.position;
        let min_y = MIN_Y;
        let chunks = &self.chunks;
        let is_solid = |p: IVec3| -> bool {
            let y_idx = p.y - min_y;
            if y_idx < 0 || y_idx >= CHUNK_HEIGHT as i32 {
                return false;
            }
            let cp = ChunkPos::from_world_pos(p.x, p.z);
            let Some(col) = chunks.get(&cp) else {
                return false;
            };
            let lx = p.x.rem_euclid(CHUNK_WIDTH as i32) as usize;
            let lz = p.z.rem_euclid(CHUNK_WIDTH as i32) as usize;
            let b = col.get(lx, y_idx as usize, lz);
            b != BlockId::AIR && b != BlockId(8)
        };
        self.player.step(dt, is_solid);

        // Auto-step 1 block if blocked horizontally on ground
        if (self.player.position.x == pos_before.x || self.player.position.z == pos_before.z)
            && self.move_input.length_squared() > 0.1
            && self.player.on_ground
        {
            self.player.velocity.y = 6.2;
        }

        self.stream_chunks_around_player();

        // Update creatures gently
        let ppos = self.player.position;
        for c in &mut self.creatures {
            if self.rng.next_u64().is_multiple_of(120) {
                let dx = self.rng.next_f32() * 2.0 - 1.0;
                let dz = self.rng.next_f32() * 2.0 - 1.0;
                c.position.x += dx * 0.4;
                c.position.z += dz * 0.4;
            }
            c.tick_ai(ppos, 96.0);
        }
    }
}
