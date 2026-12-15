//! Custom themes: one `.json` file per theme in the themes folder.
//!
//! The folder sits next to the settings file (`<data dir>/media-tracker/themes`).
//! It is created on first start with the shipped themes (Midnight, Forest);
//! after that the files belong to the user, who can edit or delete them and add
//! their own. The file format is documented in `THEMES.md`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::models::Theme;

/// Name of the themes folder, next to the settings file.
pub const FOLDER_NAME: &str = "themes";

/// The themes that are copied into a new themes folder.
const SHIPPED: [(&str, &str); 2] = [
    (
        "midnight.json",
        include_str!("../assets/themes/midnight.json"),
    ),
    ("forest.json", include_str!("../assets/themes/forest.json")),
];

/// The themes folder that belongs to a settings file.
pub fn dir_for(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name(FOLDER_NAME)
}

// ---------------------------------------------------------------------------
// File format
// ---------------------------------------------------------------------------

/// Parses `#RRGGBB`, `RRGGBB` or the short form `#RGB` (case does not matter).
fn parse_hex(text: &str) -> Result<[u8; 3], String> {
    let digits = text.trim().trim_start_matches('#');
    let bad = || format!("\"{text}\" is not a color, use the form #RRGGBB (for example #1E90FF)");
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let full: String = match digits.len() {
        6 => digits.to_string(),
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        _ => return Err(bad()),
    };
    let byte = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).map_err(|_| bad());
    Ok([byte(0)?, byte(2)?, byte(4)?])
}

fn to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// A color in a theme file: a `"#RRGGBB"` string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Hex([u8; 3]);

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        parse_hex(&text).map(Hex).map_err(D::Error::custom)
    }
}

impl Serialize for Hex {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&to_hex(self.0))
    }
}

/// Whether a theme builds on egui's dark or light widget style.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Base {
    #[default]
    Dark,
    Light,
}

/// What a theme `.json` file contains.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    /// Name shown in the theme list. Defaults to the file name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Free text, ignored by the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    /// Free text, ignored by the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default)]
    base: Base,
    panel: Hex,
    page: Hex,
    text: Hex,
    accent: Hex,
    /// End of the accent gradient. Without it the accent is a solid color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accent_end: Option<Hex>,
}

/// A theme loaded from a file in the themes folder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThemeEntry {
    /// The file name without `.json`; this is what the settings remember.
    pub id: String,
    /// The name shown in the theme list.
    pub name: String,
    pub theme: Theme,
}

/// Reads one theme file's text. `id` is the file name without `.json`.
pub fn parse(id: &str, text: &str) -> Result<ThemeEntry, String> {
    let file: ThemeFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let name = file
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(id)
        .to_string();
    Ok(ThemeEntry {
        id: id.to_string(),
        name,
        theme: Theme {
            dark: file.base == Base::Dark,
            panel: file.panel.0,
            page: file.page.0,
            text: file.text.0,
            accent: file.accent.0,
            accent_end: file.accent_end.unwrap_or(file.accent).0,
        },
    })
}

/// The text of a theme file for `theme` (used to convert old settings).
pub fn to_json(name: &str, theme: &Theme) -> String {
    let file = ThemeFile {
        name: Some(name.to_string()),
        author: None,
        description: None,
        base: if theme.dark { Base::Dark } else { Base::Light },
        panel: Hex(theme.panel),
        page: Hex(theme.page),
        text: Hex(theme.text),
        accent: Hex(theme.accent),
        accent_end: Some(Hex(theme.accent_end)),
    };
    serde_json::to_string_pretty(&file).expect("a theme always serializes")
}

// ---------------------------------------------------------------------------
// The folder
// ---------------------------------------------------------------------------

/// Creates the themes folder with the shipped themes if it does not exist yet.
/// An existing folder is left alone, so deleted or edited themes stay that way.
pub fn ensure_defaults(dir: &Path) -> io::Result<()> {
    if dir.exists() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    for (file_name, text) in SHIPPED {
        fs::write(dir.join(file_name), text)?;
    }
    Ok(())
}

