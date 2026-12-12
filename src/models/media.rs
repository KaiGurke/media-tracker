//! Media data types.

use serde::{Deserialize, Serialize};

use super::view::View;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    Movie,
    Tv,
    Anime,
    Manga,
    VideoGame,
    Book,
    Comic,
}

impl MediaType {
    pub fn all() -> [MediaType; 7] {
        [
            MediaType::Movie,
            MediaType::Tv,
            MediaType::Anime,
            MediaType::Manga,
            MediaType::VideoGame,
            MediaType::Book,
            MediaType::Comic,
        ]
    }

    /// Whether entries of this type have seasons and episodes to track.
    pub fn has_episodes(&self) -> bool {
        matches!(self, MediaType::Tv | MediaType::Anime)
    }

    /// Whether entries of this type have volumes and chapters to track.
    pub fn has_chapters(&self) -> bool {
        matches!(self, MediaType::Manga | MediaType::Book | MediaType::Comic)
    }

    pub fn from_view(view: View) -> Option<Self> {
        match view {
            View::Movies => Some(MediaType::Movie),
            View::Tv => Some(MediaType::Tv),
            View::Anime => Some(MediaType::Anime),
            View::Manga => Some(MediaType::Manga),
            View::VideoGames => Some(MediaType::VideoGame),
            View::Books => Some(MediaType::Book),
            View::Comics => Some(MediaType::Comic),
            View::Browse | View::Settings => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Watching,
    Completed,
    Planned,
    OnHold,
    Dropped,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Watching => "Watching",
            Status::Completed => "Completed",
            Status::Planned => "Planned",
            Status::OnHold => "On Hold",
            Status::Dropped => "Dropped",
        }
    }

    pub fn all() -> [Status; 5] {
        [
            Status::Watching,
            Status::Completed,
            Status::Planned,
            Status::OnHold,
            Status::Dropped,
        ]
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MediaEntry {
    pub title: String,
    pub media_type: MediaType,
    pub status: Status,
    pub rating: u8,
    pub notes: String,
    /// Free-form tags typed in by the user. `default` keeps save files from
    /// before tags existed loadable.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Marked as NSFW by the user. `default` keeps older save files loadable.
    #[serde(default)]
    pub nsfw: bool,
    /// Number of episodes in each season (one item per season). Only used for
    /// types with episodes (TV, Anime); empty means "not set".
    #[serde(default)]
    pub season_episodes: Vec<u32>,
    /// The last episode the user has watched.
    #[serde(default)]
    pub progress: EpisodeProgress,
    /// Number of chapters in each volume (one item per volume). Only used for
    /// types with chapters (Manga, Book, Comic); empty means "not set".
    #[serde(default)]
    pub volume_chapters: Vec<u32>,
    /// The last chapter the user has read.
    #[serde(default)]
    pub chapter_progress: ChapterProgress,
    /// A file belonging to this entry (e.g. a video file) that can be opened
    /// from the list. Relative paths are resolved against the media folder from
    /// the settings; absolute paths are used as they are.
    #[serde(default)]
    pub file: Option<String>,
    /// Store / listing URL for a video game (Steam, itch.io, Game Jolt, Epic,
    /// EA, …). Used to fetch the game title. `default` keeps older saves loadable.
    #[serde(default)]
    pub game_url: Option<String>,
}

/// The last episode watched: a (1-based) season and an episode within it.
/// `episode == 0` means nothing watched yet in that season, and the default
/// (season 0, episode 0) means the show hasn't been started.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EpisodeProgress {
    pub season: u32,
    pub episode: u32,
}

/// The last chapter read: a (1-based) volume and a chapter within it.
/// `chapter == 0` means nothing read yet in that volume, and the default
/// (volume 0, chapter 0) means the title hasn't been started.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ChapterProgress {
    pub volume: u32,
    pub chapter: u32,
}

