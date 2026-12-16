//! Applying a [`Theme`] to egui.

use eframe::egui::{self, Color32};

use crate::models::{GlossStyle, Theme};

fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Black or white, whichever is easier to read on top of `background`.
pub fn contrast_on(background: Color32) -> Color32 {
    // Perceived brightness (ITU-R BT.601 weights).
    let brightness = 0.299 * background.r() as f32
        + 0.587 * background.g() as f32
        + 0.114 * background.b() as f32;
    if brightness > 140.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// The egui visuals for a theme.
pub fn visuals_for(theme: &Theme) -> egui::Visuals {
    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    let panel = color(theme.panel);
    let page = color(theme.page);
    let accent = color(theme.accent);

    visuals.panel_fill = panel;
    visuals.window_fill = panel;
    visuals.extreme_bg_color = page; // text boxes, sliders' backgrounds
    visuals.override_text_color = Some(color(theme.text));
    visuals.hyperlink_color = accent;
    visuals.selection.bg_fill = accent;
    visuals.selection.stroke.color = contrast_on(accent);
    visuals
}

/// The end of the accent gradient when a theme does not give one (the system
/// theme): the start color shifted towards blue.
pub fn derived_accent_end(start: Color32) -> Color32 {
    Color32::from_rgb(
        start.r().saturating_add(40),
        start.g().saturating_sub(20),
        start.b().saturating_add(60),
    )
}

/// Id used to store the glossy-button style on the egui context.
fn gloss_id() -> egui::Id {
    egui::Id::unique("media_tracker_gloss")
}

/// Id used to store the accent gradient end color on the egui context.
pub fn accent_end_id() -> egui::Id {
    egui::Id::unique("media_tracker_accent_end")
}

/// Makes `ctx` use `theme`, or follow the system light/dark setting for `None`.
pub fn apply(ctx: &egui::Context, theme: Option<Theme>) {
    match theme {
        None => {
            // Undo any custom colors and follow the OS again.
            ctx.set_visuals_of(egui::Theme::Dark, egui::Visuals::dark());
            ctx.set_visuals_of(egui::Theme::Light, egui::Visuals::light());
            ctx.set_theme(egui::ThemePreference::System);
            ctx.data_mut(|d| {
                d.insert_temp(accent_end_id(), None::<Color32>);
                d.insert_temp(gloss_id(), None::<GlossStyle>);
            });
        }
        Some(theme) => {
            let (which, preference) = if theme.dark {
                (egui::Theme::Dark, egui::ThemePreference::Dark)
            } else {
                (egui::Theme::Light, egui::ThemePreference::Light)
            };
            ctx.set_visuals_of(which, visuals_for(&theme));
            ctx.set_theme(preference);
            let end = color(theme.accent_end);
            ctx.data_mut(|d| {
                d.insert_temp(accent_end_id(), Some(end));
                d.insert_temp(gloss_id(), theme.gloss);
            });
        }
    }
}

/// The glossy-button style of the active theme; `None` for flat buttons (and
/// for the system theme).
pub fn gloss(ctx: &egui::Context) -> Option<GlossStyle> {
    ctx.data(|d| d.get_temp::<Option<GlossStyle>>(gloss_id()).flatten())
}

/// Accent gradient end color, if a custom theme is active.
pub fn accent_end(ctx: &egui::Context) -> Option<Color32> {
    ctx.data(|d| d.get_temp::<Option<Color32>>(accent_end_id()).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_on_the_accent_stays_readable() {
        assert_eq!(
            contrast_on(Color32::from_rgb(250, 250, 120)),
            Color32::BLACK
        );
        assert_eq!(contrast_on(Color32::from_rgb(10, 20, 80)), Color32::WHITE);
    }

    #[test]
    fn visuals_use_the_theme_colors() {
        let theme = Theme {
            dark: false,
            panel: [1, 2, 3],
            page: [4, 5, 6],
            text: [7, 8, 9],
            accent: [10, 200, 30],
            accent_end: [30, 100, 200],
            gloss: None,
        };
        let visuals = visuals_for(&theme);
        assert!(!visuals.dark_mode);
        assert_eq!(visuals.panel_fill, Color32::from_rgb(1, 2, 3));
        assert_eq!(visuals.window_fill, Color32::from_rgb(1, 2, 3));
        assert_eq!(visuals.extreme_bg_color, Color32::from_rgb(4, 5, 6));
        assert_eq!(
            visuals.override_text_color,
            Some(Color32::from_rgb(7, 8, 9))
        );
        assert_eq!(visuals.selection.bg_fill, Color32::from_rgb(10, 200, 30));
    }

    fn midnight() -> Theme {
        Theme {
            dark: true,
            panel: [22, 27, 45],
            page: [13, 17, 30],
            text: [205, 214, 244],
            accent: [137, 180, 250],
            accent_end: [200, 140, 255],
            gloss: Some(GlossStyle::Glass),
        }
    }

    #[test]
    fn applying_a_theme_switches_the_context_style() {
        let ctx = egui::Context::default();
        apply(&ctx, Some(midnight()));
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(
            ctx.global_style().visuals.panel_fill,
            Color32::from_rgb(22, 27, 45)
        );
        assert_eq!(accent_end(&ctx), Some(Color32::from_rgb(200, 140, 255)));

        apply(&ctx, Some(Theme::light()));
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(
            ctx.global_style().visuals.panel_fill,
            Color32::from_rgb(248, 248, 248)
        );
        assert_eq!(accent_end(&ctx), Some(Color32::from_rgb(184, 189, 255)));

        apply(&ctx, None);
        assert_eq!(accent_end(&ctx), None);
    }

    /// The Dark and Light themes use exactly the accent gradient that the
    /// system theme shows (egui's selection color and the derived end color), so
    /// the navigation buttons are the same blue in all three.
    #[test]
    fn dark_and_light_use_the_same_blue_as_the_system_theme() {
        for (theme, system) in [
            (Theme::dark(), egui::Visuals::dark()),
            (Theme::light(), egui::Visuals::light()),
        ] {
            let start = system.selection.bg_fill;
            assert_eq!(color(theme.accent), start);
            assert_eq!(color(theme.accent_end), derived_accent_end(start));
            assert!(
                theme.accent_end[2] > theme.accent_end[0],
                "the gradient ends in blue, not purple"
            );
        }
    }
}
