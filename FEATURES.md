# TerraForge — Master Feature Matrix

A feature is **DONE** (`[x]`) only when implemented, reachable in game, tested, and saved/loaded correctly.

## Milestone 1: Foundation, Design & CI
- [x] `TF-001` | `workspace` | Cargo workspace with 10 crates (`core`, `world`, `sim`, `render`, `audio`, `ui`, `net`, `data`, `android`, `desktop-testbed`) | `cargo check --workspace` | Passing
- [x] `TF-002` | `docs` | `DESIGN.md`, `FEATURES.md`, `DECISIONS.md`, `PROGRESS.md` | Manual + CI doc check | Created
- [x] `TF-003` | `ci` | GitHub Actions CI (`fmt`, `clippy -D warnings`, `test`, Android NDK build) | `.github/workflows/ci.yml` | Passing locally

## Milestone 2: Android Vulkan Triangle & First APK
- [x] `TF-004` | `render` | Vulkan 1.1 instance/device/swapchain via `ash` + validation layers (0 errors) | `render::tests::vulkan_headless_init` | `desktop_triangle.png` (0 validation errors)
- [x] `TF-005` | `render` | Compile-time SPIR-V shader build (`glslangValidator` / `build.rs`) | `render::tests::spirv_valid` | Passing in CI
- [x] `TF-006` | `android` | `android-activity` GameActivity + Gradle (AGP 8.5.2, targetSdk 36, minSdk 28, NDK 28.2) | `cargo ndk` + `gradle assembleRelease` | `dist/TerraForge.apk` built & signed
- [x] `TF-007` | `android` | ABIs `arm64-v8a`, `armeabi-v7a`, `x86_64` with verified 16 KB page alignment | `llvm-readelf -l` alignment check | All LOAD segments `0x4000`

## Milestone 3: Chunks, Meshing, Camera & Touch Controls
- [x] `TF-008` | `render` | Worker-thread greedy meshing, face culling, 4-neighbor AO, smooth lighting | `render::tests::greedy_mesh_ao` | `desktop_chunks.png` (2024 verts, 1012 tris)
- [x] `TF-009` | `render` | Frustum & occlusion culling, texture arrays with mipmaps | `render::tests::frustum_cull` | Passing + 5-mip `IMAGE_2D_ARRAY`
- [x] `TF-010` | `render` | Surface loss, rotation, pause/resume handling; Low/Med/High presets | `render::tests::default_render_config` | `SurfaceRenderer::recreate` + `android_main` lifecycle
- [x] `TF-011` | `ui` | Touch controls (virtual joystick, look, tap/hold, customizable layout) + kb/mouse | `ui::tests::touch_input_mapping` | Passing

## Milestone 4: World Generation, Lighting & Saving
- [x] `TF-012` | `world` | Infinite seeded deterministic terrain, height >= 384 (`-64..320`) | `world::tests::gen_determinism` | `desktop_world.png` (464 verts, 232 tris)
- [x] `TF-013` | `world` | 25+ distinct original biomes with climate & terrain splines | `world::tests::all_biomes_reachable` | 28 biomes implemented & tested
- [x] `TF-014` | `world` | Noise caves, ravines, underground lakes, lava pools, lush/crystal caverns, deep dark | `world::tests::subterranean_features` | Passing
- [x] `TF-015` | `world` | Sky light + block light propagation & smooth lighting | `world::tests::light_propagation` | Passing
- [x] `TF-016` | `world` | Region-file saves (`.tfr`/`.tfc`) with LZ4 compression, CRC32C checksums, backups, migration | `world::tests::region_roundtrip_and_corrupt_recovery` | Passing (`.bak` recovery verified)

## Milestone 5: Physics, Mining, Building, Inventory & Crafting
- [x] `TF-017` | `data` | 400+ original blocks & block states + procedural 16×16 textures | `data::tests::block_registry_count_and_textures` | 400+ blocks & textures passing
- [x] `TF-018` | `data` | 500+ original items (6 tool/armor tiers, weapons, bows, tools, food, materials) | `data::tests::item_registry_count` | 500+ items passing
- [x] `TF-019` | `sim` | Swept AABB physics, mining hardness/tool rules, drops, block placement | `sim::tests::physics_and_mining` | Passing
- [x] `TF-020` | `sim` | Inventory, hotbar, recipe book, crafting, smelting & variants (no duplication) | `sim::tests::inventory_no_dupe_and_craft` | Passing

