use crate::ChunkColumn;
use std::collections::VecDeque;
use terraforge_core::{BlockId, CHUNK_HEIGHT, CHUNK_WIDTH};

#[inline]
fn is_light_blocking(id: BlockId) -> bool {
    id != BlockId::AIR && id != BlockId(8) && id != BlockId(6)
}

#[inline]
fn emission(id: BlockId) -> u8 {
    match id.0 {
        11 => 14, // Torch Ember
        12 => 15, // Magma / Lava
        13 => 12, // Glowing Crystal
        _ => 0,
    }
}

/// Computes initial sky light (column pass + BFS spread) and block light (BFS) for a chunk column.
pub fn compute_chunk_lighting(col: &mut ChunkColumn) {
    let mut sky_q: VecDeque<(usize, usize, usize, u8)> = VecDeque::new();
    let mut blk_q: VecDeque<(usize, usize, usize, u8)> = VecDeque::new();

    for z in 0..CHUNK_WIDTH {
        for x in 0..CHUNK_WIDTH {
            let mut sun = 15u8;
            for y in (0..CHUNK_HEIGHT).rev() {
                let id = col.get(x, y, z);
                if is_light_blocking(id) {
                    sun = 0;
                } else if id == BlockId(8) || id == BlockId(6) {
                    sun = sun.saturating_sub(2);
                }
                col.set_sky_light(x, y, z, sun);
                if sun > 1 && !is_light_blocking(id) {
                    sky_q.push_back((x, y, z, sun));
                }
                let em = emission(id);
                if em > 0 {
                    col.set_block_light(x, y, z, em);
                    blk_q.push_back((x, y, z, em));
                } else {
                    col.set_block_light(x, y, z, 0);
                }
            }
        }
    }

    let dirs: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];

    while let Some((x, y, z, lvl)) = sky_q.pop_front() {
        if lvl <= 1 {
            continue;
        }
        let next_lvl = lvl - 1;
        for (dx, dy, dz) in dirs {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0
                || ny < 0
                || nz < 0
                || nx >= CHUNK_WIDTH as i32
                || ny >= CHUNK_HEIGHT as i32
                || nz >= CHUNK_WIDTH as i32
            {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            if !is_light_blocking(col.get(ux, uy, uz)) && col.sky_light(ux, uy, uz) < next_lvl {
                col.set_sky_light(ux, uy, uz, next_lvl);
                sky_q.push_back((ux, uy, uz, next_lvl));
            }
        }
    }

    while let Some((x, y, z, lvl)) = blk_q.pop_front() {
        if lvl <= 1 {
            continue;
        }
        let next_lvl = lvl - 1;
        for (dx, dy, dz) in dirs {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0
                || ny < 0
                || nz < 0
                || nx >= CHUNK_WIDTH as i32
                || ny >= CHUNK_HEIGHT as i32
                || nz >= CHUNK_WIDTH as i32
            {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            if !is_light_blocking(col.get(ux, uy, uz)) && col.block_light(ux, uy, uz) < next_lvl {
                col.set_block_light(ux, uy, uz, next_lvl);
                blk_q.push_back((ux, uy, uz, next_lvl));
            }
        }
    }
}
