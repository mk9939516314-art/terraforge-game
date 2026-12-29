use bytemuck::{Pod, Zeroable};
use glam::Vec3;

pub const ENTITY_VERT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/entity.vert.spv"));
pub const ENTITY_FRAG_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/entity.frag.spv"));
pub const HUD_VERT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hud.vert.spv"));
pub const HUD_FRAG_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hud.frag.spv"));

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct EntityPushConstants {
    pub view_proj: [f32; 16],
    pub sun_dir: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct EntityVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Default, Clone)]
pub struct EntityMesh {
    pub vertices: Vec<EntityVertex>,
    pub indices: Vec<u32>,
}

impl EntityMesh {
    pub fn push_box(&mut self, center: Vec3, half: Vec3, yaw: f32, color: [f32; 4]) {
        let (s, c) = yaw.sin_cos();
        let rot =
            |v: Vec3| -> Vec3 { Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c) + center };
        let rot_n = |n: Vec3| -> [f32; 3] { [n.x * c - n.z * s, n.y, n.x * s + n.z * c] };

        let faces: [([Vec3; 4], Vec3); 6] = [
            // +X
            (
                [
                    Vec3::new(half.x, -half.y, -half.z),
                    Vec3::new(half.x, half.y, -half.z),
                    Vec3::new(half.x, half.y, half.z),
                    Vec3::new(half.x, -half.y, half.z),
                ],
                Vec3::X,
            ),
            // -X
            (
                [
                    Vec3::new(-half.x, -half.y, half.z),
                    Vec3::new(-half.x, half.y, half.z),
                    Vec3::new(-half.x, half.y, -half.z),
                    Vec3::new(-half.x, -half.y, -half.z),
                ],
                Vec3::NEG_X,
            ),
            // +Y
            (
                [
                    Vec3::new(-half.x, half.y, -half.z),
                    Vec3::new(-half.x, half.y, half.z),
                    Vec3::new(half.x, half.y, half.z),
                    Vec3::new(half.x, half.y, -half.z),
                ],
                Vec3::Y,
            ),
            // -Y
            (
                [
                    Vec3::new(-half.x, -half.y, half.z),
                    Vec3::new(-half.x, -half.y, -half.z),
                    Vec3::new(half.x, -half.y, -half.z),
                    Vec3::new(half.x, -half.y, half.z),
                ],
                Vec3::NEG_Y,
            ),
            // +Z
            (
                [
                    Vec3::new(-half.x, -half.y, half.z),
                    Vec3::new(half.x, -half.y, half.z),
                    Vec3::new(half.x, half.y, half.z),
                    Vec3::new(-half.x, half.y, half.z),
                ],
                Vec3::Z,
            ),
            // -Z
            (
                [
                    Vec3::new(half.x, -half.y, -half.z),
                    Vec3::new(-half.x, -half.y, -half.z),
                    Vec3::new(-half.x, half.y, -half.z),
                    Vec3::new(half.x, half.y, -half.z),
                ],
                Vec3::NEG_Z,
            ),
        ];

        for (corners, n) in faces {
            let base = self.vertices.len() as u32;
            let rn = rot_n(n);
            for p in corners {
                self.vertices.push(EntityVertex {
                    pos: rot(p).to_array(),
                    normal: rn,
                    color,
                });
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
        }
    }

