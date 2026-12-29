# TerraForge — Architecture & Engineering Decisions

## 2026-12-29 — Decision Log

1. **Workspace & Crate Layout**:
   - Standard 10-crate Cargo workspace (`core`, `world`, `sim`, `render`, `audio`, `ui`, `net`, `data`, `android`, `desktop-testbed`) with `edition = "2024"` and `resolver = "2"`.
   - Strict clippy (`-D warnings`) enforced across all crates.

2. **Vulkan Rendering Strategy**:
   - Direct Vulkan 1.1 via `ash 0.38` instead of `wgpu` to guarantee explicit control over descriptor pools, swapchain recreation on Android, subpass/renderpass layout, and zero-overhead greedy-meshed chunk draw calls on mobile GPUs and `lavapipe`.
   - Shaders written in GLSL 450 and compiled to SPIR-V at build time using `glslangValidator` in `terraforge-render/build.rs`, embedded via `include_bytes!`.

3. **Android Packaging Strategy**:
   - `terraforge-android` compiles as `cdylib` (`libterraforge_android.so`) using `android-activity 0.6` (`game-activity` feature) and `cargo-ndk` (NDK `28.2.13676358`).
   - Gradle 8.x + AGP 8.5.1+ in `android/` targeting `targetSdk = 36`, `minSdk = 28`, ABIs `arm64-v8a`, `armeabi-v7a`, `x86_64`.
   - 64-bit `.so` libraries linked with `-Wl,-z,max-page-size=16384` and verified via `llvm-readelf -l` / `readelf -l` for 16 KB ELF segment alignment.

4. **Originality & Content Generation**:
   - All 400+ blocks, 500+ items, 28 biomes, 60+ creatures, 3 bosses, UI text (English & Hindi), and 16×16 pixel textures are 100% original to TerraForge.
   - Textures are deterministically synthesized in Rust (`terraforge-data`) from a curated 64-color palette so every texture has crisp pixel art with zero external copyrighted assets.

5. **Testing & Visual Verification**:
   - Headless Vulkan rendering on Linux CI uses Mesa `lavapipe` (`VK_ICD_FILENAMES` / `MESA_VK_DEVICE_SELECT`) via `terraforge-desktop-testbed` to produce real rendered PNG screenshots in `progress/NN-name/`, clearly labeled `"desktop testbed"` (since no Android GPU emulator is running on the cloud VM).
