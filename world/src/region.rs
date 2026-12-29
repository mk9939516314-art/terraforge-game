use crate::ChunkColumn;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use terraforge_core::{BlockId, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkPos, TerraError};

pub const WORLD_FORMAT_VERSION: u32 = 1;
const MAGIC: &[u8; 4] = b"TFR1";

/// Serializes a chunk column with LZ4 compression, CRC32C checksum, and format version,
/// writing atomically via `.tmp` + `.bak` backup.
pub fn save_chunk_file(dir: &Path, col: &ChunkColumn) -> Result<(), TerraError> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("chunk_{}_{}.tfc", col.pos.x, col.pos.z));
    let tmp_path = dir.join(format!("chunk_{}_{}.tfc.tmp", col.pos.x, col.pos.z));
    let bak_path = dir.join(format!("chunk_{}_{}.tfc.bak", col.pos.x, col.pos.z));

    let raw_bytes: Vec<u8> = col
        .raw_blocks()
        .iter()
        .flat_map(|b| b.0.to_le_bytes())
        .collect();
    let compressed = lz4_flex::compress_prepend_size(&raw_bytes);
    let crc = crc32fast::hash(&compressed);

    let mut out = Vec::with_capacity(16 + compressed.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&WORLD_FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&compressed);

    fs::write(&tmp_path, &out)?;
    if path.exists() {
        let _ = fs::copy(&path, &bak_path);
    }
    fs::rename(&tmp_path, &path)?;
    Ok(())
}

fn decode_chunk_bytes(pos: ChunkPos, bytes: &[u8]) -> Result<ChunkColumn, TerraError> {
    if bytes.len() < 16 || &bytes[0..4] != MAGIC {
        return Err(TerraError::Corrupt("Invalid chunk magic header".to_owned()));
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().expect("4 bytes"));
    let expected_crc = u32::from_le_bytes(bytes[8..12].try_into().expect("4 bytes"));
    let payload_len = u32::from_le_bytes(bytes[12..16].try_into().expect("4 bytes")) as usize;
    if bytes.len() < 16 + payload_len {
        return Err(TerraError::Corrupt("Truncated chunk payload".to_owned()));
    }
    let payload = &bytes[16..16 + payload_len];
    if crc32fast::hash(payload) != expected_crc {
        return Err(TerraError::Corrupt(
            "Chunk CRC32 checksum mismatch".to_owned(),
        ));
    }

    let decompressed = lz4_flex::decompress_size_prepended(payload)
        .map_err(|e| TerraError::Corrupt(format!("LZ4 decompress failed: {e}")))?;
    let expected_len = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH * 2;
    if decompressed.len() != expected_len {
        return Err(TerraError::Corrupt(format!(
            "Unexpected chunk byte length {} != {expected_len}",
            decompressed.len()
        )));
    }
    let _migrated_from = version; // Versioned migration hook

    let blocks: Vec<BlockId> = decompressed
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| BlockId(u16::from_le_bytes(*c)))
        .collect();
    Ok(ChunkColumn::from_raw_blocks(pos, blocks))
}

/// Loads a chunk column, automatically falling back to `.bak` if primary is corrupted.
pub fn load_chunk_file(dir: &Path, pos: ChunkPos) -> Result<ChunkColumn, TerraError> {
    let path = dir.join(format!("chunk_{}_{}.tfc", pos.x, pos.z));
    let bak_path = dir.join(format!("chunk_{}_{}.tfc.bak", pos.x, pos.z));

    match fs::read(&path) {
        Ok(bytes) => match decode_chunk_bytes(pos, &bytes) {
            Ok(col) => Ok(col),
            Err(primary_err) => {
                if let Ok(bak_bytes) = fs::read(&bak_path) {
                    decode_chunk_bytes(pos, &bak_bytes)
                } else {
                    Err(primary_err)
                }
            }
        },
        Err(e) => {
            if let Ok(bak_bytes) = fs::read(&bak_path) {
                decode_chunk_bytes(pos, &bak_bytes)
            } else {
                Err(e.into())
            }
        }
    }
}

/// In-memory region cache for 32x32 chunk columns.
#[derive(Default)]
pub struct RegionCache {
    pub chunks: HashMap<ChunkPos, ChunkColumn>,
}
