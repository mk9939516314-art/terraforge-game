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

fn draw_pixel_icon(hud: &mut HudBatch, rx: f32, ry: f32, size: f32, sw: f32, sh: f32, kind: &str) {
    let px = size / 9.0;
    let col = [0.92, 0.94, 0.96, 0.92];
    let rows: [&str; 7] = match kind {
        "up" => [
            "....#....",
            "...###...",
            "..#####..",
            "...###...",
            "...###...",
            "...###...",
            ".........",
        ],
        "down" => [
            ".........",
            "...###...",
            "...###...",
            "...###...",
            "..#####..",
            "...###...",
            "....#....",
        ],
        "sword" => [
            "......##.",
            ".....###.",
            "....###..",
            ".#.###...",
            "..###....",
            ".#.#.....",
            "#...#....",
        ],
        "sprint" => [
            ".#...#...",
            "..#...#..",
            "...#...#.",
            "..#...#..",
            ".#...#...",
            ".........",
            ".........",
        ],
        "place" => [
            "....#....",
            "....#....",
            "..#####..",
            "....#....",
            "....#....",
            ".........",
            ".........",
        ],
        "pause" => [
            "..##.##..",
            "..##.##..",
            "..##.##..",
            "..##.##..",
            "..##.##..",
            ".........",
            ".........",
        ],
        _ => [
            ".........",
            "..#.#.#..",
            ".........",
            ".........",
            ".........",
            ".........",
            ".........",
        ],
    };
    for (iy, r) in rows.iter().enumerate() {
        for (ix, ch) in r.chars().enumerate() {
            if ch == '#' {
                hud.rect_px(
                    rx + (ix as f32 + 0.5) * px,
                    ry + (iy as f32 + 1.0) * px,
                    px * 0.95,
                    px * 0.95,
                    sw,
                    sh,
                    col,
                );
            }
        }
    }
}

