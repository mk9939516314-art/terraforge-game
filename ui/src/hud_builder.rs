use glam::Vec2;
use terraforge_core::ItemId;
use terraforge_render::entity_hud::HudBatch;
use terraforge_sim::session::{GameSession, UiScreenMode};

fn item_swatch_color(item: ItemId) -> [f32; 4] {
    match item.0 {
        0 => [0.48, 0.50, 0.52, 1.0],  // Stone
        1 => [0.32, 0.65, 0.28, 1.0],  // Turf
        2 => [0.52, 0.36, 0.24, 1.0],  // Loam
        3 => [0.85, 0.78, 0.54, 1.0],  // Sand
        4 => [0.42, 0.28, 0.16, 1.0],  // Log
        5 => [0.24, 0.54, 0.22, 1.0],  // Leaves
        6 => [0.78, 0.44, 0.26, 1.0],  // Copper
        9 => [0.68, 0.50, 0.30, 1.0],  // Planks
        10 => [0.98, 0.76, 0.24, 1.0], // Torch
        _ => [0.72, 0.72, 0.78, 1.0],
    }
}

/// Builds the full 2D HUD, touch controls, hotbar, vitals, and title/crafting modals.
#[must_use]
pub fn build_game_hud(session: &GameSession, sw: f32, sh: f32) -> HudBatch {
    let mut hud = HudBatch::default();

    if session.ui_mode == UiScreenMode::Title {
        hud.rect_px(0.0, 0.0, sw, sh, sw, sh, [0.05, 0.07, 0.12, 0.78]);
        let bw = (sw * 0.28).clamp(220.0, 360.0);
        let bh = (sh * 0.12).clamp(56.0, 88.0);
        let bx = (sw - bw) * 0.5;
        let by = sh * 0.52;
        hud.text_px(
            sw * 0.5 - 120.0,
            sh * 0.26,
            6.0,
            "TERRAFORGE",
            sw,
            sh,
            [0.95, 0.72, 0.24, 1.0],
        );
        hud.rect_px(bx, by, bw, bh, sw, sh, [0.18, 0.58, 0.34, 0.95]);
        hud.border_px(bx, by, bw, bh, 3.0, sw, sh, [0.92, 0.96, 0.92, 1.0]);
        hud.text_px(
            bx + bw * 0.34,
            by + bh * 0.32,
            4.5,
            "PLAY",
            sw,
            sh,
            [1.0, 1.0, 1.0, 1.0],
        );
        return hud;
    }

    // Center crosshair
    let cx = sw * 0.5;
    let cy = sh * 0.5;
    hud.rect_px(cx - 9.0, cy - 1.5, 18.0, 3.0, sw, sh, [1.0, 1.0, 1.0, 0.85]);
    hud.rect_px(cx - 1.5, cy - 9.0, 3.0, 18.0, sw, sh, [1.0, 1.0, 1.0, 0.85]);

    // Top-left info bar
    let p = session.player.position;
    let info = format!(
        "TERRAFORGE  X:{} Y:{} Z:{}",
        p.x.floor() as i32,
        p.y.floor() as i32,
        p.z.floor() as i32
    );
    hud.rect_px(12.0, 12.0, 320.0, 28.0, sw, sh, [0.05, 0.08, 0.14, 0.62]);
    hud.text_px(20.0, 19.0, 2.5, &info, sw, sh, [0.95, 0.96, 0.98, 1.0]);

    // Bottom-center 9-slot Hotbar + Health & Hunger
    let slot_s = (sh * 0.095).clamp(40.0, 58.0);
    let gap = 4.0;
    let bar_w = 9.0 * slot_s + 8.0 * gap;
    let bar_x = (sw - bar_w) * 0.5;
    let bar_y = sh - slot_s - 14.0;

    // Health (10 hearts) & Hunger (10 bars)
    let hp_hearts = (session.vitals.health / 2.0).ceil() as usize;
    for i in 0..10 {
        let col = if i < hp_hearts {
            [0.88, 0.22, 0.24, 0.95]
        } else {
            [0.18, 0.18, 0.22, 0.7]
        };
        hud.rect_px(
            bar_x + i as f32 * 14.0,
            bar_y - 18.0,
            11.0,
            11.0,
            sw,
            sh,
            col,
        );
    }
    let food_bars = (session.vitals.hunger / 2.0).ceil() as usize;
    for i in 0..10 {
        let col = if i < food_bars {
            [0.86, 0.58, 0.18, 0.95]
        } else {
            [0.18, 0.18, 0.22, 0.7]
        };
        hud.rect_px(
            bar_x + bar_w - 140.0 + i as f32 * 14.0,
            bar_y - 18.0,
            11.0,
            11.0,
            sw,
            sh,
            col,
        );
    }

    for i in 0..9 {
        let sx = bar_x + i as f32 * (slot_s + gap);
        let selected = i == session.inventory.selected_hotbar;
        hud.rect_px(sx, bar_y, slot_s, slot_s, sw, sh, [0.10, 0.12, 0.18, 0.78]);
        hud.border_px(
            sx,
            bar_y,
            slot_s,
            slot_s,
            if selected { 3.0 } else { 1.5 },
            sw,
            sh,
            if selected {
                [0.98, 0.85, 0.28, 1.0]
            } else {
                [0.55, 0.60, 0.70, 0.8]
            },
        );
        if let Some(st) = session.inventory.slots[i] {
            let pad = slot_s * 0.22;
            hud.rect_px(
                sx + pad,
                bar_y + pad * 0.7,
                slot_s - pad * 2.0,
                slot_s - pad * 2.0,
                sw,
                sh,
                item_swatch_color(st.item),
            );
            hud.text_px(
                sx + 5.0,
                bar_y + slot_s - 15.0,
                2.0,
                &format!("{}", st.count),
                sw,
                sh,
                [1.0, 1.0, 1.0, 1.0],
            );
        }
    }

    // Virtual Joystick (bottom-left)
    let jx = sw * 0.13;
    let jy = sh * 0.73;
    let jr = (sh * 0.14).clamp(48.0, 86.0);
    hud.rect_px(
        jx - jr,
        jy - jr,
        jr * 2.0,
        jr * 2.0,
        sw,
        sh,
        [0.1, 0.14, 0.2, 0.35],
    );
    hud.border_px(
        jx - jr,
        jy - jr,
        jr * 2.0,
        jr * 2.0,
        2.0,
        sw,
        sh,
        [0.85, 0.9, 1.0, 0.5],
    );
    let kx = jx + session.move_input.x * (jr * 0.6);
    let ky = jy + session.move_input.y * (jr * 0.6);
    let kr = jr * 0.38;
    hud.rect_px(
        kx - kr,
        ky - kr,
        kr * 2.0,
        kr * 2.0,
        sw,
        sh,
        [0.9, 0.95, 1.0, 0.72],
    );

    // Action buttons (bottom-right)
    let btn_s = (sh * 0.11).clamp(48.0, 74.0);
    let buttons = [
        (sw * 0.87, sh * 0.72, "JUMP", [0.22, 0.56, 0.86, 0.72]),
        (sw * 0.75, sh * 0.62, "MINE", [0.82, 0.34, 0.28, 0.72]),
        (sw * 0.87, sh * 0.52, "PLACE", [0.24, 0.68, 0.42, 0.72]),
        (sw * 0.90, sh * 0.14, "BAG", [0.42, 0.45, 0.55, 0.78]),
    ];
    for (bx, by, label, col) in buttons {
        let rx = bx - btn_s * 0.5;
        let ry = by - btn_s * 0.5;
        hud.rect_px(rx, ry, btn_s, btn_s, sw, sh, col);
        hud.border_px(rx, ry, btn_s, btn_s, 2.0, sw, sh, [1.0, 1.0, 1.0, 0.65]);
        hud.text_px(rx + 8.0, by - 6.0, 2.2, label, sw, sh, [1.0, 1.0, 1.0, 1.0]);
    }

    // Inventory / Quick-Crafting Modal
    if session.ui_mode == UiScreenMode::Inventory {
        let mw = sw * 0.56;
        let mh = sh * 0.56;
        let mx = (sw - mw) * 0.5;
        let my = (sh - mh) * 0.42;
        hud.rect_px(mx, my, mw, mh, sw, sh, [0.08, 0.10, 0.16, 0.92]);
        hud.border_px(mx, my, mw, mh, 3.0, sw, sh, [0.95, 0.80, 0.30, 1.0]);
        hud.text_px(
            mx + 20.0,
            my + 16.0,
            3.0,
            "CRAFTING",
            sw,
            sh,
            [1.0, 0.9, 0.5, 1.0],
        );

        let recipes = ["1: PLANKS X4", "2: TORCH X4", "3: BRICK X2"];
        for (idx, rlabel) in recipes.iter().enumerate() {
            let ry = my + 64.0 + idx as f32 * 52.0;
            hud.rect_px(
                mx + 24.0,
                ry,
                mw - 48.0,
                40.0,
                sw,
                sh,
                [0.18, 0.24, 0.34, 0.9],
            );
            hud.text_px(
                mx + 36.0,
                ry + 12.0,
                2.5,
                rlabel,
                sw,
                sh,
                [1.0, 1.0, 1.0, 1.0],
            );
        }

        // Close button
        hud.rect_px(
            mx + mw - 120.0,
            my + mh - 52.0,
            100.0,
            36.0,
            sw,
            sh,
            [0.78, 0.25, 0.25, 0.9],
        );
        hud.text_px(
            mx + mw - 102.0,
            my + mh - 42.0,
            2.5,
            "CLOSE",
            sw,
            sh,
            [1.0, 1.0, 1.0, 1.0],
        );
    }

    hud
}

