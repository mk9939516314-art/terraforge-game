pub mod controls;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Hindi,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SafeAreaInsets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[must_use]
pub fn tr(lang: Language, key: &str) -> &'static str {
    match (lang, key) {
        (Language::English, "title.play") => "Play",
        (Language::Hindi, "title.play") => "खेलें",
        (Language::English, "title.settings") => "Settings",
        (Language::Hindi, "title.settings") => "सेटिंग्स",
        _ => "TerraForge",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use controls::{TouchLayout, TouchPointer, evaluate_touch_input};
    use glam::Vec2;

    #[test]
    fn i18n_en_hi() {
        assert_eq!(tr(Language::English, "title.play"), "Play");
        assert_eq!(tr(Language::Hindi, "title.play"), "खेलें");
    }

    #[test]
    fn touch_input_mapping() {
        let layout = TouchLayout::default();
        let ptrs = [
            TouchPointer {
                id: 1,
                pos: Vec2::new(layout.joystick.center[0] + 0.06, layout.joystick.center[1]),
                down_secs: 0.1,
            },
            TouchPointer {
                id: 2,
                pos: Vec2::new(layout.jump.center[0], layout.jump.center[1]),
                down_secs: 0.05,
            },
        ];
        let (state, _) = evaluate_touch_input(&layout, &ptrs, None);
        assert!(state.move_axes.x > 0.4);
        assert!(state.jump);
    }
}
