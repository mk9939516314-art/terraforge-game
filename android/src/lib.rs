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
fn build_android_world_mesh() -> (Vec<terraforge_render::mesher::ChunkVertex>, Vec<u32>) {
    use terraforge_core::{BlockId, ChunkPos};
    use terraforge_render::mesher::{ChunkMesh, SubchunkGrid, greedy_mesh_subchunk};
    use terraforge_world::lighting::compute_chunk_lighting;
    use terraforge_world::terrain::generate_surface_chunk;

    let mut combined = ChunkMesh::default();
    let mut base_y_ref: Option<usize> = None;

    for cz in 0..2 {
        for cx in 0..2 {
            let mut col = generate_surface_chunk(42_991, ChunkPos::new(8 + cx, 3 + cz));
            compute_chunk_lighting(&mut col);

            let base_y = *base_y_ref.get_or_insert_with(|| {
                let mut surf_y = 135usize;
                for y in (16..350).rev() {
                    let b = col.get(8, y, 8);
                    if b != BlockId::AIR && b != BlockId(8) {
                        surf_y = y;
                        break;
                    }
                }
                surf_y.saturating_sub(6)
            });

            let mut sub = SubchunkGrid::default();
            for y in 0..16 {
                let wy = base_y + y;
                for z in 0..16 {
                    for x in 0..16 {
                        sub.set(x, y, z, col.get(x, wy, z));
                        sub.set_light(x, y, z, col.sky_light(x, wy, z), col.block_light(x, wy, z));
                    }
                }
            }

            let part = greedy_mesh_subchunk(&sub, [(cx * 16) as f32, 0.0, (cz * 16) as f32]);
            let v_offset = combined.vertices.len() as u32;
            combined.vertices.extend(part.vertices);
            combined
                .indices
                .extend(part.indices.into_iter().map(|i| i + v_offset));
        }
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
    use terraforge_render::chunk_renderer::ChunkSurfaceRenderer;
    use terraforge_render::vulkan_ctx::VulkanContext;

    android_log("android_main started");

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

    let (world_verts, world_indices) = build_android_world_mesh();
    android_log(&format!(
        "Built 2x2 world mesh: {} verts, {} indices",
        world_verts.len(),
        world_indices.len()
    ));

    let mut surface_renderer: Option<ChunkSurfaceRenderer> = None;
    let mut running = true;
    let mut paused = false;
    let start = Instant::now();
    let mut yaw: f32 = 0.75;
    let mut pitch: f32 = 0.45;
    let mut last_touch: Option<(f32, f32)> = None;

    while running {
        let timeout = if surface_renderer.is_some() && !paused {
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
                                if let Some(old) = surface_renderer.take() {
                                    old.destroy(&ctx);
                                }
                                match ChunkSurfaceRenderer::new(
                                    &ctx,
                                    surf,
                                    w,
                                    h,
                                    &world_verts,
                                    &world_indices,
                                ) {
                                    Ok(sr) => {
                                        android_log(&format!("ChunkSurfaceRenderer ready {w}x{h}"));
                                        surface_renderer = Some(sr);
                                    }
                                    Err(e) => {
                                        android_log(&format!("ChunkSurfaceRenderer error: {e}"));
                                    }
                                }
                            }
                        }
                    }
                    MainEvent::TerminateWindow { .. } => {
                        if let Some(sr) = surface_renderer.take() {
                            sr.destroy(&ctx);
                        }
                    }
                    MainEvent::WindowResized { .. } => {
                        if let (Some(sr), Some(win)) =
                            (surface_renderer.as_mut(), app.native_window())
                        {
                            let _ = sr.recreate(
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

        if let Ok(mut iter) = app.input_events_iter() {
            loop {
                let handled = iter.next(|event| match event {
                    InputEvent::MotionEvent(me) => {
                        if let Some(ptr) = me.pointers().next() {
                            let x = ptr.raw_x();
                            let y = ptr.raw_y();
                            match me.action() {
                                MotionAction::Down => last_touch = Some((x, y)),
                                MotionAction::Move => {
                                    if let Some((lx, ly)) = last_touch {
                                        yaw += (x - lx) * 0.005;
                                        pitch = (pitch + (y - ly) * 0.005).clamp(0.1, 1.35);
                                    }
                                    last_touch = Some((x, y));
                                }
                                MotionAction::Up | MotionAction::Cancel => last_touch = None,
                                _ => {}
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

        if !paused && let Some(sr) = surface_renderer.as_mut() {
            let t = start.elapsed().as_secs_f32();
            let auto_yaw = yaw + t * 0.12;
            let target = Vec3::new(16.0, 7.0, 16.0);
            let dist = 26.0;
            let eye = target
                + Vec3::new(
                    dist * pitch.cos() * auto_yaw.cos(),
                    dist * pitch.sin(),
                    dist * pitch.cos() * auto_yaw.sin(),
                );
            if let Ok(true) = sr.draw_frame(&ctx, eye, target, t)
                && let Some(win) = app.native_window()
            {
                let _ = sr.recreate(&ctx, win.width().max(1) as u32, win.height().max(1) as u32);
            }
        }
    }

    if let Some(sr) = surface_renderer.take() {
        sr.destroy(&ctx);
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
