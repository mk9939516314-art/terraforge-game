# TerraForge — Progress Log

## Current Status
- **Active Milestone**: Milestone 1 (Research, DESIGN.md, FEATURES.md, CI)
- **Last Updated**: 2026-12-29

## Done
- Inspected reference repository (`starling-client/starling`) for Android `android-activity` / Vulkan / NDK / Gradle patterns and crate versions.
- Installed Mesa `lavapipe`, `vulkan-tools`, `vulkan-validationlayers`, `glslang-tools`, `libvulkan-dev`, `xvfb`.
- Initialized `/home/antigravity/terraforge` git repository.
- Created `DESIGN.md`, `FEATURES.md`, `DECISIONS.md`.

## In Progress
- Setting up Android NDK 28.2, Rust Android targets, and `cargo-ndk`.
- Scaffolding the 10-crate Cargo workspace and `.github/workflows/ci.yml`.

## Next
- Complete Milestone 1 CI gate (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
- Proceed immediately to Milestone 2: Vulkan 1.1 triangle renderer + Android GameActivity APK + desktop testbed screenshot.

## How to Resume
```bash
cd /home/antigravity/terraforge
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
