//! User settings: language, theme and the media folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::themes::ThemeEntry;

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
/// setting, `Dark` and `Light` are built in, and `File` is a custom theme from a
/// `.json` file in the themes folder, named by the file name without `.json`.
#[derive(Clone, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Dark,
    Light,
    File(String),
}

/// How glossy buttons are drawn (see `ui/gloss.rs`). Three completely
/// different looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlossStyle {
    /// A bright, rounded highlight over the upper half and a soft glow at the
    /// bottom, like a drop of water (Mac OS X Aqua).
    Aqua,
    /// The button is split in two at the middle: a lighter top half and a
    /// darker bottom half with a sharp edge between them, like a pane of glass
    /// (Windows Vista and 7).
    Glass,
    /// Slanted bands of light sweeping across the button, like a reflection.
    Streak,
}

impl GlossStyle {
    /// Every style, for tests.
    #[cfg(test)]
    pub fn all() -> [GlossStyle; 3] {
        [GlossStyle::Aqua, GlossStyle::Glass, GlossStyle::Streak]
    }
}

/// The colors of a theme. All colors are sRGB.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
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
    /// Glossy buttons (navigation bar and add button), or `None` for flat ones.
    #[serde(default)]
    pub gloss: Option<GlossStyle>,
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
    /// The built-in dark theme. Its accent is the blue gradient the system theme
    /// shows in dark mode (see `theme::system_accent_matches_dark_and_light`).
    pub fn dark() -> Self {
        Self {
            dark: true,
            panel: [27, 27, 27],
            page: [16, 16, 16],
            text: [210, 210, 210],
            accent: [0, 92, 128],
            accent_end: [40, 72, 188],
            gloss: None,
        }
    }

    /// The built-in light theme, with the system theme's light-mode blue.
    pub fn light() -> Self {
        Self {
            dark: false,
            panel: [248, 248, 248],
            page: [229, 229, 229],
            text: [30, 30, 30],
            accent: [144, 209, 255],
            accent_end: [184, 189, 255],
            gloss: None,
        }
    }
}

/// Everything the user can change on the Settings page. Fields have defaults so
/// settings files from older versions keep loading.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub theme: ThemeChoice,
    /// Folder where the user keeps their media files (videos etc.).
    pub media_dir: Option<String>,

    /// Old settings files stored the theme as a preset name ("Midnight", ...)
    /// plus editable colors. They are only read, to convert them with
    /// [`Settings::migrate_legacy_theme`], and never written back.
    #[serde(rename = "theme_preset", skip_serializing_if = "Option::is_none")]
    pub legacy_theme_preset: Option<String>,
    #[serde(rename = "custom_theme", skip_serializing_if = "Option::is_none")]
    pub legacy_custom_theme: Option<Theme>,
}

impl Settings {
    /// The theme to draw with, or `None` to follow the system theme. `themes`
    /// are the custom themes found in the themes folder; a custom theme whose
    /// file is gone also follows the system theme.
    pub fn active_theme(&self, themes: &[ThemeEntry]) -> Option<Theme> {
        match &self.theme {
            ThemeChoice::System => None,
            ThemeChoice::Dark => Some(Theme::dark()),
            ThemeChoice::Light => Some(Theme::light()),
            ThemeChoice::File(id) => themes.iter().find(|t| &t.id == id).map(|t| t.theme),
        }
    }

    /// Converts the theme of an old settings file to the current form. Returns
    /// the theme file that has to be written for it (`id`, name, colors), if
    /// any: the colors the user had edited become `custom.json`. Does nothing
    /// for settings that are already current.
    pub fn migrate_legacy_theme(&mut self) -> Option<(String, String, Theme)> {
        let preset = self.legacy_theme_preset.take()?;
        let colors = self.legacy_custom_theme.take();
        self.theme = match preset.as_str() {
            "Dark" => ThemeChoice::Dark,
            "Light" => ThemeChoice::Light,
            // These two became theme files.
            "Midnight" => ThemeChoice::File("midnight".into()),
            "Forest" => ThemeChoice::File("forest".into()),
            "Custom" => {
                if let Some(theme) = colors {
                    self.theme = ThemeChoice::File("custom".into());
                    return Some(("custom".into(), "Custom".into(), theme));
                }
                ThemeChoice::System
            }
            _ => ThemeChoice::System,
        };
        None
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

    fn entry(id: &str, accent: [u8; 3]) -> ThemeEntry {
        ThemeEntry {
            id: id.into(),
            name: id.into(),
            theme: Theme {
                accent,
                ..Theme::dark()
            },
            backgrounds: Default::default(),
        }
    }

    #[test]
    fn the_system_theme_has_no_colors_of_its_own() {
        assert!(Settings::default().active_theme(&[]).is_none());
    }

    #[test]
    fn built_in_and_custom_themes_resolve_to_their_colors() {
        let themes = [entry("midnight", [1, 2, 3])];
        let mut settings = Settings::default();

        settings.theme = ThemeChoice::Dark;
        assert_eq!(settings.active_theme(&themes), Some(Theme::dark()));
        settings.theme = ThemeChoice::Light;
        assert_eq!(settings.active_theme(&themes), Some(Theme::light()));

        settings.theme = ThemeChoice::File("midnight".into());
        assert_eq!(settings.active_theme(&themes).unwrap().accent, [1, 2, 3]);

        // The file was deleted: follow the system theme instead of failing.
        settings.theme = ThemeChoice::File("gone".into());
        assert_eq!(settings.active_theme(&themes), None);
    }

    fn old_settings(preset: &str) -> Settings {
        serde_json::from_str(&format!(
            r#"{{"theme_preset": "{preset}", "custom_theme": {{
                "dark": false, "panel": [1,2,3], "page": [4,5,6],
                "text": [7,8,9], "accent": [10,11,12], "accent_end": [13,14,15]
            }}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn old_presets_move_to_the_new_theme_choice() {
        for (old, new) in [
            ("System", ThemeChoice::System),
            ("Dark", ThemeChoice::Dark),
            ("Light", ThemeChoice::Light),
            ("Midnight", ThemeChoice::File("midnight".into())),
            ("Forest", ThemeChoice::File("forest".into())),
        ] {
            let mut settings = old_settings(old);
            assert!(settings.migrate_legacy_theme().is_none(), "{old}");
            assert_eq!(settings.theme, new, "{old}");
            assert!(settings.legacy_theme_preset.is_none());
            assert!(settings.legacy_custom_theme.is_none());
        }
    }

    #[test]
    fn edited_colors_become_a_custom_theme_file() {
        let mut settings = old_settings("Custom");
        let (id, name, theme) = settings.migrate_legacy_theme().unwrap();
        assert_eq!((id.as_str(), name.as_str()), ("custom", "Custom"));
        assert_eq!(theme.accent, [10, 11, 12]);
        assert!(!theme.dark);
        assert_eq!(settings.theme, ThemeChoice::File("custom".into()));
    }

    #[test]
    fn current_settings_are_not_migrated_or_saved_with_old_fields() {
        let mut settings = Settings {
            theme: ThemeChoice::File("forest".into()),
            ..Settings::default()
        };
        assert!(settings.migrate_legacy_theme().is_none());
        assert_eq!(settings.theme, ThemeChoice::File("forest".into()));

        let json = serde_json::to_string(&settings).unwrap();
        assert!(
            !json.contains("theme_preset") && !json.contains("custom_theme"),
            "{json}"
        );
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
        assert_eq!(settings.theme, ThemeChoice::System);
        assert!(settings.media_dir.is_none());
    }
}
