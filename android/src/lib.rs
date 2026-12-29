#[cfg(target_os = "android")]
use android_activity::AndroidApp;

#[cfg(target_os = "android")]
fn android_log(msg: &str) {
    use std::ffi::CString;
    unsafe extern "C" {
        fn __android_log_write(
            prio: std::ffi::c_int,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> std::ffi::c_int;
    }
    if let Ok(c_msg) = CString::new(msg) {
        // SAFETY: Both C strings are null-terminated. 4 = ANDROID_LOG_INFO.
        unsafe {
            __android_log_write(4, c"TerraForge".as_ptr(), c_msg.as_ptr());
        }
    }
}

#[cfg(target_os = "android")]
fn rebuild_active_world_mesh(
    session: &terraforge_sim::session::GameSession,
) -> (Vec<terraforge_render::mesher::ChunkVertex>, Vec<u32>) {
    use rayon::prelude::*;
    use terraforge_core::{CHUNK_WIDTH, MIN_Y};
    use terraforge_render::mesher::{ChunkMesh, SubchunkGrid, greedy_mesh_subchunk};

    // Mesh all subchunks around player height (Y = 48..112 => 4 subchunk bands) across loaded chunks
    let y_bands = [48i32, 64, 80, 96];
    let parts: Vec<ChunkMesh> = session
        .chunks
        .par_iter()
        .flat_map(|(pos, col)| {
            y_bands
                .iter()
                .map(|&wy_base| {
                    let mut sub = SubchunkGrid::default();
                    let base_idx = (wy_base - MIN_Y).max(0) as usize;
                    for y in 0..16 {
                        let wy = base_idx + y;
                        for z in 0..CHUNK_WIDTH {
                            for x in 0..CHUNK_WIDTH {
                                sub.set(x, y, z, col.get(x, wy, z));
                                sub.set_light(
                                    x,
                                    y,
                                    z,
                                    col.sky_light(x, wy, z),
                                    col.block_light(x, wy, z),
                                );
                            }
                        }
                    }
                    greedy_mesh_subchunk(
                        &sub,
                        [
                            (pos.x * CHUNK_WIDTH as i32) as f32,
                            wy_base as f32,
                            (pos.z * CHUNK_WIDTH as i32) as f32,
                        ],
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();

    let mut combined = ChunkMesh::default();
    for part in parts {
        let base = combined.vertices.len() as u32;
        combined.vertices.extend(part.vertices);
        combined
            .indices
            .extend(part.indices.into_iter().map(|i| i + base));
    }
    (combined.vertices, combined.indices)
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "C" fn android_main(app: AndroidApp) {
    use android_activity::input::{InputEvent, MotionAction};
    use android_activity::{InputStatus, MainEvent, PollEvent};
    use ash::vk;
    use glam::Vec3;
    use std::time::{Duration, Instant};
    use terraforge_render::entity_hud::EntityMesh;
    use terraforge_render::game_renderer::GameSurfaceRenderer;
    use terraforge_render::vulkan_ctx::VulkanContext;
    use terraforge_sim::creatures::CreatureKind;
    use terraforge_sim::session::{GameSession, UiScreenMode};
    use terraforge_ui::hud_builder::{build_game_hud, handle_hud_touch};

    android_log("android_main starting full TerraForge session");

    let exts = [
        ash::khr::surface::NAME.as_ptr(),
        ash::khr::android_surface::NAME.as_ptr(),
    ];
    let ctx = match VulkanContext::new(false, &exts, true) {
        Ok(c) => {
            android_log(&format!("VulkanContext initialized: {}", c.device_name));
            c
        }
        Err(e) => {
            android_log(&format!("Failed to create VulkanContext: {e}"));
            return;
        }
    };

    let mut session = GameSession::new(2026_1229);
    session.ui_mode = UiScreenMode::Title;

    let mut renderer: Option<GameSurfaceRenderer> = None;
    let mut running = true;
    let mut paused = false;
    let mut last_frame = Instant::now();
    let mut last_look: Option<(f32, f32)> = None;

    while running {
        let timeout = if renderer.is_some() && !paused {
            Some(Duration::from_millis(0))
        } else {
            Some(Duration::from_millis(16))
        };

        app.poll_events(timeout, |event| {
            if let PollEvent::Main(main_ev) = event {
                match main_ev {
                    MainEvent::InitWindow { .. } => {
                        if let Some(win) = app.native_window() {
                            let w = win.width().max(1) as u32;
                            let h = win.height().max(1) as u32;
                            let android_surface =
                                ash::khr::android_surface::Instance::new(&ctx.entry, &ctx.instance);
                            let info = vk::AndroidSurfaceCreateInfoKHR::default()
                                .window(win.ptr().as_ptr().cast());
                            // SAFETY: ANativeWindow pointer is valid while InitWindow is active.
                            if let Ok(surf) =
                                unsafe { android_surface.create_android_surface(&info, None) }
                            {
                                if let Some(old) = renderer.take() {
                                    old.destroy(&ctx);
                                }
                                match GameSurfaceRenderer::new(&ctx, surf, w, h) {
                                    Ok(mut gr) => {
                                        let (verts, idx) = rebuild_active_world_mesh(&session);
                                        let _ = gr.update_chunks(&ctx, &verts, &idx);
                                        session.dirty_chunks.clear();
                                        android_log(&format!(
                                            "GameSurfaceRenderer ready {w}x{h} ({} verts)",
                                            verts.len()
                                        ));
                                        renderer = Some(gr);
                                    }
                                    Err(e) => {
                                        android_log(&format!("GameSurfaceRenderer error: {e}"));
                                    }
                                }
                            }
                        }
                    }
                    MainEvent::TerminateWindow { .. } => {
                        if let Some(gr) = renderer.take() {
                            gr.destroy(&ctx);
                        }
                    }
                    MainEvent::WindowResized { .. } => {
                        if let (Some(gr), Some(win)) = (renderer.as_mut(), app.native_window()) {
                            let _ = gr.recreate(
                                &ctx,
                                win.width().max(1) as u32,
                                win.height().max(1) as u32,
                            );
                        }
                    }
                    MainEvent::Pause => paused = true,
                    MainEvent::Resume { .. } => paused = false,
                    MainEvent::Destroy => running = false,
                    _ => {}
                }
            }
        });

        let (sw, sh) = renderer
            .as_ref()
            .map(|r| (r.extent.width as f32, r.extent.height as f32))
            .unwrap_or((1280.0, 720.0));

        if let Ok(mut iter) = app.input_events_iter() {
            loop {
                let handled = iter.next(|event| match event {
                    InputEvent::MotionEvent(me) => {
                        let is_down =
                            matches!(me.action(), MotionAction::Down | MotionAction::PointerDown);
                        let is_up = matches!(
                            me.action(),
                            MotionAction::Up | MotionAction::PointerUp | MotionAction::Cancel
                        );
                        if is_up {
                            session.move_input = glam::Vec2::ZERO;
                            last_look = None;
                        } else if let Some(ptr) = me.pointers().next() {
                            let px = ptr.raw_x();
                            let py = ptr.raw_y();
                            let consumed = handle_hud_touch(&mut session, px, py, sw, sh, is_down);
                            if !consumed && session.ui_mode == UiScreenMode::Playing {
                                if is_down {
                                    last_look = Some((px, py));
                                } else if matches!(me.action(), MotionAction::Move) {
                                    if let Some((lx, ly)) = last_look {
                                        session.yaw -= (px - lx) * 0.0045;
                                        session.pitch =
                                            (session.pitch - (py - ly) * 0.0045).clamp(-1.4, 1.4);
                                    }
                                    last_look = Some((px, py));
                                }
                            }
                        }
                        InputStatus::Handled
                    }
                    _ => InputStatus::Unhandled,
                });
                if !handled {
                    break;
                }
            }
        }

        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().min(0.05);
        last_frame = now;
        session.step(dt);

        if !paused && let Some(gr) = renderer.as_mut() {
            if !session.dirty_chunks.is_empty() {
                let (verts, idx) = rebuild_active_world_mesh(&session);
                let _ = gr.update_chunks(&ctx, &verts, &idx);
                session.dirty_chunks.clear();
            }

            let eye = session.camera_eye();
            let fwd = session.camera_forward();
            let right = fwd.cross(Vec3::Y).normalize_or_zero();
            let up = right.cross(fwd).normalize_or_zero();

            let mut entities = EntityMesh::default();
            entities.push_sky_clouds(session.player.position, session.world_time);
            // Render visible water surfaces around player
            let px0 = session.player.position.x.floor() as i32;
            let pz0 = session.player.position.z.floor() as i32;
            for dz in -24..=24 {
                for dx in -24..=24 {
                    let wp = glam::IVec3::new(px0 + dx, 63, pz0 + dz);
                    if session.block_at_world(wp) == terraforge_core::BlockId(8)
                        && session.block_at_world(wp + glam::IVec3::Y)
                            == terraforge_core::BlockId::AIR
                    {
                        entities.push_water_surface(wp.x as f32, wp.y as f32, wp.z as f32);
                    }
                }
            }
            for c in &session.creatures {
                let (body_col, head_col, biped) = match c.kind {
                    CreatureKind::MeadowCow => {
                        ([0.45, 0.30, 0.20, 1.0], [0.85, 0.80, 0.75, 1.0], false)
                    }
                    CreatureKind::WoolyLamb => {
                        ([0.92, 0.92, 0.90, 1.0], [0.78, 0.70, 0.62, 1.0], false)
                    }
                    CreatureKind::DuskStalker => {
                        ([0.18, 0.42, 0.24, 1.0], [0.22, 0.52, 0.28, 1.0], true)
                    }
                    CreatureKind::SettlerVillager => {
                        ([0.52, 0.34, 0.22, 1.0], [0.82, 0.64, 0.50, 1.0], true)
                    }
                    _ => ([0.62, 0.42, 0.28, 1.0], [0.42, 0.30, 0.22, 1.0], false),
                };
                entities.push_creature(
                    c.position,
                    (c.id as f32) + session.world_time * 0.5,
                    session.world_time * 4.0 + c.id as f32,
                    body_col,
                    head_col,
                    biped,
                );
            }
            if let Some(hit) = session.raycast(5.5) {
                entities.push_target_highlight(hit.block.as_vec3());
            }
            entities.push_first_person_hand(
                eye,
                fwd,
                right,
                up,
                session.yaw,
                session.swing_timer * 20.0,
                [0.72, 0.52, 0.34, 1.0],
            );

            let hud = build_game_hud(&session, sw, sh);
            let sun_angle = session.world_time;
            let sun_dir =
                Vec3::new(sun_angle.cos() * 0.5, sun_angle.sin().abs().max(0.25), 0.35).normalize();
            let sky_color = [0.54, 0.76, 0.94, 1.0];

            if let Ok(true) = gr.draw_frame(
                &ctx,
                eye,
                eye + fwd,
                sky_color,
                sun_dir,
                session.world_time,
                &entities.vertices,
                &entities.indices,
                &hud.vertices,
                &hud.indices,
            ) && let Some(win) = app.native_window()
            {
                let _ = gr.recreate(&ctx, win.width().max(1) as u32, win.height().max(1) as u32);
            }
        }
    }

    if let Some(gr) = renderer.take() {
        gr.destroy(&ctx);
    }
    android_log("android_main exiting cleanly");
}

#[must_use]
pub fn android_crate_ready() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_crate_compiles_on_host() {
        assert!(android_crate_ready());
    }
}
