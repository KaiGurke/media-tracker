//! Custom themes: one `.json` file per theme in the themes folder.
//!
//! The folder sits next to the settings file (`<data dir>/media-tracker/themes`).
//! It is created on first start with the shipped themes (Midnight, Forest);
//! after that the files belong to the user, who can edit or delete them and add
//! their own. The file format is documented in `THEMES.md`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::models::{CardStyle, GlossStyle, GradientDirection, Theme, View, MAX_BORDER_RADIUS};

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

/// The name of a page in a theme file's `page_backgrounds`.
pub fn page_key(view: View) -> &'static str {
    match view {
        View::Browse => "browse",
        View::Movies => "movies",
        View::Tv => "tv",
        View::Anime => "anime",
        View::Manga => "manga",
        View::VideoGames => "video_games",
        View::Books => "books",
        View::Comics => "comics",
        View::Settings => "settings",
    }
}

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

/// The pages a background image can be set for, as written in a theme file.
pub const PAGE_KEYS: [&str; 9] = [
    "browse",
    "movies",
    "tv",
    "anime",
    "manga",
    "video_games",
    "books",
    "comics",
    "settings",
];

/// The strongest blur a theme can ask for.
pub const MAX_BLUR: f32 = 50.0;

/// A background image as written in a theme file. Every field is optional: a
/// page's entry only changes what it names and keeps the rest of the theme's
/// default background.
#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BackgroundFile {
    /// Image file, relative to the themes folder (or an absolute path). An
    /// empty text means "no image".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<String>,
    /// 0 (sharp) to 50 (very blurry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blur: Option<f32>,
    /// 0 (unchanged) to 1 (black).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dim: Option<f32>,
}

impl BackgroundFile {
    fn check(&self, what: &str) -> Result<(), String> {
        if let Some(blur) = self.blur {
            if !(0.0..=MAX_BLUR).contains(&blur) {
                return Err(format!(
                    "{what}: blur must be a number from 0 to {MAX_BLUR}, not {blur}"
                ));
            }
        }
        if let Some(dim) = self.dim {
            if !(0.0..=1.0).contains(&dim) {
                return Err(format!(
                    "{what}: dim must be a number from 0 to 1, not {dim}"
                ));
            }
        }
        Ok(())
    }

    fn images(&self) -> impl Iterator<Item = &str> {
        self.image
            .as_deref()
            .filter(|image| !image.trim().is_empty())
            .into_iter()
    }
}

/// The cards of the entry lists as written in a theme file. Every field is
/// optional: a missing color is the panel color, a missing `gradient_end` makes
/// the card a solid color, and so on.
#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CardsFile {
    /// Card color, or the start of the gradient.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<Hex>,
    /// End of the gradient. Without it the card is a solid color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gradient_end: Option<Hex>,
    /// `vertical` (default), `horizontal` or `diagonal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gradient_direction: Option<GradientDirection>,
    /// 0 (see-through) to 1 (solid, the default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opacity: Option<f32>,
    /// 0 (default) to 50: blurs the background picture behind the card, on top
    /// of the page's own blur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blur: Option<f32>,
    /// Corner radius of the cards, 0 to 50. Default: the theme's `border_radius`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    border_radius: Option<f32>,
}

impl CardsFile {
    fn check(&self) -> Result<(), String> {
        if let Some(opacity) = self.opacity {
            if !(0.0..=1.0).contains(&opacity) {
                return Err(format!(
                    "cards: opacity must be a number from 0 to 1, not {opacity}"
                ));
            }
        }
        if let Some(blur) = self.blur {
            if !(0.0..=MAX_BLUR).contains(&blur) {
                return Err(format!(
                    "cards: blur must be a number from 0 to {MAX_BLUR}, not {blur}"
                ));
            }
        }
        if let Some(radius) = self.border_radius {
            if !(0.0..=MAX_BORDER_RADIUS as f32).contains(&radius) {
                return Err(format!(
                    "cards: border_radius must be a number from 0 to {MAX_BORDER_RADIUS}, not {radius}"
                ));
            }
        }
        Ok(())
    }

    /// The card style, with the panel color for a missing color.
    fn style(&self, panel: [u8; 3]) -> CardStyle {
        let color = self.color.map_or(panel, |hex| hex.0);
        CardStyle {
            color,
            color_end: self.gradient_end.map_or(color, |hex| hex.0),
            direction: self.gradient_direction.unwrap_or_default(),
            opacity: (self.opacity.unwrap_or(1.0) * 255.0).round() as u8,
            blur: self.blur.unwrap_or(0.0).round() as u8,
            radius: self.border_radius.map(|radius| radius.round() as u8),
        }
    }

    fn from_style(style: &CardStyle) -> Self {
        Self {
            color: Some(Hex(style.color)),
            gradient_end: (style.color_end != style.color).then_some(Hex(style.color_end)),
            gradient_direction: (style.color_end != style.color).then_some(style.direction),
            opacity: Some(style.opacity as f32 / 255.0),
            blur: Some(style.blur as f32),
            border_radius: style.radius.map(f32::from),
        }
    }
}

