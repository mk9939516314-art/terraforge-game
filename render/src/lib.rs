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

    #[test]
    fn default_render_config() {
        let cfg = RenderConfig::default();
        assert_eq!(cfg.preset, QualityPreset::Medium);
        assert_eq!(cfg.view_distance_chunks, 8);
    }
}
