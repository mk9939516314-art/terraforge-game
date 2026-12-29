#[cfg(target_os = "android")]
use android_activity::AndroidApp;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "C" fn android_main(app: AndroidApp) {
    use android_activity::{MainEvent, PollEvent};
    use ash::vk;
    use std::time::{Duration, Instant};
    use terraforge_render::surface::SurfaceRenderer;
    use terraforge_render::vulkan_ctx::VulkanContext;

    let exts = [
        ash::khr::surface::NAME.as_ptr(),
        ash::khr::android_surface::NAME.as_ptr(),
    ];
    let ctx = match VulkanContext::new(cfg!(debug_assertions), &exts, true) {
        Ok(c) => c,
        Err(e) => {
            log::error!("Failed to create VulkanContext: {e}");
            return;
        }
    };

    let mut surface_renderer: Option<SurfaceRenderer> = None;
    let mut running = true;
    let mut paused = false;
    let start = Instant::now();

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
                                surface_renderer = SurfaceRenderer::new(&ctx, surf, w, h).ok();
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

        if !paused && let Some(sr) = surface_renderer.as_mut() {
            let t = start.elapsed().as_secs_f32();
            if let Ok(true) = sr.draw_frame(&ctx, t)
                && let Some(win) = app.native_window()
            {
                let _ = sr.recreate(&ctx, win.width().max(1) as u32, win.height().max(1) as u32);
            }
        }
    }

    if let Some(sr) = surface_renderer.take() {
        sr.destroy(&ctx);
    }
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
