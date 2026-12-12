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
    /// Whether this view should show the top search bar.
    pub fn shows_search(&self) -> bool {
        !matches!(self, View::Settings)
    }
}
