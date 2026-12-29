use serde::{Deserialize, Serialize};
use terraforge_core::BlockId;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockDef {
    pub id: BlockId,
    pub key: String,
    pub name_en: String,
    pub name_hi: String,
    pub solid: bool,
    pub transparent: bool,
    pub hardness: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackManifest {
    pub id: String,
    pub version: String,
    pub description: String,
}

#[must_use]
pub fn validate_pack_manifest(manifest: &PackManifest) -> bool {
    !manifest.id.trim().is_empty() && !manifest.version.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_validation() {
        let valid = PackManifest {
            id: "base".to_owned(),
            version: "0.1.0".to_owned(),
            description: "Core pack".to_owned(),
        };
        assert!(validate_pack_manifest(&valid));
    }
}