/// Builds a classic Bedrock-style Touch HUD matching the reference layout.
#[must_use]
pub fn build_game_hud(session: &GameSession, sw: f32, sh: f32) -> HudBatch {
    let mut hud = HudBatch::default();

    if session.ui_mode == UiScreenMode::Title {
        hud.rect_px(0.0, 0.0, sw, sh, sw, sh, [0.05, 0.08, 0.14, 0.72]);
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
            [0.95, 0.76, 0.28, 1.0],
        );
        hud.rect_px(bx, by, bw, bh, sw, sh, [0.22, 0.62, 0.34, 0.95]);
        hud.border_px(bx, by, bw, bh, 3.0, sw, sh, [0.95, 0.98, 0.95, 1.0]);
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
    hud.rect_px(cx - 8.0, cy - 1.5, 16.0, 3.0, sw, sh, [1.0, 1.0, 1.0, 0.85]);
    hud.rect_px(cx - 1.5, cy - 8.0, 3.0, 16.0, sw, sh, [1.0, 1.0, 1.0, 0.85]);

    // Top-center 3 small square icons (like Bedrock screenshot 2)
    let top_s = (sh * 0.055).clamp(26.0, 38.0);
    let top_y = 8.0;
    let top_start = cx - top_s * 1.6;
    for (idx, icon) in ["dots", "pause", "place"].iter().enumerate() {
        let tx = top_start + idx as f32 * (top_s + 4.0);
        hud.rect_px(tx, top_y, top_s, top_s, sw, sh, [0.12, 0.14, 0.16, 0.65]);
        hud.border_px(
            tx,
            top_y,
            top_s,
            top_s,
            1.5,
            sw,
            sh,
            [0.25, 0.28, 0.32, 0.85],
        );
        draw_pixel_icon(&mut hud, tx, top_y, top_s, sw, sh, icon);
    }

    // Bottom-center 9-slot Hotbar + [...] Bag slot + Health/Hunger/XP
    let slot_s = (sh * 0.088).clamp(36.0, 54.0);
    let total_slots = 10.0; // 9 hotbar + [...] bag button
    let bar_w = total_slots * slot_s;
    let bar_x = (sw - bar_w) * 0.5;
    let bar_y = sh - slot_s - 10.0;

    // XP Bar (green)
    hud.rect_px(
        bar_x,
        bar_y - 8.0,
        bar_w,
        4.0,
        sw,
        sh,
        [0.10, 0.12, 0.14, 0.8],
    );
    let xp_fill = ((session.vitals.xp_points % 15) as f32 / 15.0).max(0.25);
    hud.rect_px(
        bar_x,
        bar_y - 8.0,
        bar_w * xp_fill,
        4.0,
        sw,
        sh,
        [0.42, 0.88, 0.24, 0.95],
    );

    // Health (10 red hearts) & Hunger (10 amber bars)
    let hp_hearts = (session.vitals.health / 2.0).ceil() as usize;
    for i in 0..10 {
        let col = if i < hp_hearts {
            [0.92, 0.18, 0.20, 0.96]
        } else {
            [0.18, 0.18, 0.22, 0.75]
        };
        hud.rect_px(
            bar_x + i as f32 * 13.0,
            bar_y - 22.0,
            10.0,
            10.0,
            sw,
            sh,
            col,
        );
    }
    let food_bars = (session.vitals.hunger / 2.0).ceil() as usize;
    for i in 0..10 {
        let col = if i < food_bars {
            [0.88, 0.54, 0.16, 0.96]
        } else {
            [0.18, 0.18, 0.22, 0.75]
        };
        hud.rect_px(
            bar_x + bar_w - 130.0 + i as f32 * 13.0,
            bar_y - 22.0,
            10.0,
            10.0,
            sw,
            sh,
            col,
        );
    }

    for i in 0..9 {
        let sx = bar_x + i as f32 * slot_s;
        let selected = i == session.inventory.selected_hotbar;
        hud.rect_px(sx, bar_y, slot_s, slot_s, sw, sh, [0.16, 0.18, 0.20, 0.78]);
        hud.border_px(
            sx,
            bar_y,
            slot_s,
            slot_s,
            if selected { 3.0 } else { 1.5 },
            sw,
            sh,
            if selected {
                [0.96, 0.96, 0.96, 1.0]
            } else {
                [0.32, 0.35, 0.38, 0.9]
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
                bar_y + slot_s - 14.0,
                1.8,
                &format!("{}", st.count),
                sw,
                sh,
                [1.0, 1.0, 1.0, 1.0],
            );
        }
    }
    // 10th slot: [...] Bag/Crafting button
    let bag_x = bar_x + 9.0 * slot_s;
    hud.rect_px(
        bag_x,
        bar_y,
        slot_s,
        slot_s,
        sw,
        sh,
        [0.16, 0.18, 0.20, 0.78],
    );
    hud.border_px(
        bag_x,
        bar_y,
        slot_s,
        slot_s,
        1.5,
        sw,
        sh,
        [0.32, 0.35, 0.38, 0.9],
    );
    draw_pixel_icon(&mut hud, bag_x, bar_y, slot_s, sw, sh, "dots");

    // Bottom-left Bedrock translucent square Joystick
    let jx = sw * 0.14;
    let jy = sh * 0.65;
    let jr = (sh * 0.16).clamp(52.0, 92.0);
    hud.rect_px(
        jx - jr,
        jy - jr,
        jr * 2.0,
        jr * 2.0,
        sw,
        sh,
        [0.18, 0.20, 0.22, 0.36],
    );
    hud.border_px(
        jx - jr,
        jy - jr,
        jr * 2.0,
        jr * 2.0,
        2.0,
        sw,
        sh,
        [0.10, 0.12, 0.14, 0.65],
    );
    let kx = jx + session.move_input.x * (jr * 0.55);
    let ky = jy + session.move_input.y * (jr * 0.55);
    let kr = jr * 0.40;
    hud.rect_px(
        kx - kr,
        ky - kr,
        kr * 2.0,
        kr * 2.0,
        sw,
        sh,
        [0.22, 0.25, 0.28, 0.55],
    );
    hud.border_px(
        kx - kr,
        ky - kr,
        kr * 2.0,
        kr * 2.0,
        1.5,
        sw,
        sh,
        [0.12, 0.14, 0.16, 0.75],
    );

    // Bottom-right Bedrock translucent icon buttons (Jump, Down, Sprint, Sword/Mine, Place)
    let btn_s = (sh * 0.125).clamp(46.0, 68.0);
    let buttons = [
        (sw * 0.91, sh * 0.44, "up"),     // Jump
        (sw * 0.91, sh * 0.61, "down"),   // Crouch
        (sw * 0.91, sh * 0.78, "place"),  // Place / Use
        (sw * 0.81, sh * 0.53, "sprint"), // Sprint
        (sw * 0.81, sh * 0.70, "sword"),  // Mine / Attack
    ];
    for (bx, by, icon) in buttons {
        let rx = bx - btn_s * 0.5;
        let ry = by - btn_s * 0.5;
        hud.rect_px(rx, ry, btn_s, btn_s, sw, sh, [0.18, 0.20, 0.22, 0.46]);
        hud.border_px(rx, ry, btn_s, btn_s, 2.0, sw, sh, [0.10, 0.12, 0.14, 0.75]);
        draw_pixel_icon(&mut hud, rx, ry, btn_s, sw, sh, icon);
    }

    // Inventory / Quick-Crafting Modal
    if session.ui_mode == UiScreenMode::Inventory {
        let mw = sw * 0.56;
        let mh = sh * 0.56;
        let mx = (sw - mw) * 0.5;
        let my = (sh - mh) * 0.42;
        hud.rect_px(mx, my, mw, mh, sw, sh, [0.12, 0.14, 0.16, 0.92]);
        hud.border_px(mx, my, mw, mh, 3.0, sw, sh, [0.75, 0.78, 0.82, 1.0]);
        hud.text_px(
            mx + 20.0,
            my + 16.0,
            3.0,
            "CRAFTING",
            sw,
            sh,
            [1.0, 0.95, 0.7, 1.0],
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
                [0.22, 0.26, 0.32, 0.92],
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

        hud.rect_px(
            mx + mw - 120.0,
            my + mh - 52.0,
            100.0,
            36.0,
            sw,
            sh,
            [0.72, 0.24, 0.24, 0.95],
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

/// Handles a touch down/move event in pixel coordinates. Returns true if consumed by HUD.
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

    // Hotbar + [...] bag tap
    let slot_s = (sh * 0.088).clamp(36.0, 54.0);
    let bar_w = 10.0 * slot_s;
    let bar_x = (sw - bar_w) * 0.5;
    let bar_y = sh - slot_s - 10.0;
    if is_down && py >= bar_y && py <= bar_y + slot_s && px >= bar_x && px <= bar_x + bar_w {
        let idx = ((px - bar_x) / slot_s).floor() as usize;
        if idx < 9 {
            session.inventory.selected_hotbar = idx;
            return true;
        } else if idx == 9 {
            session.ui_mode = UiScreenMode::Inventory;
            return true;
        }
    }

    // Action buttons
    let btn_s = (sh * 0.125).clamp(46.0, 68.0);
    let half = btn_s * 0.5;
    if is_down {
        if (px - sw * 0.91).abs() <= half && (py - sh * 0.44).abs() <= half {
            session.jump();
            return true;
        }
        if (px - sw * 0.81).abs() <= half && (py - sh * 0.70).abs() <= half {
            session.mine_targeted();
            return true;
        }
        if (px - sw * 0.91).abs() <= half && (py - sh * 0.78).abs() <= half {
            session.place_selected();
            return true;
        }
    }

    // Virtual Joystick (bottom-left)
    let jx = sw * 0.14;
    let jy = sh * 0.65;
    let jr = (sh * 0.16).clamp(52.0, 92.0);
    let dist = Vec2::new(px - jx, py - jy).length();
    if dist <= jr * 1.45 {
        session.move_input = (Vec2::new(px - jx, py - jy) / jr).clamp_length_max(1.0);
        return true;
    }

    false
}
