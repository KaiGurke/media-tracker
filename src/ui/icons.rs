//! [Lucide](https://lucide.dev) icons.
//!
//! The icons come from the Lucide icon font (the `lucide-icons` crate). The font
//! is registered once at startup with [`install`]. It is added both as its own
//! font family (for icons drawn on their own) and as a fallback of egui's
//! regular text fonts, so an icon can also be written inline in any label or
//! button text: `format!("{} Save", icons::glyph(Icon::Save))`, or simply
//! [`with_text`].

use eframe::egui::epaint::text::{FontInsert, FontPriority, FontTweak, InsertFontFamily};
use eframe::egui::{self, FontData, FontFamily, FontId, RichText};
pub use lucide_icons::Icon;
use lucide_icons::LUCIDE_FONT_BYTES;

use crate::models::{MediaType, Status, View};

/// Name of the Lucide font in egui's font definitions.
const FONT_NAME: &str = "lucide";
/// Name of the copy of the Lucide font that is used inside normal text.
const INLINE_FONT_NAME: &str = "lucide-inline";
/// How far (as a fraction of the font size) icons inside text are moved down so
/// they line up with the text around them.
const INLINE_Y_OFFSET: f32 = 0.1;

/// The font family that contains only the Lucide icons.
pub fn family() -> FontFamily {
    FontFamily::Name(FONT_NAME.into())
}

/// Registers the Lucide font with egui. Call once at startup.
pub fn install(ctx: &egui::Context) {
    // Own family, for icons drawn on their own.
    ctx.add_font(FontInsert::new(
        FONT_NAME,
        FontData::from_static(LUCIDE_FONT_BYTES),
        vec![InsertFontFamily {
            family: family(),
            priority: FontPriority::Highest,
        }],
    ));

    // Fallback of the normal fonts, so icons also work inside text. As a
    // fallback the icons sit a little above the text's center, so this copy of
    // the font is shifted down to line them up.
    ctx.add_font(FontInsert::new(
        INLINE_FONT_NAME,
        FontData::from_static(LUCIDE_FONT_BYTES).tweak(FontTweak {
            y_offset_factor: INLINE_Y_OFFSET,
            ..Default::default()
        }),
        vec![
            InsertFontFamily {
                family: FontFamily::Proportional,
                priority: FontPriority::Lowest,
            },
            InsertFontFamily {
                family: FontFamily::Monospace,
                priority: FontPriority::Lowest,
            },
        ],
    ));
}

/// The character that draws `icon` in the Lucide font.
pub fn glyph(icon: Icon) -> char {
    char::from(icon)
}

/// Font for an icon drawn on its own at `size`.
pub fn font_id(size: f32) -> FontId {
    FontId::new(size, family())
}

/// An icon as rich text of the given size. Chain `.color(..)` etc. as needed.
pub fn rich(icon: Icon, size: f32) -> RichText {
    RichText::new(glyph(icon).to_string()).font(font_id(size))
}

/// `"<icon>  <text>"`, for labels and buttons that show an icon in front of
/// their text.
pub fn with_text(icon: Icon, text: &str) -> String {
    format!("{}  {text}", glyph(icon))
}

/// A label with an icon in front of its text.
pub fn label(ui: &mut egui::Ui, icon: Icon, text: &str) -> egui::Response {
    ui.label(with_text(icon, text))
}

/// A bold section/field heading with an icon in front.
pub fn heading_label(ui: &mut egui::Ui, icon: Icon, text: &str, size: f32) -> egui::Response {
    ui.label(RichText::new(with_text(icon, text)).strong().size(size))
}

/// A button with an icon in front of its text.
pub fn button(icon: Icon, text: &str) -> egui::Button<'static> {
    egui::Button::new(with_text(icon, text))
}

/// A small button with an icon in front of its text.
pub fn small_button(ui: &mut egui::Ui, icon: Icon, text: &str) -> egui::Response {
    ui.small_button(with_text(icon, text))
}

/// The icon of a page in the navigation.
pub fn view_icon(view: View) -> Icon {
    match view {
        View::Browse => Icon::LayoutGrid,
        View::Settings => Icon::Settings,
        View::Movies => media_type_icon(MediaType::Movie),
        View::Tv => media_type_icon(MediaType::Tv),
        View::Anime => media_type_icon(MediaType::Anime),
        View::Manga => media_type_icon(MediaType::Manga),
        View::VideoGames => media_type_icon(MediaType::VideoGame),
        View::Books => media_type_icon(MediaType::Book),
        View::Comics => media_type_icon(MediaType::Comic),
    }
}

