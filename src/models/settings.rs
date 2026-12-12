//! User settings: language, theme and the media folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    German,
    Dutch,
}

impl Language {
    pub fn all() -> [Language; 3] {
        [Language::English, Language::German, Language::Dutch]
    }

    /// The language's name in that language, as shown in the language picker.
    pub fn native_name(&self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
            Language::Dutch => "Nederlands",
        }
    }
}

/// Which theme is active. `System` follows the operating system's light/dark
/// setting; every other choice uses the colors of a [`Theme`].
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    System,
    Dark,
    Light,
    Midnight,
    Forest,
    /// The user's own colors (they edited a preset).
    Custom,
}

impl ThemePreset {
    pub fn all() -> [ThemePreset; 6] {
        [
            ThemePreset::System,
            ThemePreset::Dark,
            ThemePreset::Light,
            ThemePreset::Midnight,
            ThemePreset::Forest,
            ThemePreset::Custom,
        ]
    }
}

/// The colors of a theme. All colors are sRGB.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    /// Base style for widgets: dark or light.
    pub dark: bool,
    /// Navigation panel and dialog background.
    pub panel: [u8; 3],
    /// Page background behind the lists.
    pub page: [u8; 3],
    /// Text color.
    pub text: [u8; 3],
    /// Accent gradient start (selection, links).
    pub accent: [u8; 3],
    /// Accent gradient end. Falls back to a shifted `accent` when missing
    /// from older settings files.
    #[serde(default = "default_accent_end")]
    pub accent_end: [u8; 3],
}

fn default_accent_end() -> [u8; 3] {
    [160, 100, 255]
}

impl Default for Theme {
    fn default() -> Self {
        Theme::dark()
    }
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            dark: true,
            panel: [27, 27, 27],
            page: [16, 16, 16],
            text: [210, 210, 210],
            accent: [90, 170, 255],
            accent_end: [180, 100, 255],
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            panel: [248, 248, 248],
            page: [229, 229, 229],
            text: [30, 30, 30],
            accent: [0, 120, 215],
            accent_end: [120, 80, 220],
        }
    }

    pub fn midnight() -> Self {
        Self {
            dark: true,
            panel: [22, 27, 45],
            page: [13, 17, 30],
            text: [205, 214, 244],
            accent: [137, 180, 250],
            accent_end: [200, 140, 255],
        }
    }

    pub fn forest() -> Self {
        Self {
            dark: true,
            panel: [28, 38, 32],
            page: [18, 26, 21],
            text: [208, 224, 210],
            accent: [120, 200, 130],
            accent_end: [80, 180, 200],
        }
    }

    /// The colors of a built-in preset. `None` for `System` (no colors of its
    /// own) and `Custom` (taken from the settings).
    pub fn of_preset(preset: ThemePreset) -> Option<Theme> {
        match preset {
            ThemePreset::Dark => Some(Theme::dark()),
            ThemePreset::Light => Some(Theme::light()),
            ThemePreset::Midnight => Some(Theme::midnight()),
            ThemePreset::Forest => Some(Theme::forest()),
            ThemePreset::System | ThemePreset::Custom => None,
        }
    }
}

/// Everything the user can change on the Settings page. Fields have defaults so
/// settings files from older versions keep loading.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub theme_preset: ThemePreset,
    /// Colors used for `ThemePreset::Custom`; also the starting point when the
    /// user edits a preset.
    pub custom_theme: Theme,
    /// Folder where the user keeps their media files (videos etc.).
    pub media_dir: Option<String>,
}

impl Settings {
    /// The theme to draw with, or `None` to follow the system theme.
    pub fn active_theme(&self) -> Option<Theme> {
        match self.theme_preset {
            ThemePreset::System => None,
            ThemePreset::Custom => Some(self.custom_theme),
            preset => Theme::of_preset(preset),
        }
    }

