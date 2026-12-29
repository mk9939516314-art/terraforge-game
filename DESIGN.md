# TerraForge — Architecture & Design Document

**TerraForge** is an original, mobile-first voxel survival sandbox game built in Rust with a custom Vulkan 1.1 renderer (`ash`), targeting Android (`arm64-v8a`, `armeabi-v7a`, `x86_64` with 16 KB page alignment) and a Linux desktop testbed (`winit` + Vulkan / `lavapipe` for automated visual verification).

---

## 1. Originality & World Identity

TerraForge is 100% original in name, lore, art, textures, creatures, blocks, items, UI, audio, and world design:
- **Title**: TerraForge
- **Three Dimensions**:
  1. **The Verdant Surface** (`surface`): Infinite procedural continents, oceans, caverns, sky islands, and ancient ruins (`Y = -64 .. 320`, 384 blocks tall).
  2. **Ember Depths** (`ember_depths`): Subterranean volcanic realm of basalt spires, magma seas, cinder forests, and obsidian fortresses (`Y = 0 .. 256`), accessed via **Ignition Gate** (Basalt + Cinder Core).
  3. **Voidlands** (`voidlands`): Shattered floating monoliths in starlit vacuum (`Y = 0 .. 256`), home to the **Astral Sovereign** final boss and **Glide Wing** traversal gear, accessed via **Starlight Arch** (Resonance Eye + Astral Stone).
- **Art Style**: Crisp original 16×16 pixel textures procedurally generated at build/pack-gen time by `terraforge-data` using a cohesive, custom 64-color earthy-vibrant palette, packed into Vulkan `IMAGE_2D_ARRAY` with mipmaps.

---

## 2. Cargo Workspace Architecture

Ten focused crates with strict dependency layering:

```
terraforge-core        (math, IVec3, ChunkPos, BlockId, ItemId, PRNG, events, errors)
  ├── terraforge-data  (procedural 16x16 texture atlas, pack loader/validator, registries)
  ├── terraforge-world (400+ blocks, 500+ items, 25+ biomes, 384-height gen, caves, structures, lighting, region saves)
  ├── terraforge-sim   (physics, survival, crafting, smelting, circuitry, 60+ creatures & AI, weather, commands)
  ├── terraforge-audio (procedural PCM synthesis, 3D positional audio, ambient music)
  ├── terraforge-net   (UDP/TCP framing, LAN discovery, server-authoritative sim, prediction, chat)
  ├── terraforge-render(ash Vulkan 1.1, SPIR-V compile-time shaders, greedy meshing, AO, sky/fog, particles, models)
  ├── terraforge-ui    (screens, touch controls, gamepad, kb/m, safe areas, EN/HI i18n, accessibility)
  ├── terraforge-android (cdylib, android-activity GameActivity, JNI safe-area/keyboard/haptics)
  └── terraforge-desktop-testbed (winit + headless/offscreen Vulkan lavapipe runner, screenshotter, bot runner)
```

---

## 3. Core Subsystems

### 3.1 World & Persistence (`terraforge-world`)
- **Chunk Geometry**: `16 × 384 × 16` columns divided into `16 × 16 × 16` sub-chunks (24 vertical sections). Palette-compressed block storage (`u16` runtime palette indices) + nibble sky-light (`0..15`) and block-light (`0..15`) arrays.
- **Deterministic Generation**: SplitMix64 + OpenSimplex2/Value-FBM noise seeded by `u64` world seed. Continentalness, erosion, peaks/valleys, temperature, humidity, and weirdness splines select from **28 biomes** (Sunlit Plains, Whispering Woods, Birch Glade, Ancient Pinewood, Golden Dunes, Red Mesa, Frost Tundra, Glacial Peaks, Misty Fen, Emerald Jungle, Acacia Steppe, Deep Ocean, Coral Shallows, Frozen Sea, Winding River, Pebble Shore, Fungal Isle, Basalt Badlands, Blossom Grove, Lush Cavern, Crystal Grotto, Deep Umbra, Cinder Wastes, Magma Basin, Ashwood Grove, Void Spire, Astral Flats, Shattered Isles).
- **Caves & Structures**: 3D spaghetti/cheese noise caves, ravines, aquifers, lava pools, Lush Caverns, Crystal Grottos, Deep Umbra, plus deterministic structure placement (Homestead Villages, Abandoned Mines, Stone Crypts, Desert Sanctums, Watchtowers, Sunken Wrecks, Sea Shrines, Ember Bastions, Umbra Citadel, Portal Stronghold).
- **Region Saves**: `.tfr` region files (`32 × 32` chunks per region) with LZ4 compression, CRC32C checksums per chunk, atomic write-temp-rename, rolling `.bak` backups, and versioned schema migration (`WORLD_FORMAT_VERSION`).

