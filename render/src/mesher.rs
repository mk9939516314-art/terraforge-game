use bytemuck::{Pod, Zeroable};
use rayon::prelude::*;
use terraforge_core::{BlockId, CHUNK_WIDTH, SUBCHUNK_HEIGHT};
use terraforge_data::textures::TextureLayer;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ChunkVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tex_layer: u32,
    /// Packed: bits 0..8 = AO (0..255), bits 8..16 = sky light (0..255), bits 16..24 = block light (0..255)
    pub light_ao: u32,
}

#[derive(Debug, Default, Clone)]
pub struct ChunkMesh {
    pub vertices: Vec<ChunkVertex>,
    pub indices: Vec<u32>,
}

/// Abstracts voxel block + light lookup across subchunk boundaries for meshing.
pub trait VoxelSample: Sync {
    fn block_at(&self, x: i32, y: i32, z: i32) -> BlockId;
    fn sky_light_at(&self, x: i32, y: i32, z: i32) -> u8;
    fn block_light_at(&self, x: i32, y: i32, z: i32) -> u8;
}

/// Simple in-memory 16x16x16 subchunk for fast meshing & tests.
pub struct SubchunkGrid {
    pub blocks: Vec<BlockId>,
    pub sky_light: Vec<u8>,
    pub block_light: Vec<u8>,
}

impl Default for SubchunkGrid {
    fn default() -> Self {
        let len = CHUNK_WIDTH * SUBCHUNK_HEIGHT * CHUNK_WIDTH;
        Self {
            blocks: vec![BlockId::AIR; len],
            sky_light: vec![15; len],
            block_light: vec![0; len],
        }
    }
}

impl SubchunkGrid {
    #[inline]
    fn idx(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_WIDTH + z) * CHUNK_WIDTH + x
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, id: BlockId) {
        let i = Self::idx(x, y, z);
        self.blocks[i] = id;
    }

    pub fn set_light(&mut self, x: usize, y: usize, z: usize, sky: u8, blk: u8) {
        let i = Self::idx(x, y, z);
        self.sky_light[i] = sky.min(15);
        self.block_light[i] = blk.min(15);
    }
}

impl VoxelSample for SubchunkGrid {
    fn block_at(&self, x: i32, y: i32, z: i32) -> BlockId {
        if x < 0
            || y < 0
            || z < 0
            || x >= CHUNK_WIDTH as i32
            || y >= SUBCHUNK_HEIGHT as i32
            || z >= CHUNK_WIDTH as i32
        {
            return BlockId::AIR;
        }
        self.blocks[Self::idx(x as usize, y as usize, z as usize)]
    }

    fn sky_light_at(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 0
            || y < 0
            || z < 0
            || x >= CHUNK_WIDTH as i32
            || y >= SUBCHUNK_HEIGHT as i32
            || z >= CHUNK_WIDTH as i32
        {
            return 15;
        }
        self.sky_light[Self::idx(x as usize, y as usize, z as usize)]
    }

    fn block_light_at(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 0
            || y < 0
            || z < 0
            || x >= CHUNK_WIDTH as i32
            || y >= SUBCHUNK_HEIGHT as i32
            || z >= CHUNK_WIDTH as i32
        {
            return 0;
        }
        self.block_light[Self::idx(x as usize, y as usize, z as usize)]
    }
}

#[must_use]
pub fn is_opaque(id: BlockId) -> bool {
    id != BlockId::AIR && id != BlockId(8) // 8 = Water
}

#[must_use]
pub fn block_face_texture(id: BlockId, face_dir: usize) -> TextureLayer {
    match id.0 {
        1 => TextureLayer::Stone,
        2 => match face_dir {
            2 => TextureLayer::TurfTop,  // +Y
            3 => TextureLayer::Loam,     // -Y
            _ => TextureLayer::TurfSide, // sides
        },
        3 => TextureLayer::Loam,
        4 => TextureLayer::Sand,
        5 => match face_dir {
            2 | 3 => TextureLayer::TimberTop,
            _ => TextureLayer::TimberBark,
        },
        6 => TextureLayer::Leaves,
        7 => TextureLayer::OreCopper,
        8 => TextureLayer::Water,
        9 => TextureLayer::Bedrock,
        10 => TextureLayer::Planks,
        _ => TextureLayer::Stone,
    }
}

