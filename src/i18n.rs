//! Translations (English, German, Dutch).
//!
//! Every UI text is a [`Text`] variant with its three translations in one
//! place, so a missing translation is a compile error, not a blank label.
//! Texts with numbers or paths in them are small functions below the table.

use crate::models::{Language, MediaType, Status, View};

/// What kind of progress a list entry has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProgressKind {
    /// Seasons and episodes (TV, Anime).
    Episodes,
    /// Volumes and chapters (Manga, Books, Comics).
    Chapters,
}

macro_rules! texts {
    ($($variant:ident => [$en:expr, $de:expr, $nl:expr]),* $(,)?) => {
        /// A fixed UI text.
        #[derive(Clone, Copy)]
        #[allow(clippy::enum_variant_names)]
        pub enum Text {
            $($variant),*
        }

        impl Text {
            /// Every text, for tests.
            #[cfg(test)]
            pub const ALL: &'static [Text] = &[$(Text::$variant),*];

            /// `[English, German, Dutch]`
            fn translations(self) -> [&'static str; 3] {
                match self {
                    $(Text::$variant => [$en, $de, $nl]),*
                }
            }
        }
    };
}

texts! {
    // Navigation
    Browse => ["Browse", "Durchsuchen", "Bladeren"],
    Categories => ["Categories", "Kategorien", "Categorieën"],
    Preferences => ["Preferences", "Voreinstellungen", "Voorkeuren"],
    Settings => ["Settings", "Einstellungen", "Instellingen"],

    // Main page
    SearchHint => ["Search media...", "Medien durchsuchen...", "Media zoeken..."],
    AddTooltip => ["Add new media", "Neuen Eintrag hinzufügen", "Nieuwe media toevoegen"],
    NoMedia => [
        "No media yet. Click + to add something.",
        "Noch keine Einträge. Klicke auf +, um etwas hinzuzufügen.",
        "Nog geen media. Klik op + om iets toe te voegen."
    ],
    Dismiss => ["Dismiss", "Schließen", "Sluiten"],

    // Add / edit dialog
    AddMedia => ["Add new media", "Neuer Eintrag", "Nieuwe media"],
    EditMedia => ["Edit media", "Eintrag bearbeiten", "Media bewerken"],
    Title => ["Title", "Titel", "Titel"],
    TitleHint => ["Enter title...", "Titel eingeben...", "Voer titel in..."],
    Status => ["Status", "Status", "Status"],
    Category => ["Category", "Kategorie", "Categorie"],
    Seasons => ["Seasons", "Staffeln", "Seizoenen"],
    EpisodesPerSeason => ["Episodes per season", "Folgen pro Staffel", "Afleveringen per seizoen"],
    Volumes => ["Volumes", "Bände", "Delen"],
    ChaptersPerVolume => ["Chapters per volume", "Kapitel pro Band", "Hoofdstukken per deel"],
    Rating => ["Rating (0–10)", "Bewertung (0–10)", "Beoordeling (0–10)"],
    Tags => ["Tags", "Tags", "Tags"],
    TagHint => [
        "Type a tag and press Enter...",
        "Tag eingeben und Enter drücken...",
        "Typ een tag en druk op Enter..."
    ],
    RemoveTag => ["Remove tag", "Tag entfernen", "Tag verwijderen"],
    Nsfw => ["NSFW", "NSFW", "NSFW"],
    NsfwTooltip => [
        "Mark this entry as NSFW",
        "Diesen Eintrag als NSFW markieren",
        "Markeer deze media als NSFW"
    ],
    Notes => ["Notes", "Notizen", "Notities"],
    NotesHint => ["Optional notes...", "Optionale Notizen...", "Optionele notities..."],
    File => ["File", "Datei", "Bestand"],
    FileHint => ["No file linked", "Keine Datei verknüpft", "Geen bestand gekoppeld"],
    ChooseFile => ["Choose file...", "Datei wählen...", "Bestand kiezen..."],
    ClearFile => ["Remove", "Entfernen", "Verwijderen"],
    Save => ["Save", "Speichern", "Opslaan"],
    Add => ["Add", "Hinzufügen", "Toevoegen"],
    Cancel => ["Cancel", "Abbrechen", "Annuleren"],

    // Entry list
    Edit => ["Edit", "Bearbeiten", "Bewerken"],
    Delete => ["Delete", "Löschen", "Verwijderen"],
    Open => ["Open", "Öffnen", "Openen"],
    GamePage => ["Game page", "Spielseite", "Gamepagina"],
    GamePageTooltip => [
        "Open the game's page in your browser",
        "Die Seite des Spiels im Browser öffnen",
        "Open de pagina van de game in je browser"
    ],
    OpenTooltip => [
        "Open the linked file with your default app",
        "Verknüpfte Datei mit der Standard-App öffnen",
        "Open het gekoppelde bestand met je standaardapp"
    ],
    WatchedUpTo => ["Watched up to:", "Gesehen bis:", "Gekeken tot:"],
    ReadUpTo => ["Read up to:", "Gelesen bis:", "Gelezen tot:"],
    Season => ["Season", "Staffel", "Seizoen"],
    Episode => ["Episode", "Folge", "Aflevering"],
    Volume => ["Volume", "Band", "Deel"],
    Chapter => ["Chapter", "Kapitel", "Hoofdstuk"],
    EpisodesNoun => ["episodes", "Folgen", "afleveringen"],
    ChaptersNoun => ["chapters", "Kapitel", "hoofdstukken"],

    // Settings page
    SettingsSavedTo => [
        "Your entries are saved automatically to:",
        "Deine Einträge werden automatisch gespeichert unter:",
        "Je media wordt automatisch opgeslagen in:"
    ],
    SettingsFileLocation => [
        "Your settings are saved to:",
        "Deine Einstellungen werden gespeichert unter:",
        "Je instellingen worden opgeslagen in:"
    ],
    Data => ["Data", "Daten", "Gegevens"],
    Language => ["Language", "Sprache", "Taal"],
    Theme => ["Theme", "Design", "Thema"],
    ThemeSystem => ["System", "System", "Systeem"],
    ThemeDark => ["Dark", "Dunkel", "Donker"],
    ThemeLight => ["Light", "Hell", "Licht"],
    OpenThemesFolder => ["Open themes folder", "Designordner öffnen", "Themamap openen"],
    OpenThemesFolderTooltip => [
        "Open the folder where custom themes (.json files) are kept",
        "Den Ordner mit eigenen Designs (.json-Dateien) öffnen",
        "De map met aangepaste thema's (.json-bestanden) openen"
    ],
    ReloadThemes => ["Reload", "Neu laden", "Herladen"],
    ReloadThemesTooltip => [
        "Look for new or changed theme files",
        "Nach neuen oder geänderten Designdateien suchen",
        "Zoek naar nieuwe of gewijzigde themabestanden"
    ],
    ThemesHelp => [
        "Custom themes are .json files in the themes folder. Add a file and it shows up in this list. See THEMES.md for the format.",
        "Eigene Designs sind .json-Dateien im Designordner. Füge eine Datei hinzu, und sie erscheint in dieser Liste. Das Format steht in THEMES.md.",
        "Aangepaste thema's zijn .json-bestanden in de themamap. Voeg een bestand toe en het verschijnt in deze lijst. Zie THEMES.md voor het formaat."
    ],
    ThemeFileMissing => ["file not found", "Datei nicht gefunden", "bestand niet gevonden"],
    ThemeProblems => [
        "These theme files could not be loaded:",
        "Diese Designdateien konnten nicht geladen werden:",
        "Deze themabestanden konden niet worden geladen:"
    ],
    ThemeImageProblems => [
        "These background images could not be used:",
        "Diese Hintergrundbilder konnten nicht verwendet werden:",
        "Deze achtergrondafbeeldingen konden niet worden gebruikt:"
    ],
    ThemesLoadedFrom => [
        "Your custom themes are loaded from:",
        "Deine eigenen Designs werden geladen aus:",
        "Je aangepaste thema's worden geladen uit:"
    ],
    GameUrl => ["Game URL", "Spiel-URL", "Game-URL"],
    GameUrlHint => [
        "Steam, itch.io, Game Jolt, Epic, EA…",
        "Steam, itch.io, Game Jolt, Epic, EA…",
        "Steam, itch.io, Game Jolt, Epic, EA…"
    ],
    FetchData => ["Fetch data", "Daten holen", "Gegevens ophalen"],
    FetchDataFailed => [
        "Could not fetch the title and genres from that URL.",
        "Titel und Genres konnten von dieser URL nicht geladen werden.",
        "Kon de titel en genres niet ophalen van die URL."
    ],
    MediaFolder => ["Media folder", "Medienordner", "Mediamap"],
    MediaFolderHelp => [
        "Where your local media files (e.g. videos) are stored. The file picker for entries starts here.",
        "Hier liegen deine lokalen Mediendateien (z. B. Videos). Die Dateiauswahl für Einträge startet hier.",
        "Waar je lokale mediabestanden (bijv. video's) staan. De bestandskiezer voor media begint hier."
    ],
    ChooseFolder => ["Choose folder...", "Ordner wählen...", "Map kiezen..."],
    NoFolder => ["No folder set", "Kein Ordner festgelegt", "Geen map ingesteld"],
}

