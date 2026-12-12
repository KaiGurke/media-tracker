//! Navigation views / pages of the app.

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Browse,
    Movies,
    Tv,
    Anime,
    Manga,
    VideoGames,
    Books,
    Comics,
    Settings,
}

impl View {
    pub fn label(&self) -> &'static str {
        match self {
            View::Browse => "Browse",
            View::Movies => "Movies",
            View::Tv => "TV",
            View::Anime => "Anime",
            View::Manga => "Manga",
            View::VideoGames => "Video Games",
            View::Books => "Books",
            View::Comics => "Comics",
            View::Settings => "Settings",
        }
    }

    /// Whether this view should show the top search bar.
    pub fn shows_search(&self) -> bool {
        !matches!(self, View::Settings)
    }
}