    /// Picks a preset. Built-in presets also fill the editable custom colors, so
    /// the user can start from them.
    pub fn select_preset(&mut self, preset: ThemePreset) {
        if let Some(theme) = Theme::of_preset(preset) {
            self.custom_theme = theme;
        }
        self.theme_preset = preset;
    }

    /// The media folder, if one is set.
    pub fn media_dir_path(&self) -> Option<PathBuf> {
        self.media_dir
            .as_deref()
            .map(str::trim)
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
    }

    /// The full path of an entry's file: relative paths are looked up in the
    /// media folder.
    pub fn resolve_file(&self, stored: &str) -> PathBuf {
        let path = Path::new(stored);
        match self.media_dir_path() {
            Some(dir) if path.is_relative() => dir.join(path),
            _ => path.to_path_buf(),
        }
    }

    /// How a picked file is stored in an entry: relative to the media folder if
    /// it lies inside it (so the library can be moved), otherwise absolute.
    pub fn stored_file(&self, picked: &Path) -> String {
        let relative = self
            .media_dir_path()
            .and_then(|dir| picked.strip_prefix(dir).ok().map(Path::to_path_buf));
        relative
            .unwrap_or_else(|| picked.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_dir(dir: &str) -> Settings {
        Settings {
            media_dir: Some(dir.to_string()),
            ..Settings::default()
        }
    }

    #[test]
    fn system_preset_has_no_colors_of_its_own() {
        assert!(Settings::default().active_theme().is_none());
    }

    #[test]
    fn selecting_a_preset_fills_the_custom_colors() {
        let mut settings = Settings::default();
        settings.select_preset(ThemePreset::Forest);
        assert!(settings.active_theme() == Some(Theme::forest()));
        assert!(settings.custom_theme == Theme::forest());

        // Editing a color and switching to Custom keeps the edit.
        settings.custom_theme.accent = [1, 2, 3];
        settings.theme_preset = ThemePreset::Custom;
        assert_eq!(settings.active_theme().unwrap().accent, [1, 2, 3]);

        // Choosing "Custom" from the list does not overwrite the edit.
        settings.select_preset(ThemePreset::Custom);
        assert_eq!(settings.custom_theme.accent, [1, 2, 3]);
    }

    #[test]
    fn relative_files_resolve_inside_the_media_folder() {
        let settings = with_dir("/media");
        assert_eq!(
            settings.resolve_file("Anime/ep1.mkv"),
            PathBuf::from("/media/Anime/ep1.mkv")
        );
        // Absolute paths are left alone.
        assert_eq!(
            settings.resolve_file("/elsewhere/film.mp4"),
            PathBuf::from("/elsewhere/film.mp4")
        );
    }

    #[test]
    fn relative_files_stay_relative_without_a_media_folder() {
        let settings = Settings::default();
        assert_eq!(settings.resolve_file("film.mp4"), PathBuf::from("film.mp4"));
        // A blank folder counts as unset.
        assert!(with_dir("  ").media_dir_path().is_none());
    }

    #[test]
    fn picked_files_inside_the_media_folder_are_stored_relative() {
        let settings = with_dir("/media");
        assert_eq!(
            settings.stored_file(Path::new("/media/Movies/akira.mkv")),
            Path::new("Movies").join("akira.mkv").to_string_lossy()
        );
        // Outside the folder (or with no folder) the absolute path is kept.
        assert_eq!(
            settings.stored_file(Path::new("/other/akira.mkv")),
            "/other/akira.mkv"
        );
        assert_eq!(
            Settings::default().stored_file(Path::new("/media/akira.mkv")),
            "/media/akira.mkv"
        );
    }

    #[test]
    fn old_or_partial_settings_files_load_with_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"language": "German"}"#).unwrap();
        assert!(settings.language == Language::German);
        assert!(settings.theme_preset == ThemePreset::System);
        assert!(settings.media_dir.is_none());
    }
}