/// How many items (episodes / chapters) are done at position (`unit`, `item`),
/// counting every earlier unit (season / volume) in full. `unit` is 1-based and
/// 0 means "not started". `layout` holds the number of items in each unit.
fn items_done(layout: &[u32], unit: u32, item: u32) -> u32 {
    let unit = unit as usize;
    if unit == 0 {
        return 0;
    }
    let earlier: u32 = layout.iter().take(unit - 1).sum();
    let in_unit = layout.get(unit - 1).copied().unwrap_or(0);
    earlier + item.min(in_unit)
}

/// Keeps a (`unit`, `item`) position inside `layout`.
fn clamp_position(layout: &[u32], unit: &mut u32, item: &mut u32) {
    let units = layout.len() as u32;
    if units == 0 {
        *unit = 0;
        *item = 0;
        return;
    }
    if *unit == 0 && *item > 0 {
        *unit = 1;
    }
    *unit = (*unit).min(units);
    if *unit == 0 {
        *item = 0;
    } else {
        *item = (*item).min(layout[*unit as usize - 1]);
    }
}

impl MediaEntry {
    /// A new entry with only the basics filled in (a test helper; the app
    /// builds entries from the dialog form).
    #[cfg(test)]
    pub fn new(title: impl Into<String>, media_type: MediaType, status: Status) -> Self {
        Self {
            title: title.into(),
            media_type,
            status,
            rating: 0,
            notes: String::new(),
            tags: Vec::new(),
            nsfw: false,
            season_episodes: Vec::new(),
            progress: EpisodeProgress::default(),
            volume_chapters: Vec::new(),
            chapter_progress: ChapterProgress::default(),
            file: None,
            game_url: None,
        }
    }

    /// Whether season/episode tracking applies and has been set up.
    pub fn has_episode_tracking(&self) -> bool {
        self.media_type.has_episodes() && self.total_episodes() > 0
    }

    /// Episodes in the whole show, across all seasons.
    pub fn total_episodes(&self) -> u32 {
        self.season_episodes.iter().sum()
    }

    /// How many episodes have been watched in total for the given progress,
    /// counting every earlier season in full.
    pub fn episodes_watched_at(&self, progress: EpisodeProgress) -> u32 {
        items_done(&self.season_episodes, progress.season, progress.episode)
    }

    /// Whether volume/chapter tracking applies and has been set up.
    pub fn has_chapter_tracking(&self) -> bool {
        self.media_type.has_chapters() && self.total_chapters() > 0
    }

    /// Chapters in the whole work, across all volumes.
    pub fn total_chapters(&self) -> u32 {
        self.volume_chapters.iter().sum()
    }

    /// How many chapters have been read in total for the given progress,
    /// counting every earlier volume in full.
    pub fn chapters_read_at(&self, progress: ChapterProgress) -> u32 {
        items_done(&self.volume_chapters, progress.volume, progress.chapter)
    }

