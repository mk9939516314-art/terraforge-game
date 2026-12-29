# TerraForge — Build & Verification Instructions

## Prerequisites
- Rust stable (`1.95+` / `1.100.0`) with targets:
  ```bash
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  ```
- `cargo-ndk` (`cargo install cargo-ndk --locked`)
- Vulkan SDK / `glslang-tools` (`glslangValidator`), `mesa-vulkan-drivers` (`lavapipe` for headless CI), `vulkan-validationlayers`
- Android SDK (`platforms;android-36`, `build-tools;35.0.0`, `ndk;28.2.13676358`), JDK 21, Gradle 8.8+

## Host Checks & Tests
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Desktop Testbed Screenshots (lavapipe)
```bash
cargo run -p terraforge-desktop-testbed -- --scene triangle --screenshot progress/02-vulkan-triangle/desktop_triangle.png
cargo run -p terraforge-desktop-testbed -- --scene chunks --screenshot progress/03-chunks-meshing/desktop_chunks.png
cargo run -p terraforge-desktop-testbed -- --scene world --screenshot progress/04-world-gen-lighting/desktop_world.png
```

## Signed Release Android APK
```bash
TERRAFORGE_KEYSTORE=/path/to/terraforge-release.keystore \
TERRAFORGE_KEYSTORE_PASS=<password> \
TERRAFORGE_KEY_ALIAS=terraforge \
TERRAFORGE_KEY_PASS=<password> \
./scripts/build_android.sh
```
Output: `dist/TerraForge.apk` and `dist/TerraForge.apk.sha256`.