/// The icon of a category.
pub fn media_type_icon(media_type: MediaType) -> Icon {
    match media_type {
        MediaType::Movie => Icon::Clapperboard,
        MediaType::Tv => Icon::Tv,
        MediaType::Anime => Icon::Sparkles,
        MediaType::Manga => Icon::BookImage,
        MediaType::VideoGame => Icon::Gamepad2,
        MediaType::Book => Icon::BookOpen,
        MediaType::Comic => Icon::MessageSquareText,
    }
}

/// The icon of a status.
pub fn status_icon(status: Status) -> Icon {
    match status {
        // "Watching", "Playing" and "Reading" all mean: in progress.
        Status::Watching => Icon::CirclePlay,
        Status::Completed => Icon::CircleCheck,
        Status::Planned => Icon::CalendarClock,
        Status::OnHold => Icon::CirclePause,
        Status::Dropped => Icon::CircleX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A context whose first frame has run, so the fonts are ready to query.
    fn ready_context() -> egui::Context {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("x");
        });
        output.textures_delta.clear();
        ctx
    }

    /// Every icon the app uses.
    fn used_icons() -> Vec<Icon> {
        let mut icons = vec![
            Icon::Search,
            Icon::Plus,
            Icon::Pencil,
            Icon::Trash2,
            Icon::Play,
            Icon::ExternalLink,
            Icon::X,
            Icon::Check,
            Icon::TriangleAlert,
            Icon::Star,
            Icon::Tag,
            Icon::StickyNote,
            Icon::File,
            Icon::FolderOpen,
            Icon::Link,
            Icon::CloudDownload,
            Icon::Languages,
            Icon::Palette,
            Icon::Database,
            Icon::EyeOff,
            Icon::Inbox,
        ];
        for view in [
            View::Browse,
            View::Movies,
            View::Tv,
            View::Anime,
            View::Manga,
            View::VideoGames,
            View::Books,
            View::Comics,
            View::Settings,
        ] {
            icons.push(view_icon(view));
        }
        for media_type in MediaType::all() {
            icons.push(media_type_icon(media_type));
        }
        for status in Status::all() {
            icons.push(status_icon(status));
        }
        icons
    }

    #[test]
    fn every_used_icon_is_in_the_lucide_font() {
        let ctx = ready_context();
        for icon in used_icons() {
            let ch = glyph(icon);
            assert!(
                ctx.fonts_mut(|fonts| fonts.has_glyph(&font_id(16.0), ch)),
                "{icon} is missing from the Lucide font family"
            );
        }
    }

    #[test]
    fn icons_also_work_inside_normal_text() {
        let ctx = ready_context();
        let text = with_text(Icon::Save, "Save");
        assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&FontId::proportional(14.0), &text)));
        assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&FontId::monospace(14.0), &text)));
    }

    #[test]
    fn without_installing_the_font_the_glyph_is_missing() {
        // Guards the test above: egui's own fonts don't contain Lucide glyphs.
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("x");
        });
        output.textures_delta.clear();
        assert!(!ctx.fonts_mut(|f| f.has_glyph(&FontId::proportional(14.0), glyph(Icon::Save))));
    }

    #[test]
    fn every_category_and_page_has_its_own_icon() {
        let mut seen = Vec::new();
        for media_type in MediaType::all() {
            let icon = media_type_icon(media_type);
            assert!(!seen.contains(&glyph(icon)), "{icon} is used twice");
            seen.push(glyph(icon));
        }
        // Pages of categories use their category's icon.
        assert_eq!(
            glyph(view_icon(View::Anime)),
            glyph(media_type_icon(MediaType::Anime))
        );
        assert_eq!(
            glyph(view_icon(View::VideoGames)),
            glyph(media_type_icon(MediaType::VideoGame))
        );
        assert_ne!(
            glyph(view_icon(View::Browse)),
            glyph(view_icon(View::Settings))
        );
    }

    #[test]
    fn every_status_has_its_own_icon() {
        let glyphs: Vec<char> = Status::all()
            .into_iter()
            .map(|status| glyph(status_icon(status)))
            .collect();
        for (i, a) in glyphs.iter().enumerate() {
            for b in &glyphs[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn with_text_puts_the_icon_first() {
        let text = with_text(Icon::Plus, "Add");
        assert!(text.starts_with(glyph(Icon::Plus)));
        assert!(text.ends_with("Add"));
    }
}