/// The background image to show behind one page.
#[derive(Clone, PartialEq, Debug)]
pub struct Background {
    /// Full path of the image file.
    pub image: PathBuf,
    /// 0 to [`MAX_BLUR`].
    pub blur: f32,
    /// 0 to 1.
    pub dim: f32,
    /// When the image file was last changed, so an edited image is loaded again.
    pub stamp: Option<SystemTime>,
}

impl Background {
    /// The same picture blurred `extra` more (up to [`MAX_BLUR`]): what shows
    /// through a card that blurs what is behind it.
    pub fn blurred_more(&self, extra: u8) -> Background {
        Background {
            blur: (self.blur + extra as f32).min(MAX_BLUR),
            ..self.clone()
        }
    }
}

/// All background settings of a theme: a default for every page and changes for
/// single pages.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Backgrounds {
    folder: PathBuf,
    base: BackgroundFile,
    pages: BTreeMap<String, BackgroundFile>,
    stamps: BTreeMap<PathBuf, Option<SystemTime>>,
}

fn resolve_image(folder: &Path, image: &str) -> PathBuf {
    let path = Path::new(image.trim());
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        folder.join(path)
    }
}

impl Backgrounds {
    fn new(folder: &Path, base: BackgroundFile, pages: BTreeMap<String, BackgroundFile>) -> Self {
        let stamps = std::iter::once(&base)
            .chain(pages.values())
            .flat_map(BackgroundFile::images)
            .map(|image| resolve_image(folder, image))
            .map(|path| {
                let stamp = fs::metadata(&path).and_then(|m| m.modified()).ok();
                (path, stamp)
            })
            .collect();
        Self {
            folder: folder.to_path_buf(),
            base,
            pages,
            stamps,
        }
    }

    /// The background of the page called `page` (one of [`PAGE_KEYS`]), or
    /// `None` if it has no image.
    pub fn for_page(&self, page: &str) -> Option<Background> {
        let own = self.pages.get(page);
        let image = own
            .and_then(|own| own.image.as_deref())
            .or(self.base.image.as_deref())?;
        if image.trim().is_empty() {
            return None;
        }
        let path = resolve_image(&self.folder, image);
        Some(Background {
            blur: own
                .and_then(|own| own.blur)
                .or(self.base.blur)
                .unwrap_or(0.0),
            dim: own.and_then(|own| own.dim).or(self.base.dim).unwrap_or(0.0),
            stamp: self.stamps.get(&path).copied().flatten(),
            image: path,
        })
    }

    /// Looks at the picture files again (their modification times), after a
    /// theme file was reused without reading it.
    pub fn refresh_stamps(&mut self) {
        for (path, stamp) in &mut self.stamps {
            *stamp = fs::metadata(path).and_then(|m| m.modified()).ok();
        }
    }

    /// Image files the theme refers to that do not exist (or cannot be read).
    pub fn missing_images(&self) -> Vec<&Path> {
        self.stamps
            .iter()
            .filter(|(_, stamp)| stamp.is_none())
            .map(|(path, _)| path.as_path())
            .collect()
    }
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
    /// Whether buttons in the navigation bar and the add button are glossy.
    #[serde(default, skip_serializing_if = "is_false")]
    glossy: bool,
    /// The look of the gloss: `aqua`, `glass` or `streak`. Only used when
    /// `glossy` is on; defaults to `aqua`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gloss_style: Option<GlossStyle>,
    /// Background image for every page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    background: Option<BackgroundFile>,
    /// Changes to the background of single pages, by page name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    page_backgrounds: BTreeMap<String, BackgroundFile>,
    /// How the cards of the entry lists look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cards: Option<CardsFile>,
    /// Corner radius of the navigation buttons, the add button and the cards,
    /// 0 (square) to 50. Default: 8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    border_radius: Option<f32>,
    /// Fill of buttons (Open, Edit, Add, Cancel and so on). Default: the base
    /// style's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    button_color: Option<Hex>,
    /// Fill of dropdowns. Default: the same as the buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dropdown_color: Option<Hex>,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// A theme loaded from a file in the themes folder.
#[derive(Clone, PartialEq, Debug)]
pub struct ThemeEntry {
    /// The file name without `.json`; this is what the settings remember.
    pub id: String,
    /// The name shown in the theme list.
    pub name: String,
    pub theme: Theme,
    /// Background images, if the theme has any.
    pub backgrounds: Backgrounds,
}

/// Reads one theme file's text. `id` is the file name without `.json`; `folder`
/// is where the file is (image names are relative to it).
pub fn parse(id: &str, folder: &Path, text: &str) -> Result<ThemeEntry, String> {
    let file: ThemeFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let base = file.background.unwrap_or_default();
    base.check("background")?;
    for (page, background) in &file.page_backgrounds {
        if !PAGE_KEYS.contains(&page.as_str()) {
            return Err(format!(
                "page_backgrounds: unknown page \"{page}\", expected one of {}",
                PAGE_KEYS.join(", ")
            ));
        }
        background.check(&format!("page_backgrounds.{page}"))?;
    }
    if let Some(cards) = &file.cards {
        cards.check()?;
    }
    if let Some(radius) = file.border_radius {
        if !(0.0..=MAX_BORDER_RADIUS as f32).contains(&radius) {
            return Err(format!(
                "border_radius must be a number from 0 to {MAX_BORDER_RADIUS}, not {radius}"
            ));
        }
    }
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
            gloss: file
                .glossy
                .then_some(file.gloss_style.unwrap_or(GlossStyle::Aqua)),
            card: file.cards.as_ref().map(|cards| cards.style(file.panel.0)),
            radius: file.border_radius.map(|radius| radius.round() as u8),
            button: file.button_color.map(|color| color.0),
            dropdown: file.dropdown_color.map(|color| color.0),
        },
        backgrounds: Backgrounds::new(folder, base, file.page_backgrounds),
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
        glossy: theme.gloss.is_some(),
        gloss_style: theme.gloss,
        background: None,
        page_backgrounds: BTreeMap::new(),
        cards: theme.card.as_ref().map(CardsFile::from_style),
        border_radius: theme.radius.map(f32::from),
        button_color: theme.button.map(Hex),
        dropdown_color: theme.dropdown.map(Hex),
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

/// What identifies the state of a file on disk: when it changed and how big
/// it is. A file with the same stamp is not read again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
}

