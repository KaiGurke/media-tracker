//! Domain models (data types).

pub mod media;
pub mod settings;
pub mod view;

pub use media::{ChapterProgress, EpisodeProgress, MediaEntry, MediaType, Status};
pub use settings::{
    CardStyle, GlossStyle, GradientDirection, Language, Settings, Theme, ThemeChoice,
    DEFAULT_BORDER_RADIUS, MAX_BORDER_RADIUS,
};
pub use view::View;