### 3.2 Renderer (`terraforge-render`)
- **Vulkan 1.1 Baseline via `ash`**: Works on Android GPUs (Adreno, Mali, PowerVR) and Mesa `lavapipe` on Linux CI. Optional Vulkan 1.2/1.3 features queried and gated with fallbacks. Zero validation layer errors.
- **Compile-time SPIR-V**: GLSL shaders in `render/shaders/` compiled to `.spv` in `build.rs` via `glslangValidator` / `shaderc` and embedded with `include_bytes!`.
- **Chunk Meshing**: Worker thread pool (`rayon`) performs greedy meshing, neighbor face culling, per-vertex 4-neighbor Ambient Occlusion, and smooth sky+block light interpolation.
- **Atmosphere & Effects**: Day/night cycle (sun, moon, stars, procedural clouds, horizon/distance fog), animated water & lava UVs, sorted alpha-blended pass, particle system, box-model skeletal animation, first-person hand & held item, Low/Medium/High quality presets (shadows + water reflections on High).
- **Lifecycle**: Clean swapchain recreation on `SURFACE_LOST_KHR`, `SUBOPTIMAL_KHR`, rotation, and Android pause/resume with zero memory leaks.

### 3.3 Gameplay Simulation (`terraforge-sim`)
- **Fixed 20 TPS Tick** (`50ms` step) decoupled from render FPS.
- **Modes & Rules**: Survival, Creative, Adventure, Spectator, Hardcore; 4 difficulties (Peaceful, Easy, Normal, Hard); configurable game rules.
- **Player & Survival**: Swept AABB physics, health, hunger/saturation, armor mitigation, oxygen/air, XP/levels, status effects, fall/fire/drowning/void damage, death/respawn, beds/respawn anchors.
- **Interactions**: Tool-tier mining hardness, loot tables, block placement, finite/source fluid flow, fire spread, gravity blocks (sand/gravel/anvil-block), explosions.
- **Stations**: 3×3 Crafting, Furnace/Blast/Smoker variants, Repair Forge (anvil), Rune Table (enchanting), Alchemy Stand (brewing), Recipe Book.
- **Signal Circuitry**: Deterministic tick-ordered logic: Signal Dust (0–15 power), Signal Torch, Repeater (1–4 tick delay), Comparator (compare/subtract), Piston & Sticky Piston, Observer, Hopper, Dispenser, Minecart Rails.
- **Creatures (60+) & 3 Bosses**: Farm animals, pets, mounts, aquatic life, Villagers (professions + trading + raids), Iron/Frost/Ember Golems, nocturnal monsters, Cave Warden, Ember/Void creatures, and 3 Bosses: **Dread Colossus** (surface/depths), **Cinder Monarch** (Ember Depths), **Astral Sovereign** (Voidlands).

### 3.4 UI, Controls, Audio & Networking
- **UI**: Custom Vulkan 2D quad/MSDF-or-bitmap-glyph renderer supporting safe-area insets, dynamic UI scale, English (`en`) and Hindi (`hi`) localization, colorblind palettes, subtitles, customizable touch HUD (virtual joystick, look zone, tap/hold break/place, hotbar), gamepad, and keyboard/mouse.
- **Audio**: Procedural synthesizer generating all SFX (footsteps, mining, hits, explosions, UI, creatures) + ambient music tracks, mixed in real time with 3D spatial attenuation.
- **Multiplayer**: UDP/TCP custom binary protocol with CRC, LAN broadcast discovery, direct IP join, headless dedicated server binary, server-authoritative tick, client prediction/interpolation, permissions, chat, and reconnect.
- **Data Packs**: JSON/TOML pack format for custom blocks, items, recipes, creatures, and 16×16 PNG textures, validated on load.

### 3.5 Android & Verification
- **Android**: `terraforge-android` (`cdylib`) built with `cargo-ndk` for `arm64-v8a`, `armeabi-v7a`, `x86_64` with `-C link-arg=-Wl,-z,max-page-size=16384` for 16 KB page alignment, packaged via Gradle (AGP 8.5.1+, targetSdk 36, minSdk 28, NDK r28+), signed with a generated release keystore kept outside git.
- **Desktop Testbed**: `terraforge-desktop-testbed` renders frames via Vulkan (`lavapipe` when headless), runs scripted bot playthroughs (punch tree → craft → portal → boss), fuzzes saves/packets, and captures real PNG screenshots into `progress/NN-name/`.
