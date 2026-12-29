use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TouchButtonRect {
    pub center: [f32; 2],
    pub radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TouchLayout {
    pub joystick: TouchButtonRect,
    pub jump: TouchButtonRect,
    pub crouch: TouchButtonRect,
    pub interact: TouchButtonRect,
    pub attack: TouchButtonRect,
    pub look_sensitivity: f32,
    pub hold_break_secs: f32,
}

impl Default for TouchLayout {
    fn default() -> Self {
        Self {
            joystick: TouchButtonRect {
                center: [0.16, 0.72],
                radius: 0.12,
            },
            jump: TouchButtonRect {
                center: [0.88, 0.74],
                radius: 0.07,
            },
            crouch: TouchButtonRect {
                center: [0.76, 0.82],
                radius: 0.055,
            },
            interact: TouchButtonRect {
                center: [0.86, 0.54],
                radius: 0.06,
            },
            attack: TouchButtonRect {
                center: [0.74, 0.62],
                radius: 0.06,
            },
            look_sensitivity: 0.25,
            hold_break_secs: 0.25,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PlayerInputState {
    pub move_axes: Vec2,
    pub look_delta: Vec2,
    pub jump: bool,
    pub crouch: bool,
    pub primary_attack: bool,
    pub secondary_use: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct TouchPointer {
    pub id: i32,
    /// Normalized screen coordinates in `[0.0, 1.0]`
    pub pos: Vec2,
    pub down_secs: f32,
}

#[must_use]
pub fn evaluate_touch_input(
    layout: &TouchLayout,
    pointers: &[TouchPointer],
    prev_look_pos: Option<Vec2>,
) -> (PlayerInputState, Option<Vec2>) {
    let mut out = PlayerInputState::default();
    let mut next_look_pos = None;

    let hit = |rect: TouchButtonRect, p: Vec2| -> bool {
        p.distance(Vec2::from(rect.center)) <= rect.radius
    };

    for ptr in pointers {
        if ptr.pos.x < 0.45 && hit(layout.joystick, ptr.pos) {
            let delta = (ptr.pos - Vec2::from(layout.joystick.center)) / layout.joystick.radius;
            out.move_axes = delta.clamp_length_max(1.0);
        } else if hit(layout.jump, ptr.pos) {
            out.jump = true;
        } else if hit(layout.crouch, ptr.pos) {
            out.crouch = true;
        } else if hit(layout.attack, ptr.pos) {
            out.primary_attack = true;
        } else if hit(layout.interact, ptr.pos) {
            out.secondary_use = true;
        } else if ptr.pos.x >= 0.45 {
            if let Some(prev) = prev_look_pos {
                out.look_delta += (ptr.pos - prev) * layout.look_sensitivity * 100.0;
            }
            if ptr.down_secs >= layout.hold_break_secs {
                out.primary_attack = true;
            }
            next_look_pos = Some(ptr.pos);
        }
    }

    (out, next_look_pos)
}
