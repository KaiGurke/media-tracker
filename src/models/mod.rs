//! Domain models (data types).

pub mod media;
pub mod settings;
pub mod view;

pub use media::{ChapterProgress, EpisodeProgress, MediaEntry, MediaType, Status};
pub use settings::{GlossStyle, Language, Settings, Theme, ThemeChoice};
pub use view::View;
