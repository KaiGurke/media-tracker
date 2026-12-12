//! Media data types.

use super::view::View;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    Movie,
    Tv,
    Anime,
    Manga,
    VideoGame,
}

impl MediaType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaType::Movie => "Movie",
            MediaType::Tv => "TV",
            MediaType::Anime => "Anime",
            MediaType::Manga => "Manga",
            MediaType::VideoGame => "Video Game",
        }
    }

    pub fn all() -> [MediaType; 5] {
        [
            MediaType::Movie,
            MediaType::Tv,
            MediaType::Anime,
            MediaType::Manga,
            MediaType::VideoGame,
        ]
    }

    pub fn from_view(view: View) -> Option<Self> {
        match view {
            View::Movies => Some(MediaType::Movie),
            View::Tv => Some(MediaType::Tv),
            View::Anime => Some(MediaType::Anime),
            View::Manga => Some(MediaType::Manga),
            View::VideoGames => Some(MediaType::VideoGame),
            View::Explore | View::Settings => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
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

#[derive(Clone)]
pub struct MediaEntry {
    pub title: String,
    pub media_type: MediaType,
    pub status: Status,
    pub rating: u8,
    pub notes: String,
}
