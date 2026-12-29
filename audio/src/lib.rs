use glam::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct ListenerState {
    pub position: Vec3,
    pub forward: Vec3,
    pub master_volume: f32,
}

impl Default for ListenerState {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            master_volume: 1.0,
        }
    }
}

#[must_use]
pub fn attenuate_3d(listener: Vec3, source: Vec3, max_dist: f32) -> f32 {
    if max_dist <= 0.0 {
        return 0.0;
    }
    let d = listener.distance(source);
    (1.0 - (d / max_dist)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attenuation_bounds() {
        assert!((attenuate_3d(Vec3::ZERO, Vec3::ZERO, 16.0) - 1.0).abs() < 1e-6);
        assert!(attenuate_3d(Vec3::ZERO, Vec3::new(32.0, 0.0, 0.0), 16.0).abs() < 1e-6);
    }
}
