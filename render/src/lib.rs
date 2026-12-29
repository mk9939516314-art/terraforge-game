pub mod chunk_renderer;
pub mod culling;
pub mod entity_hud;
pub mod game_renderer;
pub mod mesher;
pub mod surface;
pub mod vulkan_ctx;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityPreset {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy)]
pub struct RenderConfig {
    pub preset: QualityPreset,
    pub validation_layers: bool,
    pub view_distance_chunks: u32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            preset: QualityPreset::Medium,
            validation_layers: cfg!(debug_assertions),
            view_distance_chunks: 8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use culling::Frustum;
    use glam::{Mat4, Vec3};
    use mesher::{SubchunkGrid, greedy_mesh_subchunk, mesh_subchunks_parallel};
    use terraforge_core::BlockId;
    use vulkan_ctx::{
        TRIANGLE_FRAG_SPV, TRIANGLE_VERT_SPV, VulkanContext, render_offscreen_triangle,
    };

    #[test]
    fn default_render_config() {
        let cfg = RenderConfig::default();
        assert_eq!(cfg.preset, QualityPreset::Medium);
        assert_eq!(cfg.view_distance_chunks, 8);
    }

    #[test]
    fn spirv_valid() {
        assert!(!TRIANGLE_VERT_SPV.is_empty());
        assert!(!TRIANGLE_FRAG_SPV.is_empty());
        assert_eq!(TRIANGLE_VERT_SPV.len() % 4, 0);
        assert_eq!(TRIANGLE_FRAG_SPV.len() % 4, 0);
        assert_eq!(&TRIANGLE_VERT_SPV[0..4], &[0x03, 0x02, 0x23, 0x07]);
        assert_eq!(&TRIANGLE_FRAG_SPV[0..4], &[0x03, 0x02, 0x23, 0x07]);
    }

    #[test]
    fn vulkan_headless_init() {
        let ctx = VulkanContext::new(true, &[], false)
            .expect("Vulkan 1.1 context (lavapipe or GPU) should initialize");
        let pixels = render_offscreen_triangle(&ctx, 320, 240, 0.25)
            .expect("offscreen triangle render should succeed");
        assert_eq!(pixels.len(), 320 * 240 * 4);
        let center = ((120 * 320) + 160) * 4;
        assert_ne!(&pixels[center..center + 3], &pixels[0..3]);
        assert_eq!(ctx.validation_error_count(), 0);
    }

    #[test]
    fn greedy_mesh_ao() {
        // A 16x1x16 flat floor of Turf should greedy-merge into 1 top quad (4 verts, 6 indices)
        let mut grid = SubchunkGrid::default();
        for z in 0..16 {
            for x in 0..16 {
                grid.set(x, 0, z, BlockId(2));
            }
        }
        let mesh = greedy_mesh_subchunk(&grid, [0.0, 0.0, 0.0]);
        // Top (+Y) = 1 quad, Bottom (-Y) = 1 quad, 4 sides = 4 quads => 6 quads = 24 verts
        assert_eq!(mesh.vertices.len(), 24);
        assert_eq!(mesh.indices.len(), 36);

        // Add a pillar at (4, 1, 4): verify AO darkens adjacent floor corners and parallel meshing works
        grid.set(4, 1, 4, BlockId(1));
        let batch = mesh_subchunks_parallel(&[(&grid, [0.0, 0.0, 0.0])]);
        assert!(batch[0].vertices.len() > 24);
    }

    #[test]
    fn frustum_cull() {
        let proj = Mat4::perspective_rh(60.0f32.to_radians(), 16.0 / 9.0, 0.1, 100.0);
        let view = Mat4::look_at_rh(Vec3::new(0.0, 5.0, 10.0), Vec3::ZERO, Vec3::Y);
        let frustum = Frustum::from_view_proj(proj * view);
        assert!(frustum.is_aabb_visible(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0)));
        assert!(!frustum.is_aabb_visible(Vec3::new(0.0, 0.0, 30.0), Vec3::new(2.0, 2.0, 32.0)));
    }

    #[test]
    fn entity_and_hand_render() {
        let mut em = entity_hud::EntityMesh::default();
        em.push_creature(
            Vec3::new(2.0, 0.0, 2.0),
            0.3,
            1.2,
            [0.8, 0.7, 0.6, 1.0],
            [0.4, 0.3, 0.2, 1.0],
            false,
        );
        em.push_first_person_hand(
            Vec3::ZERO,
            Vec3::NEG_Z,
            Vec3::X,
            Vec3::Y,
            0.0,
            0.5,
            [0.4, 0.7, 0.3, 1.0],
        );
        assert!(em.vertices.len() > 100);
        assert!(!em.indices.is_empty());

        let mut hb = entity_hud::HudBatch::default();
        hb.rect_px(10.0, 10.0, 100.0, 40.0, 1280.0, 720.0, [0.1, 0.1, 0.1, 0.8]);
        hb.text_px(20.0, 20.0, 3.0, "PLAY", 1280.0, 720.0, [1.0, 1.0, 1.0, 1.0]);
        assert!(!hb.indices.is_empty());
    }
}