fn index(lang: Language) -> usize {
    match lang {
        Language::English => 0,
        Language::German => 1,
        Language::Dutch => 2,
    }
}

/// The text in the given language.
pub fn t(lang: Language, text: Text) -> &'static str {
    text.translations()[index(lang)]
}

/// Pick one of three literals by language, for the small tables below.
fn pick(lang: Language, en: &'static str, de: &'static str, nl: &'static str) -> &'static str {
    [en, de, nl][index(lang)]
}

/// Translated name of a category, singular ("Movie").
pub fn media_type_name(lang: Language, media_type: MediaType) -> &'static str {
    match media_type {
        MediaType::Movie => pick(lang, "Movie", "Film", "Film"),
        MediaType::Tv => pick(lang, "TV", "Serie", "Serie"),
        MediaType::Anime => "Anime",
        MediaType::Manga => "Manga",
        MediaType::VideoGame => pick(lang, "Video Game", "Videospiel", "Videogame"),
        MediaType::Book => pick(lang, "Book", "Buch", "Boek"),
        MediaType::Comic => pick(lang, "Comic", "Comic", "Strip"),
    }
}

/// Translated name of a status, adjusted for the media type
/// (e.g. "Playing" for games, "Reading" for books/manga/comics).
pub fn status_name(lang: Language, status: Status, media_type: MediaType) -> &'static str {
    match status {
        Status::Watching => match media_type {
            MediaType::VideoGame => pick(lang, "Playing", "Spielt", "Speelt"),
            MediaType::Manga | MediaType::Book | MediaType::Comic => {
                pick(lang, "Reading", "Liest", "Leest")
            }
            _ => pick(lang, "Watching", "Laufend", "Bezig"),
        },
        Status::Completed => pick(lang, "Completed", "Abgeschlossen", "Voltooid"),
        Status::Planned => pick(lang, "Planned", "Geplant", "Gepland"),
        Status::OnHold => pick(lang, "On Hold", "Pausiert", "Gepauzeerd"),
        Status::Dropped => pick(lang, "Dropped", "Abgebrochen", "Afgebroken"),
    }
}