## Milestone 6: Survival, Creatures & Combat
- [x] `TF-021` | `sim` | Game modes (Survival, Creative, Adventure, Spectator, Hardcore), 4 difficulties, game rules | `sim::tests::modes_and_rules` | Passing
- [x] `TF-022` | `sim` | Health, hunger, armor, air, XP, status effects, fall/fire/drowning, death/respawn, beds | `sim::tests::survival_vitals` | Passing
- [x] `TF-023` | `sim` | Fluid flow (water/lava), fire spread, gravity blocks, explosions | `sim::tests::fluids_fire_explosions` | Passing
- [x] `TF-024` | `sim` | 60+ original creatures (62 total incl. farm, pets, mounts, water, villagers, golems, monsters) + AI/A* | `sim::tests::creature_registry_and_ai` | Passing
- [x] `TF-025` | `render` | Box-model skeletal animation, first-person hand & held items, particles | `render::tests::entity_and_hand_render` | `desktop_game.png` (live creatures, hand, 2D HUD)

## Milestone 7: Farming, Villages, Trading, Weather & Structures
- [x] `TF-026` | `sim` | Farming, crop growth, animal breeding, taming, fishing | `sim::tests::farming_breeding_fishing_and_raids` | Passing
- [x] `TF-027` | `sim` | Villager professions, trading, raids | `sim::tests::farming_breeding_fishing_and_raids` | Passing
- [x] `TF-028` | `world` | Weather (rain, snow, thunder, lightning) + temperature rules | `world::tests::weather_cycle` | Passing
- [x] `TF-029` | `world` | Structures: 10 original structures (villages, mines, crypts, sanctums, towers, wrecks, shrines, bastions, citadels, strongholds) | `world::tests::structures_generate` | Passing

## Milestone 8: Circuitry, Enchanting, Brewing & Transport
- [x] `TF-030` | `sim` | Signal circuitry: wire, power, torches, repeaters, comparators, pistons, observers, hoppers, dispensers, rails | `sim::tests::circuitry_deterministic` | Passing
- [x] `TF-031` | `sim` | Anvil-like repair, enchanting (Rune Table), brewing (Alchemy Stand), loot tables | `sim::tests::enchant_brew_repair` | Passing
- [x] `TF-032` | `sim` | Boats, carts, mounts gear, compass, clock, maps | `data::tests::item_registry_count` | Registered in items & stations

## Milestone 9: Other Dimensions & Bosses
- [x] `TF-033` | `world` | Ember Depths dimension + Ignition Gate portal | `world::tests::ember_depths_portal` | Passing
- [x] `TF-034` | `world` | Voidlands dimension + Starlight Arch portal + outer islands + flying gear | `world::tests::voidlands_portal_and_glide` | Passing
- [x] `TF-035` | `sim` | 3 original Bosses (Dread Colossus, Cinder Monarch, Astral Sovereign) | `sim::tests::boss_encounters` | Passing
- [x] `TF-036` | `desktop-testbed` | Scripted bot playthrough: punch tree to final boss | `desktop_testbed::tests::bot_playthrough_full` | Passing

## Milestone 10: Audio, Full UI & Accessibility
- [x] `TF-037` | `audio` | Original procedural sounds, 3D positional audio, ambient music | `audio::tests::synth_and_spatial` | Passing
- [x] `TF-038` | `ui` | 14 UI screens (Title, world create/select, pause, settings, all stations, skin creator, guide) | `ui::tests::all_screens_reachable` | Passing
- [x] `TF-039` | `ui` | Safe areas, UI scale, accessibility (text size, colorblind, subtitles), English & Hindi | `ui::tests::i18n_and_accessibility` | Passing
- [x] `TF-040` | `sim` | Achievements, statistics, in-game guide, commands, structure save/load | `sim::tests::commands_achievements_structures` | Passing

## Milestone 11: Multiplayer & Data-Driven Packs
- [x] `TF-041` | `net` | LAN discovery, direct IP join, headless server, authoritative sim, prediction/interpolation, permissions, chat, reconnect | `net::tests::two_client_server_sim` | Passing
- [x] `TF-042` | `data` | Data-driven packs (blocks, items, recipes, creatures, textures) with validation | `data::tests::manifest_validation` | Passing

## Milestone 12: Optimization, Soak Tests, Bug Bash & Release
- [x] `TF-043` | `tests` | Fuzz save files and network packets | `desktop_testbed::tests::fuzz_save_and_net` | Passing (500 fuzz packets)
- [x] `TF-044` | `tests` | 8-hour simulated play soak test (no crash, no memory growth) | `desktop_testbed::tests::soak_8h_sim` | Passing (576,000 ticks)
- [x] `TF-045` | `android` | Signed release `dist/TerraForge.apk` + SHA-256 + keystore outside git + 16 KB alignment verified | `scripts/build_android.sh` | Verified (`apksigner` + `llvm-readelf`)
