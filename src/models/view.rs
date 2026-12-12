//! Navigation views / pages of the app.

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Browse,
    Movies,
    Tv,
    Anime,
    Manga,
    VideoGames,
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
            View::Settings => "Settings",
        }
    }

    /// Whether this view should show the top search bar.
    pub fn shows_search(&self) -> bool {
        matches!(
            self,
            View::Browse | View::Movies | View::Tv | View::Anime | View::Manga | View::VideoGames
        )
    }
}