    /// Appends an animated box-model creature (legs, torso, head, eyes) at `feet_pos`.
    pub fn push_creature(
        &mut self,
        feet_pos: Vec3,
        yaw: f32,
        walk_phase: f32,
        body_color: [f32; 4],
        head_color: [f32; 4],
        is_biped: bool,
    ) {
        let swing = walk_phase.sin() * 0.16;
        if is_biped {
            // Two legs
            self.push_box(
                feet_pos + Vec3::new(-0.14, 0.35 + swing.max(0.0) * 0.3, 0.0),
                Vec3::new(0.11, 0.35, 0.11),
                yaw,
                [0.25, 0.32, 0.45, 1.0],
            );
            self.push_box(
                feet_pos + Vec3::new(0.14, 0.35 + (-swing).max(0.0) * 0.3, 0.0),
                Vec3::new(0.11, 0.35, 0.11),
                yaw,
                [0.25, 0.32, 0.45, 1.0],
            );
            // Torso
            self.push_box(
                feet_pos + Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.26, 0.35, 0.15),
                yaw,
                body_color,
            );
            // Head
            self.push_box(
                feet_pos + Vec3::new(0.0, 1.58, 0.0),
                Vec3::new(0.22, 0.22, 0.22),
                yaw,
                head_color,
            );
        } else {
            // Quadruped: 4 animated legs + body + head
            let leg_offsets = [
                Vec3::new(-0.22, 0.25 + swing.max(0.0) * 0.2, -0.32),
                Vec3::new(0.22, 0.25 + (-swing).max(0.0) * 0.2, -0.32),
                Vec3::new(-0.22, 0.25 + (-swing).max(0.0) * 0.2, 0.32),
                Vec3::new(0.22, 0.25 + swing.max(0.0) * 0.2, 0.32),
            ];
            for off in leg_offsets {
                self.push_box(feet_pos + off, Vec3::new(0.1, 0.25, 0.1), yaw, head_color);
            }
            self.push_box(
                feet_pos + Vec3::new(0.0, 0.68, 0.0),
                Vec3::new(0.32, 0.24, 0.48),
                yaw,
                body_color,
            );
            let (s, c) = yaw.sin_cos();
            let head_off = Vec3::new(-0.52 * s, 0.85, 0.52 * c);
            self.push_box(
                feet_pos + head_off,
                Vec3::new(0.22, 0.22, 0.22),
                yaw,
                head_color,
            );
        }
    }

    /// Appends a first-person hand/held-block in world space near the camera's bottom-right.
    #[allow(clippy::too_many_arguments)]
    pub fn push_first_person_hand(
        &mut self,
        eye: Vec3,
        forward: Vec3,
        right: Vec3,
        up: Vec3,
        yaw: f32,
        swing: f32,
        held_color: [f32; 4],
    ) {
        let bob = (swing * 3.0).sin() * 0.025;
        let hand_pos = eye + forward * 0.58 + right * 0.34 - up * (0.28 + bob);
        self.push_box(hand_pos, Vec3::new(0.09, 0.09, 0.09), yaw + 0.4, held_color);
    }

    /// Appends a thin highlight frame around the targeted voxel block.
    pub fn push_target_highlight(&mut self, block_min: Vec3) {
        let c = block_min + Vec3::splat(0.5);
        self.push_box(c, Vec3::splat(0.506), 0.0, [0.98, 0.92, 0.35, 0.22]);
    }

    /// Appends blocky 3D clouds drifting across the sky like classic voxel sandboxes.
    pub fn push_sky_clouds(&mut self, player_pos: Vec3, time: f32) {
        let cloud_y = 116.0f32;
        let drift = (time * 0.6) % 64.0;
        let base_x = (player_pos.x / 32.0).floor() * 32.0;
        let base_z = (player_pos.z / 32.0).floor() * 32.0;
        for iz in -2..=2 {
            for ix in -2..=2 {
                if ((ix * 7 + iz * 13) & 3) == 0 {
                    let cx = base_x + ix as f32 * 24.0 + drift - 32.0;
                    let cz = base_z + iz as f32 * 24.0;
                    self.push_box(
                        Vec3::new(cx, cloud_y, cz),
                        Vec3::new(7.5, 1.4, 4.5),
                        0.0,
                        [0.97, 0.98, 1.0, 0.88],
                    );
                    self.push_box(
                        Vec3::new(cx + 4.0, cloud_y, cz + 3.5),
                        Vec3::new(4.5, 1.4, 3.0),
                        0.0,
                        [0.97, 0.98, 1.0, 0.88],
                    );
                }
            }
        }
    }

    /// Appends a translucent blue water block top surface at `pos`.
    pub fn push_water_surface(&mut self, x: f32, y: f32, z: f32) {
        let base = self.vertices.len() as u32;
        let col = [0.16, 0.46, 0.86, 0.72];
        let n = [0.0, 1.0, 0.0];
        let wy = y + 0.88;
        self.vertices.extend_from_slice(&[
            EntityVertex {
                pos: [x, wy, z],
                normal: n,
                color: col,
            },
            EntityVertex {
                pos: [x, wy, z + 1.0],
                normal: n,
                color: col,
            },
            EntityVertex {
                pos: [x + 1.0, wy, z + 1.0],
                normal: n,
                color: col,
            },
            EntityVertex {
                pos: [x + 1.0, wy, z],
                normal: n,
                color: col,
            },
        ]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
    }
}

#[derive(Debug, Default, Clone)]
pub struct HudBatch {
    pub vertices: Vec<HudVertex>,
    pub indices: Vec<u32>,
}

impl HudBatch {
    #[allow(clippy::too_many_arguments)]
    pub fn rect_px(&mut self, x: f32, y: f32, w: f32, h: f32, sw: f32, sh: f32, color: [f32; 4]) {
        let x0 = (x / sw) * 2.0 - 1.0;
        let x1 = ((x + w) / sw) * 2.0 - 1.0;
        let y0 = (y / sh) * 2.0 - 1.0;
        let y1 = ((y + h) / sh) * 2.0 - 1.0;
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&[
            HudVertex {
                pos: [x0, y0],
                color,
            },
            HudVertex {
                pos: [x1, y0],
                color,
            },
            HudVertex {
                pos: [x1, y1],
                color,
            },
            HudVertex {
                pos: [x0, y1],
                color,
            },
        ]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn border_px(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        t: f32,
        sw: f32,
        sh: f32,
        color: [f32; 4],
    ) {
        self.rect_px(x, y, w, t, sw, sh, color);
        self.rect_px(x, y + h - t, w, t, sw, sh, color);
        self.rect_px(x, y, t, h, sw, sh, color);
        self.rect_px(x + w - t, y, t, h, sw, sh, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_px(
        &mut self,
        mut x: f32,
        y: f32,
        scale: f32,
        text: &str,
        sw: f32,
        sh: f32,
        color: [f32; 4],
    ) {
        for ch in text.chars() {
            let rows = glyph_3x5(ch.to_ascii_uppercase());
            for (ry, row) in rows.iter().enumerate() {
                for rx in 0..3 {
                    if (row >> (2 - rx)) & 1 == 1 {
                        self.rect_px(
                            x + rx as f32 * scale,
                            y + ry as f32 * scale,
                            scale,
                            scale,
                            sw,
                            sh,
                            color,
                        );
                    }
                }
            }
            x += 4.0 * scale;
        }
    }
}

fn glyph_3x5(ch: char) -> [u8; 5] {
    match ch {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b011, 0b001],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        '!' => [0b010, 0b010, 0b010, 0b000, 0b010],
        _ => [0; 5],
    }
}
