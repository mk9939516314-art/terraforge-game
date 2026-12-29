pub mod controls;
pub mod hud_builder;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Hindi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorblindMode {
    None,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenId {
    Title,
    WorldSelect,
    WorldCreate,
    Hud,
    Pause,
    Settings,
    Inventory,
    Workbench,
    Furnace,
    RepairForge,
    RuneTable,
    AlchemyStand,
    SkinCreator,
    Guide,
}

impl ScreenId {
    pub const ALL: [Self; 14] = [
        Self::Title,
        Self::WorldSelect,
        Self::WorldCreate,
        Self::Hud,
        Self::Pause,
        Self::Settings,
        Self::Inventory,
        Self::Workbench,
        Self::Furnace,
        Self::RepairForge,
        Self::RuneTable,
        Self::AlchemyStand,
        Self::SkinCreator,
        Self::Guide,
    ];
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SafeAreaInsets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilitySettings {
    pub language: Language,
    pub ui_scale: f32,
    pub text_scale: f32,
    pub colorblind: ColorblindMode,
    pub subtitles: bool,
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        Self {
            language: Language::English,
            ui_scale: 1.0,
            text_scale: 1.0,
            colorblind: ColorblindMode::None,
            subtitles: true,
        }
    }
}

#[must_use]
pub fn tr(lang: Language, key: &str) -> &'static str {
    match (lang, key) {
        (Language::English, "title.play") => "Play",
        (Language::Hindi, "title.play") => "खेलें",
        (Language::English, "title.settings") => "Settings",
        (Language::Hindi, "title.settings") => "सेटिंग्स",
        (Language::English, "pause.resume") => "Resume",
        (Language::Hindi, "pause.resume") => "जारी रखें",
        (Language::English, "world.create") => "Create World",
        (Language::Hindi, "world.create") => "नई दुनिया बनाएँ",
        _ => "TerraForge",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use controls::{TouchLayout, TouchPointer, evaluate_touch_input};
    use glam::Vec2;

    #[test]
    fn i18n_and_accessibility() {
        assert_eq!(tr(Language::English, "title.play"), "Play");
        assert_eq!(tr(Language::Hindi, "title.play"), "खेलें");
        assert_eq!(tr(Language::Hindi, "world.create"), "नई दुनिया बनाएँ");
        let acc = AccessibilitySettings::default();
        assert!(acc.subtitles);
    }

    #[test]
    fn all_screens_reachable() {
        assert_eq!(ScreenId::ALL.len(), 14);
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