/// A theme file as it was read last time, with the stamp it had then.
#[derive(Clone, PartialEq, Debug)]
struct CachedFile {
    stamp: FileStamp,
    result: Result<ThemeEntry, String>,
}

/// The themes found in the folder, and the files that could not be read.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct ThemeLibrary {
    pub dir: PathBuf,
    /// Sorted by name.
    pub themes: Vec<ThemeEntry>,
    /// One message per broken file: the file name and what is wrong with it.
    pub problems: Vec<String>,
    /// Background images that themes refer to but that are missing. The themes
    /// themselves work, just without that image.
    pub image_problems: Vec<String>,
    /// Every `.json` file read last time, so [`ThemeLibrary::reload`] only has
    /// to read the ones that changed.
    files: BTreeMap<PathBuf, CachedFile>,
}

impl ThemeLibrary {
    /// Reads every `.json` file in `dir`. A missing folder is an empty library.
    pub fn load(dir: &Path) -> Self {
        Self::scan(dir, &BTreeMap::new())
    }

    /// Looks at the folder again. Files that did not change since the last time
    /// (same size and modification time) are not read or parsed again, so this
    /// is cheap enough to do whenever the window gets the focus. Pictures are
    /// checked every time, since a picture can change without its theme file.
    pub fn reload(&self) -> Self {
        Self::scan(&self.dir, &self.files)
    }

