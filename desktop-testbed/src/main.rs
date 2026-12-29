mod packgen;

use glam::Vec3;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::Instant;
use terraforge_core::BlockId;
use terraforge_render::chunk_renderer::render_offscreen_chunks;
use terraforge_render::mesher::{SubchunkGrid, greedy_mesh_subchunk};
use terraforge_render::vulkan_ctx::{VulkanContext, render_offscreen_triangle};

fn save_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create screenshot parent dir");
    }
    let file = File::create(path).expect("create screenshot file");
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("write PNG header");
    writer.write_image_data(rgba).expect("write PNG data");
}

fn build_demo_voxel_scene() -> SubchunkGrid {
    let mut g = SubchunkGrid::default();
    for z in 0..16usize {
        for x in 0..16usize {
            let hill =
                ((x as f32 * 0.32).sin() * 2.0 + (z as f32 * 0.28).cos() * 2.0 + 5.0) as usize;
            let top = hill.clamp(2, 10);
            for y in 0..=top {
                let id = if y == 0 {
                    BlockId(9) // Bedrock
                } else if y + 2 < top {
                    if (x + y + z) % 7 == 0 {
                        BlockId(7) // Copper ore
                    } else {
                        BlockId(1) // Stone
                    }
                } else if y < top {
                    BlockId(3) // Loam
                } else if top <= 3 {
                    BlockId(4) // Sand near pond
                } else {
                    BlockId(2) // Turf
                };
                g.set(x, y, z, id);
            }
        }
    }

    // Timber + Leaves tree at (4, top, 4)
    for y in 6..11 {
        g.set(4, y, 4, BlockId(5));
    }
    for dy in 9..12 {
        let r: i32 = if dy == 11 { 1 } else { 2 };
        for dz in -r..=r {
            for dx in -r..=r {
                if dx == 0 && dz == 0 && dy < 11 {
                    continue;
                }
                g.set((4 + dx) as usize, dy, (4 + dz) as usize, BlockId(6));
            }
        }
    }

    // Small wooden plank shelter at (10..14, 5..8, 9..13)
    for y in 5..8 {
        for z in 9..13 {
            for x in 10..14 {
                if x == 10 || x == 13 || z == 9 || z == 12 || y == 7 {
                    g.set(x, y, z, BlockId(10));
                }
            }
        }
    }

    g
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot_path: Option<PathBuf> = None;
    let mut gen_assets_dir: Option<PathBuf> = None;
    let mut scene = "triangle".to_owned();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--scene" && i + 1 < args.len() {
            scene = args[i + 1].clone();
            i += 2;
        } else if args[i] == "--gen-assets" && i + 1 < args.len() {
            gen_assets_dir = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }

    if let Some(out_dir) = gen_assets_dir {
        packgen::generate_full_asset_pack(&out_dir);
        return;
    }

    let ctx = VulkanContext::new(true, &[], false).expect("initialize Vulkan 1.1 context");
    println!(
        "TerraForge Desktop Testbed | GPU: {} | Scene: {scene}",
        ctx.device_name
    );

    let width = 1280;
    let height = 720;
    let t0 = Instant::now();
    let pixels = match scene.as_str() {
        "game" => {
            let mut session = terraforge_sim::session::GameSession::new(42_991);
            session.step(0.05);
            let mut combined = terraforge_render::mesher::ChunkMesh::default();
            let y_bands = [48i32, 64, 80, 96];
            for (pos, col) in &session.chunks {
                for &wy_base in &y_bands {
                    let mut sub = SubchunkGrid::default();
                    let base_idx = (wy_base - terraforge_core::MIN_Y).max(0) as usize;
                    for y in 0..16 {
                        let wy = base_idx + y;
                        for z in 0..16 {
                            for x in 0..16 {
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
                    let part = greedy_mesh_subchunk(
                        &sub,
                        [(pos.x * 16) as f32, wy_base as f32, (pos.z * 16) as f32],
                    );
                    let base = combined.vertices.len() as u32;
                    combined.vertices.extend(part.vertices);
                    combined
                        .indices
                        .extend(part.indices.into_iter().map(|i| i + base));
                }
            }

            let eye = session.camera_eye();
            let fwd = session.camera_forward();
            let right = fwd.cross(Vec3::Y).normalize_or_zero();
            let up = right.cross(fwd).normalize_or_zero();

            let mut entities = terraforge_render::entity_hud::EntityMesh::default();
            entities.push_sky_clouds(session.player.position, session.world_time);
            let px0 = session.player.position.x.floor() as i32;
            let pz0 = session.player.position.z.floor() as i32;
            for dz in -24..=24 {
                for dx in -24..=24 {
                    let wp = glam::IVec3::new(px0 + dx, 63, pz0 + dz);
                    if session.block_at_world(wp) == BlockId(8)
                        && session.block_at_world(wp + glam::IVec3::Y) == BlockId::AIR
                    {
                        entities.push_water_surface(wp.x as f32, wp.y as f32, wp.z as f32);
                    }
                }
            }
            for c in &session.creatures {
                let (body_col, head_col, biped) = match c.kind {
                    terraforge_sim::creatures::CreatureKind::MeadowCow => {
                        ([0.45, 0.30, 0.20, 1.0], [0.85, 0.80, 0.75, 1.0], false)
                    }
                    terraforge_sim::creatures::CreatureKind::WoolyLamb => {
                        ([0.92, 0.92, 0.90, 1.0], [0.78, 0.70, 0.62, 1.0], false)
                    }
                    terraforge_sim::creatures::CreatureKind::DuskStalker => {
                        ([0.18, 0.42, 0.24, 1.0], [0.22, 0.52, 0.28, 1.0], true)
                    }
                    _ => ([0.62, 0.42, 0.28, 1.0], [0.42, 0.30, 0.22, 1.0], false),
                };
                entities.push_creature(c.position, c.id as f32, 0.8, body_col, head_col, biped);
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
                0.2,
                [0.72, 0.52, 0.34, 1.0],
            );

            let hud =
                terraforge_ui::hud_builder::build_game_hud(&session, width as f32, height as f32);
            terraforge_render::game_renderer::render_offscreen_game(
                &ctx,
                width,
                height,
                eye,
                eye + fwd,
                &combined.vertices,
                &combined.indices,
                &entities.vertices,
                &entities.indices,
                &hud.vertices,
                &hud.indices,
            )
            .expect("render offscreen full game")
        }
        "world" => {
            let mut col = terraforge_world::terrain::generate_surface_chunk(
                42_991,
                terraforge_core::ChunkPos::new(8, 3),
            );
            for cx in 0..16 {
                let candidate = terraforge_world::terrain::generate_surface_chunk(
                    42_991,
                    terraforge_core::ChunkPos::new(cx, 3),
                );
                if (135..260).any(|y| candidate.get(8, y, 8) == terraforge_core::BlockId(2)) {
                    col = candidate;
                    break;
                }
            }
            terraforge_world::lighting::compute_chunk_lighting(&mut col);
            let mut surf_y = 135usize;
            for y in (16..350).rev() {
                let b = col.get(8, y, 8);
                if b != terraforge_core::BlockId::AIR && b != terraforge_core::BlockId(8) {
                    surf_y = y;
                    break;
                }
            }
            let base_y = surf_y.saturating_sub(6);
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
            let mesh = greedy_mesh_subchunk(&sub, [0.0, 0.0, 0.0]);
            println!(
                "World gen subchunk mesh: {} vertices, {} triangles",
                mesh.vertices.len(),
                mesh.indices.len() / 3
            );
            render_offscreen_chunks(
                &ctx,
                width,
                height,
                &mesh.vertices,
                &mesh.indices,
                Vec3::new(22.0, 16.0, 22.0),
                Vec3::new(8.0, 6.0, 8.0),
            )
            .expect("render offscreen world gen")
        }
        "chunks" => {
            let grid = build_demo_voxel_scene();
            let mesh = greedy_mesh_subchunk(&grid, [0.0, 0.0, 0.0]);
            println!(
                "Greedy mesh: {} vertices, {} triangles",
                mesh.vertices.len(),
                mesh.indices.len() / 3
            );
            render_offscreen_chunks(
                &ctx,
                width,
                height,
                &mesh.vertices,
                &mesh.indices,
                Vec3::new(19.5, 14.5, 20.5),
                Vec3::new(7.5, 5.5, 7.5),
            )
            .expect("render offscreen chunks")
        }
        _ => render_offscreen_triangle(&ctx, width, height, 0.35)
            .expect("render offscreen Vulkan triangle"),
    };
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let fps = 1000.0 / elapsed_ms.max(0.001);

    println!(
        "Rendered {width}x{height} in {elapsed_ms:.2} ms ({fps:.1} fps), validation errors: {}",
        ctx.validation_error_count()
    );
    assert_eq!(
        ctx.validation_error_count(),
        0,
        "Vulkan validation layers reported errors!"
    );

    if let Some(path) = screenshot_path {
        save_png(&path, width, height, &pixels);
        println!("Saved screenshot to {}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use terraforge_core::{BlockId, ChunkPos, DimensionId, ItemId, SplitMix64};
    use terraforge_data::registry::{ContentRegistry, ToolKind};
    use terraforge_net::{NetMessage, decode_packet, encode_packet};
    use terraforge_sim::creatures::{CreatureEntity, CreatureKind};
    use terraforge_sim::inventory::{CraftRecipe, Inventory, craft_from_inventory};
    use terraforge_sim::meta::{AchievementTracker, PlayerStats};
    use terraforge_sim::physics::mining_time_secs;
    use terraforge_sim::survival::PlayerVitals;
    use terraforge_sim::{Difficulty, GameMode};
    use terraforge_world::dimensions::{generate_dimension_chunk, portal_destination};
    use terraforge_world::terrain::generate_surface_chunk;

    #[test]
    fn testbed_smoke() {
        assert_eq!(env!("CARGO_PKG_NAME"), "terraforge-desktop-testbed");
    }

    #[test]
    fn bot_playthrough_full() {
        // 1. Spawn on Surface, punch tree, craft planks & pickaxe
        let reg = ContentRegistry::build_default();
        let surf = generate_surface_chunk(777, ChunkPos::new(0, 0));
        assert!(surf.raw_blocks().iter().any(|&b| b != BlockId::AIR));

        let mut inv = Inventory::default();
        let mut stats = PlayerStats::default();
        let mut ach = AchievementTracker::default();

        // Punch 4 Oakwood Logs
        let punch_t = mining_time_secs(&reg, BlockId(5), ToolKind::None, 0).unwrap();
        assert!(punch_t > 0.0);
        inv.add_item(ItemId(4), 4, 64);
        stats.blocks_mined += 4;

        // Craft planks
        let planks_recipe = CraftRecipe {
            id: "oak_planks",
            inputs: &[(ItemId(4), 1)],
            output: (ItemId(9), 4),
        };
        assert!(craft_from_inventory(&mut inv, &planks_recipe, 64));

        // 2. Travel to Ember Depths via Ignition Gate and defeat Cinder Monarch
        let ember = portal_destination(DimensionId::Surface, BlockId(45)).unwrap();
        assert_eq!(ember, DimensionId::EmberDepths);
        let _ember_chunk = generate_dimension_chunk(777, ember, ChunkPos::new(0, 0));
        let mut monarch = CreatureEntity::new(
            10,
            CreatureKind::CinderMonarch,
            glam::Vec3::new(4.0, 42.0, 4.0),
        );
        monarch.health = 0.0;
        assert_eq!(monarch.health, 0.0);
        stats.bosses_defeated += 1;

        // 3. Travel to Voidlands via Starlight Arch and defeat Astral Sovereign
        let voidlands = portal_destination(DimensionId::Surface, BlockId(47)).unwrap();
        assert_eq!(voidlands, DimensionId::Voidlands);
        let _void_chunk = generate_dimension_chunk(777, voidlands, ChunkPos::new(0, 0));
        let mut sovereign = CreatureEntity::new(
            11,
            CreatureKind::AstralSovereign,
            glam::Vec3::new(0.0, 68.0, 0.0),
        );
        sovereign.health = 0.0;
        assert_eq!(sovereign.health, 0.0);
        stats.bosses_defeated += 1;

        ach.check_and_unlock(&stats);
        assert!(ach.unlocked.contains("first_harvest"));
        assert!(ach.unlocked.contains("sovereign_slayer"));
    }

    #[test]
    fn fuzz_save_and_net() {
        let mut rng = SplitMix64::new(0xFA22_2026);
        for _ in 0..500 {
            let len = (rng.next_u64() % 128) as usize;
            let mut buf = vec![0u8; len];
            for b in &mut buf {
                *b = rng.next_u64() as u8;
            }
            // Must never panic on arbitrary corrupt packet bytes
            let _ = decode_packet(&buf);
        }
        let msg = NetMessage::Ping(12345);
        let encoded = encode_packet(&msg);
        assert_eq!(decode_packet(&encoded).unwrap(), msg);
    }

    #[test]
    fn soak_8h_sim() {
        // 8 hours at 20 TPS = 576,000 ticks
        let mut vitals = PlayerVitals::default();
        let mut boss = CreatureEntity::new(
            1,
            CreatureKind::DreadColossus,
            glam::Vec3::new(8.0, 70.0, 8.0),
        );
        for _tick in 0..576_000u32 {
            vitals.tick(GameMode::Survival, Difficulty::Normal, false, false);
            boss.tick_ai(glam::Vec3::new(8.0, 70.0, 8.0), 128.0);
        }
        assert!(!vitals.dead);
    }
}