/// Writes `theme` as `<id>.json` unless a file of that name already exists.
pub fn write_new(dir: &Path, id: &str, name: &str, theme: &Theme) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{id}.json"));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => io::Write::write_all(&mut file, to_json(name, theme).as_bytes()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

/// The themes found in the folder, and the files that could not be read.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct ThemeLibrary {
    pub dir: PathBuf,
    /// Sorted by name.
    pub themes: Vec<ThemeEntry>,
    /// One message per broken file: the file name and what is wrong with it.
    pub problems: Vec<String>,
}

impl ThemeLibrary {
    /// Reads every `.json` file in `dir`. A missing folder is an empty library.
    pub fn load(dir: &Path) -> Self {
        let mut library = ThemeLibrary {
            dir: dir.to_path_buf(),
            ..Default::default()
        };
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return library,
            Err(e) => {
                library.problems.push(format!("{}: {e}", dir.display()));
                return library;
            }
        };

        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            })
            .collect();
        paths.sort();

        for path in paths {
            let file_name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let id = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let loaded = fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| parse(&id, &text));
            match loaded {
                Ok(entry) => library.themes.push(entry),
                Err(reason) => library.problems.push(format!("{file_name}: {reason}")),
            }
        }
        library
            .themes
            .sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.id.clone()));
        library
    }

    pub fn get(&self, id: &str) -> Option<&ThemeEntry> {
        self.themes.iter().find(|entry| entry.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "media-tracker-themes-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    const MINIMAL: &str = r##"{
        "panel": "#101010", "page": "#000", "text": "ffffff", "accent": "#FF8000"
    }"##;

    #[test]
    fn colors_accept_long_short_and_unprefixed_hex() {
        assert_eq!(parse_hex("#1E90FF"), Ok([0x1E, 0x90, 0xFF]));
        assert_eq!(parse_hex("1e90ff"), Ok([0x1E, 0x90, 0xFF]));
        assert_eq!(parse_hex("#f80"), Ok([0xFF, 0x88, 0x00]));
        assert_eq!(parse_hex(" #000000 "), Ok([0, 0, 0]));
        for bad in ["", "#", "#12", "#1234567", "red", "#GG0000", "#12345é"] {
            assert!(parse_hex(bad).is_err(), "{bad:?} should be rejected");
        }
        assert_eq!(to_hex([0, 15, 255]), "#000FFF");
    }

    #[test]
    fn a_minimal_theme_uses_defaults() {
        let entry = parse("sunset", MINIMAL).unwrap();
        assert_eq!(entry.id, "sunset");
        assert_eq!(entry.name, "sunset", "the file name is the default name");
        assert!(entry.theme.dark, "base defaults to dark");
        assert_eq!(entry.theme.page, [0, 0, 0]);
        assert_eq!(entry.theme.text, [255, 255, 255]);
        assert_eq!(entry.theme.accent, [255, 128, 0]);
        assert_eq!(
            entry.theme.accent_end, entry.theme.accent,
            "without accent_end the accent is a solid color"
        );
    }

    #[test]
    fn all_fields_are_read() {
        let text = r##"{
            "name": " Sunset ", "author": "me", "description": "warm",
            "base": "light",
            "panel": "#111111", "page": "#222222", "text": "#333333",
            "accent": "#444444", "accent_end": "#555555"
        }"##;
        let entry = parse("x", text).unwrap();
        assert_eq!(entry.name, "Sunset");
        assert!(!entry.theme.dark);
        assert_eq!(entry.theme.panel, [0x11; 3]);
        assert_eq!(entry.theme.accent_end, [0x55; 3]);
    }

    #[test]
    fn mistakes_give_helpful_messages() {
        let missing = parse("x", r##"{"panel": "#111"}"##).unwrap_err();
        assert!(missing.contains("missing field"), "{missing}");

        // A typo in an optional field must not be silently ignored.
        let typo = parse(
            "x",
            r##"{"panel":"#111","page":"#111","text":"#111","accent":"#111","acent_end":"#222"}"##,
        )
        .unwrap_err();
        assert!(typo.contains("acent_end"), "{typo}");

        let color = parse(
            "x",
            r##"{"panel":"blue","page":"#111","text":"#111","accent":"#111"}"##,
        )
        .unwrap_err();
        assert!(color.contains("\"blue\" is not a color"), "{color}");

        let base = parse(
            "x",
            r##"{"base":"grey","panel":"#111","page":"#111","text":"#111","accent":"#111"}"##,
        )
        .unwrap_err();
        assert!(base.contains("dark") && base.contains("light"), "{base}");

        assert!(parse("x", "{ nope").is_err());
    }

    #[test]
    fn a_theme_survives_being_written_and_read_back() {
        let theme = Theme {
            dark: false,
            panel: [1, 2, 3],
            page: [4, 5, 6],
            text: [7, 8, 9],
            accent: [10, 11, 12],
            accent_end: [13, 14, 15],
        };
        let entry = parse("round", &to_json("Round trip", &theme)).unwrap();
        assert_eq!(entry.name, "Round trip");
        assert_eq!(entry.theme, theme);
    }

    #[test]
    fn the_shipped_themes_are_valid() {
        for (file_name, text) in SHIPPED {
            let id = file_name.trim_end_matches(".json");
            let entry = parse(id, text).unwrap_or_else(|e| panic!("{file_name}: {e}"));
            assert!(entry.theme.dark);
            assert_ne!(entry.theme.accent, entry.theme.accent_end);
        }
    }

    #[test]
    fn a_new_folder_gets_the_shipped_themes_once() {
        let dir = temp_dir("defaults");
        ensure_defaults(&dir).unwrap();
        let library = ThemeLibrary::load(&dir);
        let names: Vec<&str> = library.themes.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Forest", "Midnight"]);
        assert!(library.problems.is_empty());

        // Deleting a theme sticks: an existing folder is never refilled.
        fs::remove_file(dir.join("forest.json")).unwrap();
        ensure_defaults(&dir).unwrap();
        assert!(!dir.join("forest.json").exists());
        assert_eq!(ThemeLibrary::load(&dir).themes.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_library_lists_valid_themes_and_reports_broken_files() {
        let dir = temp_dir("library");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("zebra.json"), MINIMAL).unwrap();
        fs::write(dir.join("Apple.JSON"), MINIMAL).unwrap();
        fs::write(dir.join("broken.json"), "{ nope").unwrap();
        fs::write(dir.join("notes.txt"), "not a theme").unwrap();
        fs::create_dir_all(dir.join("folder.json")).unwrap();

        let library = ThemeLibrary::load(&dir);
        let ids: Vec<&str> = library.themes.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            ["Apple", "zebra"],
            "sorted by name, any extension case"
        );
        assert_eq!(library.problems.len(), 1);
        assert!(library.problems[0].starts_with("broken.json: "));
        assert!(library.get("zebra").is_some());
        assert!(library.get("missing").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_is_an_empty_library() {
        let library = ThemeLibrary::load(&temp_dir("missing"));
        assert!(library.themes.is_empty() && library.problems.is_empty());
    }

    #[test]
    fn write_new_never_overwrites() {
        let dir = temp_dir("write-new");
        let first = Theme::dark();
        write_new(&dir, "mine", "Mine", &first).unwrap();
        let second = Theme::light();
        write_new(&dir, "mine", "Mine", &second).unwrap();
        let entry = ThemeLibrary::load(&dir).get("mine").cloned().unwrap();
        assert_eq!(entry.theme, first);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_folder_sits_next_to_the_settings_file() {
        assert_eq!(
            dir_for(Path::new("/data/media-tracker/settings.json")),
            PathBuf::from("/data/media-tracker/themes")
        );
    }
}