    fn scan(dir: &Path, previous: &BTreeMap<PathBuf, CachedFile>) -> Self {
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

        // One stat per file; it also tells files from folders.
        let mut found: Vec<(PathBuf, FileStamp)> = entries
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            })
            .filter_map(|entry| {
                let meta = entry.metadata().ok().filter(|meta| meta.is_file())?;
                let stamp = FileStamp {
                    modified: meta.modified().ok(),
                    len: meta.len(),
                };
                Some((entry.path(), stamp))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));

        for (path, stamp) in found {
            let cached = match previous.get(&path) {
                Some(old) if old.stamp == stamp => {
                    let mut result = old.result.clone();
                    if let Ok(entry) = &mut result {
                        entry.backgrounds.refresh_stamps();
                    }
                    CachedFile { stamp, result }
                }
                _ => {
                    let id = path
                        .file_stem()
                        .map(|stem| stem.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let result = fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|text| parse(&id, dir, &text));
                    CachedFile { stamp, result }
                }
            };

            let file_name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            match &cached.result {
                Ok(entry) => {
                    for image in entry.backgrounds.missing_images() {
                        library.image_problems.push(format!(
                            "{file_name}: image \"{}\" not found",
                            image.display()
                        ));
                    }
                    library.themes.push(entry.clone());
                }
                Err(reason) => library.problems.push(format!("{file_name}: {reason}")),
            }
            library.files.insert(path, cached);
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
        let entry = parse("sunset", Path::new("."), MINIMAL).unwrap();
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
        let entry = parse("x", Path::new("."), text).unwrap();
        assert_eq!(entry.name, "Sunset");
        assert!(!entry.theme.dark);
        assert_eq!(entry.theme.panel, [0x11; 3]);
        assert_eq!(entry.theme.accent_end, [0x55; 3]);
    }

    #[test]
    fn mistakes_give_helpful_messages() {
        let missing = parse("x", Path::new("."), r##"{"panel": "#111"}"##).unwrap_err();
        assert!(missing.contains("missing field"), "{missing}");

        // A typo in an optional field must not be silently ignored.
        let typo = parse(
            "x",
            Path::new("."),
            r##"{"panel":"#111","page":"#111","text":"#111","accent":"#111","acent_end":"#222"}"##,
        )
        .unwrap_err();
        assert!(typo.contains("acent_end"), "{typo}");

        let color = parse(
            "x",
            Path::new("."),
            r##"{"panel":"blue","page":"#111","text":"#111","accent":"#111"}"##,
        )
        .unwrap_err();
        assert!(color.contains("\"blue\" is not a color"), "{color}");

        let base = parse(
            "x",
            Path::new("."),
            r##"{"base":"grey","panel":"#111","page":"#111","text":"#111","accent":"#111"}"##,
        )
        .unwrap_err();
        assert!(base.contains("dark") && base.contains("light"), "{base}");

        assert!(parse("x", Path::new("."), "{ nope").is_err());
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
            gloss: Some(GlossStyle::Streak),
            card: Some(CardStyle {
                color: [20, 30, 40],
                color_end: [50, 60, 70],
                direction: GradientDirection::Diagonal,
                opacity: 140,
                blur: 12,
                radius: Some(10),
            }),
            radius: Some(14),
            button: Some([90, 80, 70]),
            dropdown: Some([60, 50, 40]),
        };
        let entry = parse("round", Path::new("."), &to_json("Round trip", &theme)).unwrap();
        assert_eq!(entry.name, "Round trip");
        assert_eq!(entry.theme, theme);

        // A theme without cards stays without.
        let plain = Theme {
            card: None,
            radius: None,
            ..theme
        };
        let entry = parse("plain", Path::new("."), &to_json("Plain", &plain)).unwrap();
        assert_eq!(entry.theme.card, None);
        assert_eq!(entry.theme.radius, None);
    }

    fn widgets(extra: &str) -> Result<Theme, String> {
        let text = format!(
            r##"{{ "panel": "#102030", "page": "#000000", "text": "#FFFFFF", "accent": "#336699"{extra} }}"##
        );
        parse("w", Path::new("."), &text).map(|entry| entry.theme)
    }

    #[test]
    fn button_and_dropdown_colors_are_optional_hex_colors() {
        let plain = widgets("").unwrap();
        assert_eq!((plain.button, plain.dropdown), (None, None));
        assert_eq!(plain.dropdown_color(), plain.button_color());

        let both =
            widgets(r##", "button_color": "#336699", "dropdown_color": "#112233""##).unwrap();
        assert_eq!(both.button, Some([0x33, 0x66, 0x99]));
        assert_eq!(both.dropdown, Some([0x11, 0x22, 0x33]));

        // Dropdowns follow the buttons when they have no color of their own.
        let follows = widgets(r##", "button_color": "#336699""##).unwrap();
        assert_eq!(follows.dropdown, None);
        assert_eq!(follows.dropdown_color(), [0x33, 0x66, 0x99]);

        let error = widgets(r##", "button_color": "blue""##).unwrap_err();
        assert!(error.contains("not a color"), "{error}");
        let error = widgets(r##", "dropdown_colour": "#112233""##).unwrap_err();
        assert!(
            error.contains("dropdown_colour"),
            "a misspelling is reported: {error}"
        );
    }

    fn cards(extra: &str) -> Result<Option<CardStyle>, String> {
        let text = format!(
            r##"{{ "panel": "#102030", "page": "#000000", "text": "#FFFFFF", "accent": "#336699"{extra} }}"##
        );
        parse("c", Path::new("."), &text).map(|entry| entry.theme.card)
    }

    #[test]
    fn themes_without_cards_get_a_solid_card_in_the_panel_color() {
        let entry = parse(
            "c",
            Path::new("."),
            r##"{ "panel": "#102030", "page": "#000", "text": "#FFF", "accent": "#369" }"##,
        )
        .unwrap();
        assert_eq!(entry.theme.card, None);
        assert_eq!(
            entry.theme.card_style(),
            CardStyle::solid([0x10, 0x20, 0x30])
        );
        assert!(!entry.theme.card_style().is_see_through());
    }

    #[test]
    fn cards_take_a_color_opacity_blur_and_gradient() {
        // Only what is named changes; the rest is a solid panel-colored card.
        assert_eq!(
            cards(r#", "cards": {}"#),
            Ok(Some(CardStyle::solid([0x10, 0x20, 0x30])))
        );
        assert_eq!(
            cards(r##", "cards": { "color": "#FF0000" }"##),
            Ok(Some(CardStyle::solid([255, 0, 0])))
        );

        let style = cards(
            r##", "cards": { "color": "#112233", "gradient_end": "#445566",
                             "gradient_direction": "horizontal", "opacity": 0.5, "blur": 8 }"##,
        )
        .unwrap()
        .unwrap();
        assert_eq!(style.color, [0x11, 0x22, 0x33]);
        assert_eq!(style.color_end, [0x44, 0x55, 0x66]);
        assert_eq!(style.direction, GradientDirection::Horizontal);
        assert_eq!(style.opacity, 128);
        assert_eq!(style.blur, 8);
        assert!(style.is_see_through());
        assert_eq!(style.radius, None, "the theme's radius unless set here");
        let style = cards(r#", "cards": { "border_radius": 12 }"#)
            .unwrap()
            .unwrap();
        assert_eq!(style.radius, Some(12));

        // A gradient without a direction runs from top to bottom.
        let style = cards(r##", "cards": { "gradient_end": "#FFFFFF" }"##)
            .unwrap()
            .unwrap();
        assert_eq!(style.direction, GradientDirection::Vertical);
        assert_eq!(style.color, [0x10, 0x20, 0x30], "starts at the panel color");
    }

    #[test]
    fn mistakes_in_the_cards_are_explained() {
        let error = cards(r#", "cards": { "opacity": 1.5 }"#).unwrap_err();
        assert!(
            error.contains("cards: opacity") && error.contains("1.5"),
            "{error}"
        );
        let error = cards(r#", "cards": { "opacity": -0.1 }"#).unwrap_err();
        assert!(error.contains("opacity"), "{error}");
        let error = cards(r#", "cards": { "border_radius": 60 }"#).unwrap_err();
        assert!(
            error.contains("cards: border_radius") && error.contains("50"),
            "{error}"
        );
        let error = cards(r#", "cards": { "blur": 51 }"#).unwrap_err();
        assert!(
            error.contains("cards: blur") && error.contains("50"),
            "{error}"
        );
        let error = cards(r#", "cards": { "gradient_direction": "sideways" }"#).unwrap_err();
        assert!(
            error.contains("sideways") && error.contains("vertical"),
            "the valid directions are listed: {error}"
        );
        let error = cards(r##", "cards": { "colour": "#FFFFFF" }"##).unwrap_err();
        assert!(
            error.contains("colour"),
            "a misspelled field is reported: {error}"
        );
        let error = cards(r##", "cards": { "color": "red" }"##).unwrap_err();
        assert!(error.contains("not a color"), "{error}");
    }

    fn radius(extra: &str) -> Result<u8, String> {
        let text = format!(
            r##"{{ "panel": "#102030", "page": "#000000", "text": "#FFFFFF", "accent": "#336699"{extra} }}"##
        );
        parse("r", Path::new("."), &text).map(|entry| entry.theme.border_radius())
    }

    #[test]
    fn the_border_radius_is_optional_and_limited() {
        assert_eq!(radius(""), Ok(crate::models::DEFAULT_BORDER_RADIUS));
        assert_eq!(radius(r#", "border_radius": 0"#), Ok(0));
        assert_eq!(radius(r#", "border_radius": 14"#), Ok(14));
        assert_eq!(radius(r#", "border_radius": 12.6"#), Ok(13));
        assert_eq!(radius(r#", "border_radius": 50"#), Ok(50));

        let error = radius(r#", "border_radius": 51"#).unwrap_err();
        assert!(
            error.contains("border_radius") && error.contains("50"),
            "{error}"
        );
        let error = radius(r#", "border_radius": -1"#).unwrap_err();
        assert!(error.contains("border_radius"), "{error}");
        let error = radius(r#", "border_radius": "round""#).unwrap_err();
        assert!(error.contains("invalid type"), "{error}");
    }

    #[test]
    fn a_background_can_be_blurred_more_for_cards() {
        let background = Background {
            image: PathBuf::from("a.jpg"),
            blur: 3.0,
            dim: 0.5,
            stamp: None,
        };
        let frosted = background.blurred_more(10);
        assert_eq!(frosted.blur, 13.0);
        assert_eq!(frosted.image, background.image);
        assert_eq!(frosted.dim, 0.5, "the dimming stays the same");
        assert_eq!(background.blurred_more(50).blur, MAX_BLUR, "capped");
    }

    #[test]
    fn the_shipped_themes_are_valid() {
        for (file_name, text) in SHIPPED {
            let id = file_name.trim_end_matches(".json");
            let entry =
                parse(id, Path::new("."), text).unwrap_or_else(|e| panic!("{file_name}: {e}"));
            assert!(entry.theme.dark);
            assert_ne!(entry.theme.accent, entry.theme.accent_end);
            // Opaque gradient cards: nothing to blur, so nothing extra to load.
            let card = entry.theme.card.expect("shipped themes style their cards");
            assert_ne!(card.color, card.color_end);
            assert!(!card.is_see_through());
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
    const COLORS: &str = r##""panel":"#111","page":"#111","text":"#111","accent":"#111""##;

    fn with_background(extra: &str) -> Result<ThemeEntry, String> {
        parse(
            "t",
            Path::new("/themes"),
            &format!("{{ {COLORS}, {extra} }}"),
        )
    }

    #[test]
    fn a_theme_without_background_settings_has_no_images() {
        let entry = parse("t", Path::new("/themes"), MINIMAL).unwrap();
        for page in PAGE_KEYS {
            assert!(entry.backgrounds.for_page(page).is_none(), "{page}");
        }
    }

    #[test]
    fn the_default_background_applies_to_every_page() {
        let entry = with_background(r#""background": {"image": "sky.jpg", "blur": 8, "dim": 0.4}"#)
            .unwrap();
        for page in PAGE_KEYS {
            let background = entry.backgrounds.for_page(page).expect(page);
            assert_eq!(background.image, Path::new("/themes").join("sky.jpg"));
            assert_eq!((background.blur, background.dim), (8.0, 0.4));
        }
    }

    #[test]
    fn blur_and_dim_default_to_none_and_images_may_be_absolute() {
        let entry = with_background(r#""background": {"image": "/pics/sky.jpg"}"#).unwrap();
        let background = entry.backgrounds.for_page("browse").unwrap();
        assert_eq!(background.image, PathBuf::from("/pics/sky.jpg"));
        assert_eq!((background.blur, background.dim), (0.0, 0.0));
    }

    #[test]
    fn a_page_changes_only_what_it_names() {
        let entry = with_background(
            r#""background": {"image": "sky.jpg", "blur": 8, "dim": 0.4},
               "page_backgrounds": {
                   "movies": {"blur": 0},
                   "anime": {"image": "anime/hero.png", "dim": 0.1},
                   "settings": {"image": ""}
               }"#,
        )
        .unwrap();
        let get = |page| entry.backgrounds.for_page(page);

        // Only the blur changes: same image and dim.
        let movies = get("movies").unwrap();
        assert_eq!(movies.image, Path::new("/themes").join("sky.jpg"));
        assert_eq!((movies.blur, movies.dim), (0.0, 0.4));
        // Another picture in a subfolder, with its own dim and the default blur.
        let anime = get("anime").unwrap();
        assert_eq!(anime.image, Path::new("/themes").join("anime/hero.png"));
        assert_eq!((anime.blur, anime.dim), (8.0, 0.1));
        // An empty image switches the picture off for that page.
        assert!(get("settings").is_none());
        // Pages that are not mentioned use the default.
        assert_eq!(get("books").unwrap().blur, 8.0);
    }

    #[test]
    fn a_page_can_have_a_picture_when_the_theme_has_no_default() {
        let entry =
            with_background(r#""page_backgrounds": {"comics": {"image": "c.jpg", "dim": 0.3}}"#)
                .unwrap();
        assert!(entry.backgrounds.for_page("comics").is_some());
        assert!(entry.backgrounds.for_page("books").is_none());
        // Without an image of its own, a page setting alone does nothing.
        let only_dim = with_background(r#""page_backgrounds": {"books": {"dim": 0.3}}"#).unwrap();
        assert!(only_dim.backgrounds.for_page("books").is_none());
    }

    #[test]
    fn background_mistakes_give_helpful_messages() {
        let blur = with_background(r#""background": {"image": "a.jpg", "blur": 80}"#).unwrap_err();
        assert!(
            blur.contains("blur must be a number from 0 to 50, not 80"),
            "{blur}"
        );
        let dim = with_background(r#""background": {"dim": 1.5}"#).unwrap_err();
        assert!(dim.contains("dim must be a number from 0 to 1"), "{dim}");
        let negative = with_background(r#""page_backgrounds": {"tv": {"blur": -1}}"#).unwrap_err();
        assert!(negative.contains("page_backgrounds.tv"), "{negative}");

        let page =
            with_background(r#""page_backgrounds": {"homepage": {"dim": 0.1}}"#).unwrap_err();
        assert!(page.contains("unknown page \"homepage\""), "{page}");
        assert!(
            page.contains("video_games"),
            "the valid pages are listed: {page}"
        );

        let typo = with_background(r#""background": {"imge": "a.jpg"}"#).unwrap_err();
        assert!(typo.contains("imge"), "{typo}");
    }

    #[test]
    fn every_view_has_its_own_page_key() {
        use crate::models::View;
        let views = [
            View::Browse,
            View::Movies,
            View::Tv,
            View::Anime,
            View::Manga,
            View::VideoGames,
            View::Books,
            View::Comics,
            View::Settings,
        ];
        let keys: Vec<&str> = views.iter().map(|view| page_key(*view)).collect();
        assert_eq!(keys, PAGE_KEYS);
    }

    #[test]
    fn missing_images_are_reported_but_the_theme_still_loads() {
        let dir = temp_dir("missing-image");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("have.png"), "x").unwrap();
        let theme =
            |image: &str| format!("{{ {COLORS}, \"background\": {{\"image\": \"{image}\"}} }}");
        fs::write(dir.join("ok.json"), theme("have.png")).unwrap();
        fs::write(dir.join("lost.json"), theme("gone.png")).unwrap();

        let library = ThemeLibrary::load(&dir);
        assert_eq!(library.themes.len(), 2, "both themes load");
        assert!(library.problems.is_empty());
        assert_eq!(library.image_problems.len(), 1);
        assert!(
            library.image_problems[0].starts_with("lost.json: image"),
            "{:?}",
            library.image_problems
        );
        assert!(library.image_problems[0].contains("gone.png"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_stamp_changes_when_the_image_file_changes() {
        let dir = temp_dir("stamp");
        fs::create_dir_all(&dir).unwrap();
        let theme = format!("{{ {COLORS}, \"background\": {{\"image\": \"a.png\"}} }}");
        let load = || {
            parse("t", &dir, &theme)
                .unwrap()
                .backgrounds
                .for_page("tv")
                .unwrap()
        };

        assert_eq!(load().stamp, None, "no file, no stamp");
        let file = dir.join("a.png");
        fs::write(&file, "one").unwrap();
        let first = load().stamp;
        assert!(first.is_some());
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(first.unwrap() + std::time::Duration::from_secs(5))
            .unwrap();
        assert_ne!(load().stamp, first);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The example theme in `examples/themes` works as documented.
    #[test]
    fn the_xp_example_is_valid_and_its_picture_exists() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/themes");
        let library = ThemeLibrary::load(&dir);
        assert!(library.problems.is_empty(), "{:?}", library.problems);
        assert!(
            library.image_problems.is_empty(),
            "{:?}",
            library.image_problems
        );

        let xp = library.get("xp").expect("xp.json");
        assert_eq!(xp.name, "XP");
        let normal = xp.backgrounds.for_page("movies").unwrap();
        assert!(normal.image.is_file());
        assert!(normal.blur > 0.0 && normal.dim > 0.0);
        // Settings has its own, stronger blur and dim over the same picture.
        let settings = xp.backgrounds.for_page("settings").unwrap();
        assert_eq!(settings.image, normal.image);
        assert!(settings.blur > normal.blur && settings.dim > normal.dim);
        assert!(xp.theme.dark);
        // Blue glass cards: a gradient you can see through, with a blurred picture.
        let card = xp.theme.card.expect("xp has frosted cards");
        assert!(card.is_see_through() && card.blur > 0);
        assert_ne!(card.color, card.color_end);
    }
    #[test]
    fn glossy_buttons_are_a_toggle_with_three_styles() {
        let gloss = |extra: &str| {
            parse("t", Path::new("."), &format!("{{ {COLORS} {extra} }}"))
                .map(|entry| entry.theme.gloss)
        };
        // Off unless asked for, whatever the style says.
        assert_eq!(gloss(""), Ok(None));
        assert_eq!(gloss(r#", "gloss_style": "glass""#), Ok(None));
        assert_eq!(
            gloss(r#", "glossy": false, "gloss_style": "glass""#),
            Ok(None)
        );
        // On: aqua by default, or the chosen style.
        assert_eq!(gloss(r#", "glossy": true"#), Ok(Some(GlossStyle::Aqua)));
        for (name, style) in [
            ("aqua", GlossStyle::Aqua),
            ("glass", GlossStyle::Glass),
            ("streak", GlossStyle::Streak),
            ("orb", GlossStyle::Orb),
            ("vista", GlossStyle::Vista),
            ("visor", GlossStyle::Visor),
        ] {
            let text = format!(r#", "glossy": true, "gloss_style": "{name}""#);
            assert_eq!(gloss(&text), Ok(Some(style)), "{name}");
        }
        // Mistakes are explained, with the valid styles listed.
        let error = gloss(r#", "glossy": true, "gloss_style": "shiny""#).unwrap_err();
        assert!(
            error.contains("shiny")
                && ["streak", "orb", "vista", "visor"]
                    .iter()
                    .all(|style| error.contains(style)),
            "{error}"
        );
        let error = gloss(r#", "glossy": "yes""#).unwrap_err();
        assert!(error.contains("invalid type"), "{error}");
    }

    #[test]
    fn the_aero_orb_example_uses_the_orb_gloss_and_round_buttons() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/themes");
        let library = ThemeLibrary::load(&dir);
        assert!(library.problems.is_empty(), "{:?}", library.problems);
        let orb = library.get("aero-orb").expect("aero-orb.json");
        assert_eq!(orb.theme.gloss, Some(GlossStyle::Orb));
        assert_eq!(
            orb.theme.border_radius(),
            50,
            "pills and a round add button"
        );
        let card = orb.theme.card.expect("cards");
        assert_eq!(
            card.radius,
            Some(10),
            "the cards keep their own, small radius"
        );
        assert!(orb.theme.dark);
    }

    #[test]
    fn the_frutiger_aero_example_is_glossy_and_valid() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/themes");
        let library = ThemeLibrary::load(&dir);
        assert!(library.problems.is_empty(), "{:?}", library.problems);
        assert!(
            library.image_problems.is_empty(),
            "{:?}",
            library.image_problems
        );
        let theme = library.get("frutiger-aero").expect("frutiger-aero.json");
        assert_eq!(theme.name, "Frutiger Aero");
        assert_eq!(theme.theme.gloss, Some(GlossStyle::Aqua));
        assert!(!theme.theme.dark, "a light theme");
        let card = theme.theme.card.expect("frutiger-aero has frosted cards");
        assert!(card.is_see_through() && card.blur > 0);
        assert!(theme
            .backgrounds
            .for_page("movies")
            .unwrap()
            .image
            .is_file());
        assert!(
            theme.backgrounds.for_page("settings").unwrap().blur
                > theme.backgrounds.for_page("movies").unwrap().blur
        );
    }
    /// Sets the modification time of `path` (so a test can make a changed file
    /// look unchanged, or the other way round).
    fn set_modified(path: &Path, time: SystemTime) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn reloading_only_reads_the_files_that_changed() {
        let dir = temp_dir("reload");
        fs::create_dir_all(&dir).unwrap();
        let theme = |accent: &str| {
            format!(r##"{{"panel":"#111","page":"#111","text":"#111","accent":"{accent}"}}"##)
        };
        let file = dir.join("a.json");
        fs::write(&file, theme("#AAAAAA")).unwrap();
        let stamp = fs::metadata(&file).unwrap().modified().unwrap();
        fs::write(dir.join("b.json"), theme("#BBBBBB")).unwrap();

        let library = ThemeLibrary::load(&dir);
        assert_eq!(library.get("a").unwrap().theme.accent, [0xAA; 3]);

        // Nothing changed: the same result.
        assert_eq!(library.reload(), library);

        // New content with the same size and the same time looks unchanged, so
        // the old version is kept. (That proves the file is not read again.)
        fs::write(&file, theme("#CCCCCC")).unwrap();
        set_modified(&file, stamp);
        let again = library.reload();
        assert_eq!(again.get("a").unwrap().theme.accent, [0xAA; 3]);

        // A new modification time is picked up, and only that file changes.
        set_modified(&file, stamp + std::time::Duration::from_secs(10));
        let changed = again.reload();
        assert_eq!(changed.get("a").unwrap().theme.accent, [0xCC; 3]);
        assert_eq!(changed.get("b"), library.get("b"));

        // Added and removed files are noticed, and a broken file is reported
        // again until it is fixed.
        fs::write(dir.join("c.json"), "{ nope").unwrap();
        fs::remove_file(dir.join("b.json")).unwrap();
        let after = changed.reload();
        assert!(after.get("b").is_none());
        assert_eq!(after.problems.len(), 1);
        assert_eq!(after.reload().problems, after.problems);
        fs::write(dir.join("c.json"), theme("#DDDDDD")).unwrap();
        let fixed = after.reload();
        assert!(fixed.problems.is_empty());
        assert!(fixed.get("c").is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reload_notices_a_changed_picture_even_if_the_theme_file_did_not_change() {
        let dir = temp_dir("reload-picture");
        fs::create_dir_all(&dir).unwrap();
        let theme = r##"{"panel":"#111","page":"#111","text":"#111","accent":"#111",
                         "background":{"image":"p.png"}}"##;
        fs::write(dir.join("t.json"), theme).unwrap();

        // The picture does not exist yet.
        let library = ThemeLibrary::load(&dir);
        assert_eq!(library.image_problems.len(), 1);
        assert_eq!(
            library
                .get("t")
                .unwrap()
                .backgrounds
                .for_page("tv")
                .unwrap()
                .stamp,
            None
        );

        // It appears: the theme file is untouched, but the problem goes away and
        // the theme knows the picture's time.
        fs::write(dir.join("p.png"), "x").unwrap();
        let library = library.reload();
        assert!(library.image_problems.is_empty());
        let first = library
            .get("t")
            .unwrap()
            .backgrounds
            .for_page("tv")
            .unwrap()
            .stamp;
        assert!(first.is_some());

        // The picture is replaced: the stamp changes, so it is loaded again.
        set_modified(
            &dir.join("p.png"),
            first.unwrap() + std::time::Duration::from_secs(30),
        );
        let library = library.reload();
        let second = library
            .get("t")
            .unwrap()
            .backgrounds
            .for_page("tv")
            .unwrap()
            .stamp;
        assert_ne!(first, second);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Prints how long a big theme folder takes. Run with
    /// `cargo test themes_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn themes_timing() {
        let dir = temp_dir("timing");
        fs::create_dir_all(&dir).unwrap();
        for n in 0..300 {
            fs::write(dir.join(format!("theme-{n}.json")), MINIMAL).unwrap();
        }
        let started = std::time::Instant::now();
        let library = ThemeLibrary::load(&dir);
        println!("load 300 themes: {:?}", started.elapsed());
        let started = std::time::Instant::now();
        let library = library.reload();
        println!("reload 300 unchanged themes: {:?}", started.elapsed());
        assert_eq!(library.themes.len(), 300);
        let _ = fs::remove_dir_all(&dir);
    }
}
