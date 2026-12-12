//! Media data types.

use super::view::View;

#[derive(Clone, PartialEq)]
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

#[derive(Clone)]
pub struct MediaEntry {
    pub title: String,
    pub media_type: MediaType,
    pub status: String,
    pub rating: u8,
    pub notes: String,
}
