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

    #[test]
    fn i18n_en_hi() {
        assert_eq!(tr(Language::English, "title.play"), "Play");
        assert_eq!(tr(Language::Hindi, "title.play"), "खेलें");
    }
}
