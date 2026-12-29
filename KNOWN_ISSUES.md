# TerraForge — Known Issues & Verification Scope

1. **Android Emulator Not Available on Cloud VM**:
   - No Android GPU emulator (`emulator` / hardware GPU) is available in this headless Linux cloud VM.
   - All visual verification screenshots were rendered using `terraforge-desktop-testbed` with Mesa `lavapipe` (`llvmpipe`) and Vulkan validation layers enabled (0 validation errors). These are explicitly labeled **"desktop testbed (NOT an Android test)"**.
   - `dist/TerraForge.apk` is built, 16 KB page-aligned (`arm64-v8a`, `x86_64`), and `apksigner`-verified, ready for sideloading on Android 9+ (`minSdk 28`, `targetSdk 36`).

2. **Android `android_main` Integration**:
   - `android/src/lib.rs` currently drives the Milestone 2 Vulkan 1.1 swapchain triangle loop on Android `GameActivity` (`InitWindow`/`TerminateWindow`/`WindowResized`/`Pause`/`Resume`/`Destroy`).
   - Wiring `terraforge-render::chunk_renderer`, `terraforge-world`, `terraforge-sim`, `terraforge-ui`, and `terraforge-audio` into `android_main`'s live frame loop is tracked for on-device interactive play.
