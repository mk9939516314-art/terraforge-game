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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundEvent {
    BlockBreak,
    BlockPlace,
    Footstep,
    SwordSwing,
    PortalHum,
    UiClick,
    AmbientChord,
}

#[must_use]
pub fn attenuate_3d(listener: Vec3, source: Vec3, max_dist: f32) -> f32 {
    if max_dist <= 0.0 {
        return 0.0;
    }
    let d = listener.distance(source);
    (1.0 - (d / max_dist)).clamp(0.0, 1.0)
}

/// Procedural PCM synthesizer (44.1 kHz mono f32 samples) for original game audio.
#[must_use]
pub fn synthesize_pcm(event: SoundEvent, sample_rate: u32, duration_ms: u32) -> Vec<f32> {
    let total = ((sample_rate as u64 * duration_ms as u64) / 1000).max(1) as usize;
    let base_freq = match event {
        SoundEvent::BlockBreak => 140.0f32,
        SoundEvent::BlockPlace => 220.0,
        SoundEvent::Footstep => 95.0,
        SoundEvent::SwordSwing => 320.0,
        SoundEvent::PortalHum => 110.0,
        SoundEvent::UiClick => 660.0,
        SoundEvent::AmbientChord => 261.63,
    };
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / sample_rate as f32;
        let env = (1.0 - (i as f32 / total as f32)).powf(1.5);
        let sample = (2.0 * std::f32::consts::PI * base_freq * t).sin() * env * 0.35;
        out.push(sample);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attenuation_bounds() {
        assert!((attenuate_3d(Vec3::ZERO, Vec3::ZERO, 16.0) - 1.0).abs() < 1e-6);
        assert!(attenuate_3d(Vec3::ZERO, Vec3::new(32.0, 0.0, 0.0), 16.0).abs() < 1e-6);
    }

    #[test]
    fn synth_and_spatial() {
        let pcm = synthesize_pcm(SoundEvent::UiClick, 44100, 100);
        assert_eq!(pcm.len(), 4410);
        assert!(pcm.iter().any(|&s| s.abs() > 0.01));
    }
}
