//! Persistence: saving and loading entries as JSON on disk.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::models::MediaEntry;

/// Bump when the on-disk layout changes in a way older builds can't read.
const FORMAT_VERSION: u32 = 1;
const APP_DIR: &str = "media-tracker";
const FILE_NAME: &str = "entries.json";

#[derive(Serialize)]
struct FileOut<'a> {
    version: u32,
    entries: &'a [MediaEntry],
}

#[derive(Deserialize)]
struct FileIn {
    version: u32,
    entries: Vec<MediaEntry>,
}

/// Result of loading the saved entries at startup.
pub struct LoadResult {
    pub entries: Vec<MediaEntry>,
    /// Something the user should know about (unreadable file, etc.).
    pub warning: Option<String>,
    /// `false` when the existing file could not be read or set aside; saving is
    /// then disabled so we never overwrite data we failed to load.
    pub saving_enabled: bool,
}

impl LoadResult {
    fn ok(entries: Vec<MediaEntry>) -> Self {
        Self {
            entries,
            warning: None,
            saving_enabled: true,
        }
    }

    fn blocked(warning: String) -> Self {
        Self {
            entries: Vec::new(),
            warning: Some(warning),
            saving_enabled: false,
        }
    }
}

/// `<platform data dir>/media-tracker/entries.json`
/// (falls back to the current directory if there is no data dir).
pub fn default_path() -> PathBuf {
    dirs::data_dir()
        .map(|dir| dir.join(APP_DIR))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(FILE_NAME)
}

/// Load entries from `path`. A missing file is normal (first run).
pub fn load(path: &Path) -> LoadResult {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return LoadResult::ok(Vec::new()),
        Err(e) => {
            return LoadResult::blocked(format!(
                "Could not read {}: {e}. Changes will not be saved.",
                path.display()
            ));
        }
    };

    match parse(&text) {
        Ok(entries) => LoadResult::ok(entries),
        Err(reason) => {
            // Move the bad file aside rather than overwrite it on the next save.
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup = path.with_file_name(format!("entries.corrupt-{stamp}.json"));
            match fs::rename(path, &backup) {
                Ok(()) => LoadResult {
                    entries: Vec::new(),
                    warning: Some(format!(
                        "Saved data could not be read ({reason}). \
                         The old file was kept as {}.",
                        backup.display()
                    )),
                    saving_enabled: true,
                },
                Err(e) => LoadResult::blocked(format!(
                    "Saved data could not be read ({reason}) and could not be set aside ({e}). \
                     Changes will not be saved."
                )),
            }
        }
    }
}

fn parse(text: &str) -> Result<Vec<MediaEntry>, String> {
    let file: FileIn = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.version > FORMAT_VERSION {
        return Err(format!(
            "file format v{} is newer than this app supports (v{FORMAT_VERSION})",
            file.version
        ));
    }
    Ok(file.entries)
}

/// Write all entries to `path`. Writes to a temp file first and renames it into
/// place, so a crash mid-write can't leave a half-written save file.
pub fn save(path: &Path, entries: &[MediaEntry]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let json = serde_json::to_string_pretty(&FileOut {
        version: FORMAT_VERSION,
        entries,
    })
    .map_err(io::Error::other)?;

    let tmp = path.with_extension("json.tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EpisodeProgress, MediaType, Status};

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "media-tracker-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir.join(FILE_NAME)
    }

    fn sample() -> Vec<MediaEntry> {
        vec![
            MediaEntry {
                title: "Cowboy Bebop".into(),
                media_type: MediaType::Anime,
                status: Status::Completed,
                rating: 10,
                notes: "See you, space cowboy".into(),
                tags: vec!["space".into(), "jazz".into()],
                nsfw: false,
                season_episodes: vec![12, 13],
                progress: EpisodeProgress {
                    season: 2,
                    episode: 5,
                },
            },
            MediaEntry {
                title: "Hollow Knight".into(),
                media_type: MediaType::VideoGame,
                status: Status::Watching,
                rating: 0,
                notes: String::new(),
                tags: Vec::new(),
                nsfw: true,
                season_episodes: Vec::new(),
                progress: EpisodeProgress::default(),
            },
        ]
    }

    #[test]
    fn missing_file_loads_empty() {
        let path = temp_path("missing");
        let result = load(&path);
        assert!(result.entries.is_empty());
        assert!(result.warning.is_none());
        assert!(result.saving_enabled);
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("roundtrip");
        save(&path, &sample()).unwrap();

        let result = load(&path);
        assert!(result.warning.is_none());
        assert_eq!(result.entries.len(), 2);
        assert_eq!(result.entries[0].title, "Cowboy Bebop");
        assert!(result.entries[0].media_type == MediaType::Anime);
        assert!(result.entries[0].status == Status::Completed);
        assert_eq!(result.entries[0].rating, 10);
        assert_eq!(result.entries[0].tags, vec!["space", "jazz"]);
        assert!(!result.entries[0].nsfw);
        assert_eq!(result.entries[0].season_episodes, vec![12, 13]);
        assert!(
            result.entries[0].progress
                == EpisodeProgress {
                    season: 2,
                    episode: 5
                }
        );
        assert_eq!(result.entries[1].title, "Hollow Knight");
        assert!(result.entries[1].nsfw);
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn save_file_from_before_tags_and_nsfw_still_loads() {
        let path = temp_path("legacy");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            r#"{"version": 1, "entries": [
                {"title": "Akira", "media_type": "Movie", "status": "Completed",
                 "rating": 9, "notes": ""}
            ]}"#,
        )
        .unwrap();

        let result = load(&path);
        assert!(result.warning.is_none());
        assert_eq!(result.entries.len(), 1);
        assert!(result.entries[0].tags.is_empty());
        assert!(!result.entries[0].nsfw);
        assert!(result.entries[0].season_episodes.is_empty());
        assert!(result.entries[0].progress == EpisodeProgress::default());
    }

    #[test]
    fn book_and_comic_categories_round_trip() {
        let path = temp_path("new-categories");
        let mut entries = sample();
        entries[0].media_type = MediaType::Book;
        entries[1].media_type = MediaType::Comic;
        save(&path, &entries).unwrap();

        let result = load(&path);
        assert!(result.warning.is_none());
        assert!(result.entries[0].media_type == MediaType::Book);
        assert!(result.entries[1].media_type == MediaType::Comic);
    }

    #[test]
    fn corrupt_file_is_set_aside_not_overwritten() {
        let path = temp_path("corrupt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ not json").unwrap();

        let result = load(&path);
        assert!(result.entries.is_empty());
        assert!(result.warning.is_some());
        assert!(result.saving_enabled);
        assert!(!path.exists(), "corrupt file should have been moved aside");

        let backups = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with("entries.corrupt-"))
            .count();
        assert_eq!(backups, 1);
    }

    #[test]
    fn newer_format_version_is_rejected() {
        let path = temp_path("newer");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"version": 999, "entries": []}"#).unwrap();

        let result = load(&path);
        assert!(result.warning.is_some());
    }
}
