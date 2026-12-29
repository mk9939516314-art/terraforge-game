use glam::{IVec3, Vec3};
use terraforge_core::BlockId;
use terraforge_data::registry::{ContentRegistry, ToolKind};

#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    #[must_use]
    pub fn from_feet(feet: Vec3, half_width: f32, height: f32) -> Self {
        Self {
            min: Vec3::new(feet.x - half_width, feet.y, feet.z - half_width),
            max: Vec3::new(feet.x + half_width, feet.y + height, feet.z + half_width),
        }
    }

    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }
}

#[derive(Debug, Clone)]
pub struct PhysicsBody {
    pub position: Vec3, // feet position
    pub velocity: Vec3,
    pub on_ground: bool,
    pub half_width: f32,
    pub height: f32,
}

impl Default for PhysicsBody {
    fn default() -> Self {
        Self {
            position: Vec3::new(8.0, 70.0, 8.0),
            velocity: Vec3::ZERO,
            on_ground: false,
            half_width: 0.3,
            height: 1.8,
        }
    }
}

impl PhysicsBody {
    pub fn step<F: Fn(IVec3) -> bool>(&mut self, dt: f32, is_solid: F) {
        self.velocity.y -= 28.0 * dt; // Gravity
        self.velocity.y = self.velocity.y.max(-50.0);

        let delta = self.velocity * dt;
        // Resolve Y then X then Z
        self.position.y += delta.y;
        self.on_ground = false;
        if self.collides(&is_solid) {
            self.position.y -= delta.y;
            if delta.y < 0.0 {
                self.on_ground = true;
            }
            self.velocity.y = 0.0;
        }

        self.position.x += delta.x;
        if self.collides(&is_solid) {
            self.position.x -= delta.x;
            self.velocity.x = 0.0;
        }

        self.position.z += delta.z;
        if self.collides(&is_solid) {
            self.position.z -= delta.z;
            self.velocity.z = 0.0;
        }
    }

    fn collides<F: Fn(IVec3) -> bool>(&self, is_solid: &F) -> bool {
        let box_a = Aabb::from_feet(self.position, self.half_width, self.height);
        let min_b = box_a.min.floor().as_ivec3();
        let max_b = (box_a.max - Vec3::splat(1e-4)).floor().as_ivec3();
        for y in min_b.y..=max_b.y {
            for z in min_b.z..=max_b.z {
                for x in min_b.x..=max_b.x {
                    if is_solid(IVec3::new(x, y, z)) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Computes seconds required to mine a block given tool kind & tier. `None` = unbreakable.
#[must_use]
pub fn mining_time_secs(
    reg: &ContentRegistry,
    block_id: BlockId,
    held_tool: ToolKind,
    held_tier: u8,
) -> Option<f32> {
    let def = reg.blocks.get(block_id.0 as usize)?;
    if def.hardness < 0.0 {
        return None; // Bedrock
    }
    let can_harvest = def.min_tool_tier == 0
        || (held_tool == def.preferred_tool && held_tier >= def.min_tool_tier);
    let speed_mult = if held_tool == def.preferred_tool && held_tool != ToolKind::None {
        1.0 + held_tier as f32 * 1.5
    } else {
        1.0
    };
    let base = def.hardness * if can_harvest { 1.5 } else { 5.0 };
    Some((base / speed_mult).max(0.05))
}