/// Translated page title for a view (plural for categories: "Movies").
pub fn view_label(lang: Language, view: View) -> &'static str {
    match view {
        View::Browse => t(lang, Text::Browse),
        View::Movies => pick(lang, "Movies", "Filme", "Films"),
        View::Tv => pick(lang, "TV", "Serien", "Series"),
        View::Anime => "Anime",
        View::Manga => "Manga",
        View::VideoGames => pick(lang, "Video Games", "Videospiele", "Videogames"),
        View::Books => pick(lang, "Books", "Bücher", "Boeken"),
        View::Comics => pick(lang, "Comics", "Comics", "Strips"),
        View::Settings => t(lang, Text::Settings),
    }
}

/// "3 item(s)"
pub fn item_count(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("{count} item(s)"),
        Language::German if count == 1 => "1 Eintrag".to_string(),
        Language::German => format!("{count} Einträge"),
        Language::Dutch if count == 1 => "1 item".to_string(),
        Language::Dutch => format!("{count} items"),
    }
}

/// The unit of a progress kind: "Season" or "Volume".
pub fn unit_name(lang: Language, kind: ProgressKind) -> &'static str {
    match kind {
        ProgressKind::Episodes => t(lang, Text::Season),
        ProgressKind::Chapters => t(lang, Text::Volume),
    }
}

/// The item of a progress kind: "Episode" or "Chapter".
pub fn item_name(lang: Language, kind: ProgressKind) -> &'static str {
    match kind {
        ProgressKind::Episodes => t(lang, Text::Episode),
        ProgressKind::Chapters => t(lang, Text::Chapter),
    }
}

/// "Watched up to:" or "Read up to:"
pub fn progress_heading(lang: Language, kind: ProgressKind) -> &'static str {
    match kind {
        ProgressKind::Episodes => t(lang, Text::WatchedUpTo),
        ProgressKind::Chapters => t(lang, Text::ReadUpTo),
    }
}

/// "12 / 30 episodes"
pub fn progress_total(lang: Language, kind: ProgressKind, done: u32, total: u32) -> String {
    let noun = match kind {
        ProgressKind::Episodes => t(lang, Text::EpisodesNoun),
        ProgressKind::Chapters => t(lang, Text::ChaptersNoun),
    };
    format!("{done} / {total} {noun}")
}