fn vertex_ao(side1: bool, side2: bool, corner: bool) -> u8 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u8 + side2 as u8 + corner as u8)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CellKey {
    tex: u16,
    ao: [u8; 4],
    sky: u8,
    blk: u8,
}

/// Greedy meshes a 16x16x16 subchunk with face culling, 4-neighbor AO, and smooth lighting.
#[must_use]
pub fn greedy_mesh_subchunk(sample: &dyn VoxelSample, origin: [f32; 3]) -> ChunkMesh {
    let mut mesh = ChunkMesh::default();
    let w = CHUNK_WIDTH as i32;
    let h = SUBCHUNK_HEIGHT as i32;

    // Face directions: 0=+X, 1=-X, 2=+Y, 3=-Y, 4=+Z, 5=-Z
    let normals: [[f32; 3]; 6] = [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    let dirs: [[i32; 3]; 6] = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    // (u_axis, v_axis) for each face
    let axes: [(usize, usize, usize); 6] = [
        (0, 2, 1), // +X: slice X, u=Z, v=Y
        (0, 2, 1), // -X
        (1, 0, 2), // +Y: slice Y, u=X, v=Z
        (1, 0, 2), // -Y
        (2, 0, 1), // +Z: slice Z, u=X, v=Y
        (2, 0, 1), // -Z
    ];

    for face in 0..6 {
        let (d_axis, u_axis, v_axis) = axes[face];
        let d_lim = if d_axis == 1 { h } else { w };
        let u_lim = if u_axis == 1 { h } else { w };
        let v_lim = if v_axis == 1 { h } else { w };
        let dir = dirs[face];
        let normal = normals[face];

        let mut mask: Vec<Option<CellKey>> = vec![None; (u_lim * v_lim) as usize];

        for d in 0..d_lim {
            mask.fill(None);
            for v in 0..v_lim {
                for u in 0..u_lim {
                    let mut p = [0i32; 3];
                    p[d_axis] = d;
                    p[u_axis] = u;
                    p[v_axis] = v;

                    let blk = sample.block_at(p[0], p[1], p[2]);
                    if !is_opaque(blk) {
                        continue;
                    }
                    let np = [p[0] + dir[0], p[1] + dir[1], p[2] + dir[2]];
                    if is_opaque(sample.block_at(np[0], np[1], np[2])) {
                        continue;
                    }

                    // Compute 4 corner AO values on the neighbor plane np
                    let solid = |du: i32, dv: i32| {
                        let mut q = np;
                        q[u_axis] += du;
                        q[v_axis] += dv;
                        is_opaque(sample.block_at(q[0], q[1], q[2]))
                    };
                    let ao00 = vertex_ao(solid(-1, 0), solid(0, -1), solid(-1, -1));
                    let ao10 = vertex_ao(solid(1, 0), solid(0, -1), solid(1, -1));
                    let ao11 = vertex_ao(solid(1, 0), solid(0, 1), solid(1, 1));
                    let ao01 = vertex_ao(solid(-1, 0), solid(0, 1), solid(-1, 1));

                    let sky = sample.sky_light_at(np[0], np[1], np[2]);
                    let bl = sample.block_light_at(np[0], np[1], np[2]);
                    let tex = block_face_texture(blk, face) as u16;

                    mask[(v * u_lim + u) as usize] = Some(CellKey {
                        tex,
                        ao: [ao00, ao10, ao11, ao01],
                        sky,
                        blk: bl,
                    });
                }
            }

            // Greedy 2D merge
            for v in 0..v_lim {
                let mut u = 0;
                while u < u_lim {
                    let Some(key) = mask[(v * u_lim + u) as usize] else {
                        u += 1;
                        continue;
                    };
                    let mut quad_w = 1;
                    while u + quad_w < u_lim && mask[(v * u_lim + u + quad_w) as usize] == Some(key)
                    {
                        quad_w += 1;
                    }
                    let mut quad_h = 1;
                    'outer: while v + quad_h < v_lim {
                        for k in 0..quad_w {
                            if mask[((v + quad_h) * u_lim + u + k) as usize] != Some(key) {
                                break 'outer;
                            }
                        }
                        quad_h += 1;
                    }

                    // Clear merged cells
                    for dv in 0..quad_h {
                        for du in 0..quad_w {
                            mask[((v + dv) * u_lim + u + du) as usize] = None;
                        }
                    }

                    let plane_d = d as f32 + if dir[d_axis] > 0 { 1.0 } else { 0.0 };
                    let mut c00 = [0.0f32; 3];
                    let mut c10 = [0.0f32; 3];
                    let mut c11 = [0.0f32; 3];
                    let mut c01 = [0.0f32; 3];

                    for c in [&mut c00, &mut c10, &mut c11, &mut c01] {
                        c[d_axis] = plane_d;
                    }
                    c00[u_axis] = u as f32;
                    c00[v_axis] = v as f32;
                    c10[u_axis] = (u + quad_w) as f32;
                    c10[v_axis] = v as f32;
                    c11[u_axis] = (u + quad_w) as f32;
                    c11[v_axis] = (v + quad_h) as f32;
                    c01[u_axis] = u as f32;
                    c01[v_axis] = (v + quad_h) as f32;

                    for c in [&mut c00, &mut c10, &mut c11, &mut c01] {
                        c[0] += origin[0];
                        c[1] += origin[1];
                        c[2] += origin[2];
                    }

                    let pack = |ao: u8| -> u32 {
                        let ao_u = (ao as u32) * 85; // 0, 85, 170, 255
                        let sky_u = ((key.sky as u32) * 17) << 8;
                        let blk_u = ((key.blk as u32) * 17) << 16;
                        ao_u | sky_u | blk_u
                    };

                    let uw = quad_w as f32;
                    let vh = quad_h as f32;
                    let base = mesh.vertices.len() as u32;
                    mesh.vertices.extend_from_slice(&[
                        ChunkVertex {
                            position: c00,
                            normal,
                            uv: [0.0, 0.0],
                            tex_layer: key.tex as u32,
                            light_ao: pack(key.ao[0]),
                        },
                        ChunkVertex {
                            position: c10,
                            normal,
                            uv: [uw, 0.0],
                            tex_layer: key.tex as u32,
                            light_ao: pack(key.ao[1]),
                        },
                        ChunkVertex {
                            position: c11,
                            normal,
                            uv: [uw, vh],
                            tex_layer: key.tex as u32,
                            light_ao: pack(key.ao[2]),
                        },
                        ChunkVertex {
                            position: c01,
                            normal,
                            uv: [0.0, vh],
                            tex_layer: key.tex as u32,
                            light_ao: pack(key.ao[3]),
                        },
                    ]);

                    // Flip winding for negative-facing normals to keep consistent CCW front faces,
                    // and flip diagonal based on AO to prevent anisotropy.
                    let flip_diag = (key.ao[0] + key.ao[2]) < (key.ao[1] + key.ao[3]);
                    let positive = dir[d_axis] > 0;
                    // +X (face 0) and +Z (face 4) need reversed u/v cross product relative to +Y
                    let ccw = match face {
                        0 | 2 | 5 => !positive,
                        _ => positive,
                    };

                    if flip_diag {
                        if ccw {
                            mesh.indices.extend_from_slice(&[
                                base + 1,
                                base + 2,
                                base + 3,
                                base + 3,
                                base,
                                base + 1,
                            ]);
                        } else {
                            mesh.indices.extend_from_slice(&[
                                base + 1,
                                base + 3,
                                base + 2,
                                base + 3,
                                base + 1,
                                base,
                            ]);
                        }
                    } else if ccw {
                        mesh.indices.extend_from_slice(&[
                            base,
                            base + 1,
                            base + 2,
                            base + 2,
                            base + 3,
                            base,
                        ]);
                    } else {
                        mesh.indices.extend_from_slice(&[
                            base,
                            base + 2,
                            base + 1,
                            base + 2,
                            base,
                            base + 3,
                        ]);
                    }

                    u += quad_w;
                }
            }
        }
    }

    mesh
}

/// Meshes multiple subchunks in parallel on worker threads using rayon.
#[must_use]
pub fn mesh_subchunks_parallel(jobs: &[(&SubchunkGrid, [f32; 3])]) -> Vec<ChunkMesh> {
    jobs.par_iter()
        .map(|(grid, origin)| greedy_mesh_subchunk(*grid, *origin))
        .collect()
}