    /// Keeps both progress values inside the current seasons/episodes and
    /// volumes/chapters. Call after the layout changes, e.g. when a season is
    /// removed or shortened.
    pub fn clamp_progress(&mut self) {
        clamp_position(
            &self.season_episodes,
            &mut self.progress.season,
            &mut self.progress.episode,
        );
        clamp_position(
            &self.volume_chapters,
            &mut self.chapter_progress.volume,
            &mut self.chapter_progress.chapter,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(season_episodes: Vec<u32>, season: u32, episode: u32) -> MediaEntry {
        MediaEntry {
            season_episodes,
            progress: EpisodeProgress { season, episode },
            ..MediaEntry::new("Show", MediaType::Tv, Status::Watching)
        }
    }

    fn manga(volume_chapters: Vec<u32>, volume: u32, chapter: u32) -> MediaEntry {
        MediaEntry {
            volume_chapters,
            chapter_progress: ChapterProgress { volume, chapter },
            ..MediaEntry::new("Series", MediaType::Manga, Status::Watching)
        }
    }

    fn watched(entry: &MediaEntry) -> u32 {
        entry.episodes_watched_at(entry.progress)
    }

    fn read(entry: &MediaEntry) -> u32 {
        entry.chapters_read_at(entry.chapter_progress)
    }

    #[test]
    fn only_tv_and_anime_have_episodes() {
        for media_type in MediaType::all() {
            let expected = matches!(media_type, MediaType::Tv | MediaType::Anime);
            assert_eq!(media_type.has_episodes(), expected);
        }
    }

    #[test]
    fn only_manga_books_and_comics_have_chapters() {
        for media_type in MediaType::all() {
            let expected = matches!(
                media_type,
                MediaType::Manga | MediaType::Book | MediaType::Comic
            );
            assert_eq!(media_type.has_chapters(), expected);
            // A type never has both kinds of progress.
            assert!(!(media_type.has_chapters() && media_type.has_episodes()));
        }
    }

    #[test]
    fn totals_and_watched_count_across_seasons() {
        let entry = show(vec![7, 13, 10], 2, 5);
        assert_eq!(entry.total_episodes(), 30);
        // All 7 of season 1, plus 5 of season 2.
        assert_eq!(watched(&entry), 12);
        assert!(entry.has_episode_tracking());
    }

    #[test]
    fn totals_and_read_count_across_volumes() {
        let entry = manga(vec![8, 9, 9], 3, 2);
        assert_eq!(entry.total_chapters(), 26);
        // All 8 + 9 chapters of volumes 1 and 2, plus 2 of volume 3.
        assert_eq!(read(&entry), 19);
        assert!(entry.has_chapter_tracking());
        assert!(!entry.has_episode_tracking());
    }

    #[test]
    fn not_started_means_nothing_watched() {
        assert_eq!(watched(&show(vec![12], 0, 0)), 0);
        // Season picked but no episode yet: earlier seasons count in full.
        assert_eq!(watched(&show(vec![12, 12], 2, 0)), 12);
        assert_eq!(read(&manga(vec![10], 0, 0)), 0);
        assert_eq!(read(&manga(vec![10, 10], 2, 0)), 10);
    }

    #[test]
    fn no_seasons_means_no_tracking() {
        let entry = show(Vec::new(), 0, 0);
        assert!(!entry.has_episode_tracking());
        assert_eq!(entry.total_episodes(), 0);

        let mut movie = show(vec![12], 0, 0);
        movie.media_type = MediaType::Movie;
        assert!(!movie.has_episode_tracking());
    }

    #[test]
    fn no_volumes_or_wrong_type_means_no_chapter_tracking() {
        assert!(!manga(Vec::new(), 0, 0).has_chapter_tracking());

        let mut movie = manga(vec![10], 0, 0);
        movie.media_type = MediaType::Movie;
        assert!(!movie.has_chapter_tracking());
    }

    #[test]
    fn clamp_progress_follows_shrinking_seasons() {
        // Watched S3E9, then the show is edited down to 2 seasons of 6 episodes.
        let mut entry = show(vec![6, 6], 3, 9);
        entry.clamp_progress();
        assert!(
            entry.progress
                == EpisodeProgress {
                    season: 2,
                    episode: 6
                }
        );

        // Shortening the current season pulls the episode back too.
        let mut entry = show(vec![12, 4], 2, 9);
        entry.clamp_progress();
        assert!(
            entry.progress
                == EpisodeProgress {
                    season: 2,
                    episode: 4
                }
        );

        // Removing every season resets progress.
        let mut entry = show(Vec::new(), 2, 4);
        entry.clamp_progress();
        assert!(entry.progress == EpisodeProgress::default());
    }

    #[test]
    fn clamp_progress_follows_shrinking_volumes() {
        let mut entry = manga(vec![5, 5], 4, 9);
        entry.clamp_progress();
        assert!(
            entry.chapter_progress
                == ChapterProgress {
                    volume: 2,
                    chapter: 5
                }
        );

        let mut entry = manga(vec![20, 3], 2, 9);
        entry.clamp_progress();
        assert!(
            entry.chapter_progress
                == ChapterProgress {
                    volume: 2,
                    chapter: 3
                }
        );

        let mut entry = manga(Vec::new(), 2, 4);
        entry.clamp_progress();
        assert!(entry.chapter_progress == ChapterProgress::default());
    }
}
