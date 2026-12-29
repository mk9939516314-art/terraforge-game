use terraforge_core::{BlockId, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkPos};

pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

#[derive(Debug, Clone)]
pub struct ChunkColumn {
    pub pos: ChunkPos,
    blocks: Vec<BlockId>,
}

impl ChunkColumn {
    #[must_use]
    pub fn new_empty(pos: ChunkPos) -> Self {
        Self {
            pos,
            blocks: vec![BlockId::AIR; CHUNK_VOLUME],
        }
    }

    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_WIDTH + z) * CHUNK_WIDTH + x
    }

    #[must_use]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Self::index(x, y, z)]
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockId) {
        let idx = Self::index(x, y, z);
        self.blocks[idx] = block;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_column_set_get() {
        let mut col = ChunkColumn::new_empty(ChunkPos::new(0, 0));
        col.set(3, 128, 7, BlockId(5));
        assert_eq!(col.get(3, 128, 7), BlockId(5));
        assert_eq!(col.get(0, 0, 0), BlockId::AIR);
    }
}
