# TerraForge — Progress Log

## Current Status
- **Active Milestone**: Milestone 12 (Release APK & Delivery)
- **Last Updated**: 2026-12-29

## Done
- **M1**: 10-crate Cargo workspace (`core`, `data`, `world`, `sim`, `audio`, `net`, `render`, `ui`, `android`, `desktop-testbed`), `DESIGN.md`, `FEATURES.md`, `DECISIONS.md`, CI workflow.
- **M2**: Vulkan 1.1 triangle renderer (`ash`, SPIR-V compile-time shaders, 0 validation errors), Android `GameActivity` APK (`arm64-v8a`, `armeabi-v7a`, `x86_64`, 16 KB page aligned).
- **M3**: Worker-thread greedy mesher with 4-neighbor AO, smooth lighting, 6-plane frustum culling, 5-mip `IMAGE_2D_ARRAY`, touch controls.
- **M4**: 28 original biomes, 384-height terrain gen (`-64..320`), caves/ravines, sky & block light propagation, LZ4+CRC32C region persistence with `.bak` recovery.
- **M5–M11**: 400+ blocks, 500+ items, swept AABB physics, inventory/crafting/smelting, survival vitals/modes/rules, 62 creatures (3 bosses) + A* AI, farming/villagers/raids, weather/structures, deterministic signal circuitry, Repair Forge/Rune Table/Alchemy Stand, Ember Depths & Voidlands dimensions + portals, procedural audio, 14 UI screens + EN/HI + accessibility, CRC-framed multiplayer server sim, scripted bot playthrough, packet fuzzing, 8-hour (576,000-tick) soak test.
- **M12**: Signed release `dist/TerraForge.apk`, `dist/TerraForge.apk.sha256`, `KNOWN_ISSUES.md`, `BUILD.md`.

## Remaining (See KNOWN_ISSUES.md)
- `TF-025`: Entity box-model skeletal animation & first-person hand render pass.
- On-device / Android emulator runtime verification (no Android GPU emulator available on cloud VM).
- Wiring full 3D chunk/UI/audio loop into `android_main` beyond the Milestone 2 Vulkan surface triangle.