/// Handles a single touch down/move event in pixel coordinates. Returns true if consumed by a HUD button.
pub fn handle_hud_touch(
    session: &mut GameSession,
    px: f32,
    py: f32,
    sw: f32,
    sh: f32,
    is_down: bool,
) -> bool {
    if session.ui_mode == UiScreenMode::Title {
        if is_down {
            session.ui_mode = UiScreenMode::Playing;
        }
        return true;
    }

    if session.ui_mode == UiScreenMode::Inventory {
        if is_down {
            let mw = sw * 0.56;
            let mh = sh * 0.56;
            let mx = (sw - mw) * 0.5;
            let my = (sh - mh) * 0.42;
            if px >= mx + mw - 120.0
                && px <= mx + mw - 20.0
                && py >= my + mh - 52.0
                && py <= my + mh - 16.0
            {
                session.ui_mode = UiScreenMode::Playing;
                return true;
            }
            for idx in 0..3 {
                let ry = my + 64.0 + idx as f32 * 52.0;
                if px >= mx + 24.0 && px <= mx + mw - 24.0 && py >= ry && py <= ry + 40.0 {
                    session.craft_quick(idx);
                    return true;
                }
            }
        }
        return true;
    }

    // Hotbar tap
    let slot_s = (sh * 0.095).clamp(40.0, 58.0);
    let gap = 4.0;
    let bar_w = 9.0 * slot_s + 8.0 * gap;
    let bar_x = (sw - bar_w) * 0.5;
    let bar_y = sh - slot_s - 14.0;
    if is_down && py >= bar_y && py <= bar_y + slot_s && px >= bar_x && px <= bar_x + bar_w {
        let idx = ((px - bar_x) / (slot_s + gap)).floor() as usize;
        if idx < 9 {
            session.inventory.selected_hotbar = idx;
            return true;
        }
    }

    // Action buttons
    let btn_s = (sh * 0.11).clamp(48.0, 74.0);
    let half = btn_s * 0.5;
    if is_down {
        if (px - sw * 0.87).abs() <= half && (py - sh * 0.72).abs() <= half {
            session.jump();
            return true;
        }
        if (px - sw * 0.75).abs() <= half && (py - sh * 0.62).abs() <= half {
            session.mine_targeted();
            return true;
        }
        if (px - sw * 0.87).abs() <= half && (py - sh * 0.52).abs() <= half {
            session.place_selected();
            return true;
        }
        if (px - sw * 0.90).abs() <= half && (py - sh * 0.14).abs() <= half {
            session.ui_mode = UiScreenMode::Inventory;
            return true;
        }
    }

    // Virtual Joystick (bottom-left)
    let jx = sw * 0.13;
    let jy = sh * 0.73;
    let jr = (sh * 0.14).clamp(48.0, 86.0);
    let dist = Vec2::new(px - jx, py - jy).length();
    if dist <= jr * 1.45 {
        session.move_input = (Vec2::new(px - jx, py - jy) / jr).clamp_length_max(1.0);
        return true;
    }

    false
}