/// Heading of the dialog field that sets the number of seasons / volumes.
pub fn layout_heading(lang: Language, kind: ProgressKind) -> &'static str {
    match kind {
        ProgressKind::Episodes => t(lang, Text::Seasons),
        ProgressKind::Chapters => t(lang, Text::Volumes),
    }
}

/// Heading above the per-season / per-volume counts.
pub fn layout_items_heading(lang: Language, kind: ProgressKind) -> &'static str {
    match kind {
        ProgressKind::Episodes => t(lang, Text::EpisodesPerSeason),
        ProgressKind::Chapters => t(lang, Text::ChaptersPerVolume),
    }
}

/// Short label of one season / volume in the dialog: "S2" or "V2".
pub fn unit_short(lang: Language, kind: ProgressKind, number: usize) -> String {
    let letter = unit_name(lang, kind).chars().next().unwrap_or('?');
    format!("{}{number}", letter.to_uppercase())
}

/// "File not found: <path>"
pub fn file_not_found(lang: Language, path: &str) -> String {
    match lang {
        Language::English => format!("File not found: {path}"),
        Language::German => format!("Datei nicht gefunden: {path}"),
        Language::Dutch => format!("Bestand niet gevonden: {path}"),
    }
}

/// "Could not open <path>: <reason>"
pub fn could_not_open(lang: Language, path: &str, reason: &str) -> String {
    match lang {
        Language::English => format!("Could not open {path}: {reason}"),
        Language::German => format!("{path} konnte nicht geöffnet werden: {reason}"),
        Language::Dutch => format!("Kon {path} niet openen: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_translated_into_every_language() {
        for &text in Text::ALL {
            for lang in Language::all() {
                assert!(!t(lang, text).trim().is_empty());
            }
        }
    }

    #[test]
    fn names_differ_per_language_where_expected() {
        assert_eq!(media_type_name(Language::English, MediaType::Book), "Book");
        assert_eq!(media_type_name(Language::German, MediaType::Book), "Buch");
        assert_eq!(media_type_name(Language::Dutch, MediaType::Book), "Boek");
        assert_eq!(
            status_name(Language::German, Status::Completed, MediaType::Movie),
            "Abgeschlossen"
        );
        assert_eq!(
            status_name(Language::English, Status::Watching, MediaType::VideoGame),
            "Playing"
        );
        assert_eq!(
            status_name(Language::English, Status::Watching, MediaType::Manga),
            "Reading"
        );
        assert_eq!(
            status_name(Language::English, Status::Watching, MediaType::Book),
            "Reading"
        );
        assert_eq!(
            status_name(Language::English, Status::Watching, MediaType::Comic),
            "Reading"
        );
        assert_eq!(
            status_name(Language::English, Status::Watching, MediaType::Anime),
            "Watching"
        );
        assert_eq!(view_label(Language::Dutch, View::Settings), "Instellingen");
        assert_eq!(view_label(Language::German, View::Browse), "Durchsuchen");
    }

    #[test]
    fn every_category_and_status_has_a_name() {
        for lang in Language::all() {
            for media_type in MediaType::all() {
                assert!(!media_type_name(lang, media_type).is_empty());
                for status in Status::all() {
                    assert!(!status_name(lang, status, media_type).is_empty());
                }
            }
        }
    }

    #[test]
    fn progress_wording_depends_on_the_kind() {
        let en = Language::English;
        assert_eq!(unit_name(en, ProgressKind::Episodes), "Season");
        assert_eq!(unit_name(en, ProgressKind::Chapters), "Volume");
        assert_eq!(item_name(en, ProgressKind::Chapters), "Chapter");
        assert_eq!(
            progress_total(en, ProgressKind::Chapters, 3, 20),
            "3 / 20 chapters"
        );
        assert_eq!(unit_short(en, ProgressKind::Episodes, 2), "S2");
        assert_eq!(unit_short(en, ProgressKind::Chapters, 2), "V2");
        assert_eq!(
            unit_short(Language::German, ProgressKind::Chapters, 4),
            "B4"
        );
    }

    #[test]
    fn item_count_pluralizes() {
        assert_eq!(item_count(Language::English, 2), "2 item(s)");
        assert_eq!(item_count(Language::German, 1), "1 Eintrag");
        assert_eq!(item_count(Language::German, 3), "3 Einträge");
        assert_eq!(item_count(Language::Dutch, 1), "1 item");
        assert_eq!(item_count(Language::Dutch, 3), "3 items");
    }
}
