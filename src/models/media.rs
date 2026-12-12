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
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaType::Movie => "Movie",
            MediaType::Tv => "TV",
            MediaType::Anime => "Anime",
            MediaType::Manga => "Manga",
            MediaType::VideoGame => "Video Game",
            MediaType::Book => "Book",
            MediaType::Comic => "Comic",
        }
    }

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
}

/// The last episode watched: a (1-based) season and an episode within it.
/// `episode == 0` means nothing watched yet in that season, and the default
/// (season 0, episode 0) means the show hasn't been started.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EpisodeProgress {
    pub season: u32,
    pub episode: u32,
}

impl MediaEntry {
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
        let season = progress.season as usize;
        if season == 0 {
            return 0;
        }
        let earlier: u32 = self.season_episodes.iter().take(season - 1).sum();
        let in_season = self.season_episodes.get(season - 1).copied().unwrap_or(0);
        earlier + progress.episode.min(in_season)
    }

    /// Keeps `progress` inside the current seasons/episodes. Call after the
    /// season layout changes, e.g. when a season is removed or shortened.
    pub fn clamp_progress(&mut self) {
        let seasons = self.season_episodes.len() as u32;
        if seasons == 0 {
            self.progress = EpisodeProgress::default();
            return;
        }
        if self.progress.season == 0 && self.progress.episode > 0 {
            self.progress.season = 1;
        }
        self.progress.season = self.progress.season.min(seasons);
        if self.progress.season == 0 {
            self.progress.episode = 0;
        } else {
            let in_season = self.season_episodes[self.progress.season as usize - 1];
            self.progress.episode = self.progress.episode.min(in_season);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(season_episodes: Vec<u32>, season: u32, episode: u32) -> MediaEntry {
        MediaEntry {
            title: "Show".into(),
            media_type: MediaType::Tv,
            status: Status::Watching,
            rating: 0,
            notes: String::new(),
            tags: Vec::new(),
            nsfw: false,
            season_episodes,
            progress: EpisodeProgress { season, episode },
        }
    }

    fn watched(entry: &MediaEntry) -> u32 {
        entry.episodes_watched_at(entry.progress)
    }

    #[test]
    fn only_tv_and_anime_have_episodes() {
        for media_type in MediaType::all() {
            let expected = matches!(media_type, MediaType::Tv | MediaType::Anime);
            assert_eq!(media_type.has_episodes(), expected);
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
    fn not_started_means_nothing_watched() {
        assert_eq!(watched(&show(vec![12], 0, 0)), 0);
        // Season picked but no episode yet: earlier seasons count in full.
        assert_eq!(watched(&show(vec![12, 12], 2, 0)), 12);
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
    fn clamp_progress_follows_shrinking_seasons() {
        // Watched S3E9, then the show is edited down to 2 seasons of 6 episodes.
        let mut entry = show(vec![6, 6], 3, 9);
        entry.clamp_progress();
        assert!(entry.progress == EpisodeProgress { season: 2, episode: 6 });

        // Shortening the current season pulls the episode back too.
        let mut entry = show(vec![12, 4], 2, 9);
        entry.clamp_progress();
        assert!(entry.progress == EpisodeProgress { season: 2, episode: 4 });

        // Removing every season resets progress.
        let mut entry = show(Vec::new(), 2, 4);
        entry.clamp_progress();
        assert!(entry.progress == EpisodeProgress::default());
    }
}
