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
                d.insert_temp(gloss_id(), None::<(GlossStyle, f32)>);
            });
        }
        Some(theme) => apply_look(ctx, &theme, theme.gloss.map(|style| (style, 1.0))),
    }
}

/// Makes `ctx` draw with `theme`'s colors and the given gloss (style and how
/// strong it is, 0 to 1), whatever `theme.gloss` says. Used while one theme
/// changes into another.
fn apply_look(ctx: &egui::Context, theme: &Theme, gloss: Option<(GlossStyle, f32)>) {
    let (which, preference) = if theme.dark {
        (egui::Theme::Dark, egui::ThemePreference::Dark)
    } else {
        (egui::Theme::Light, egui::ThemePreference::Light)
    };
    ctx.set_visuals_of(which, visuals_for(theme));
    ctx.set_theme(preference);
    let end = color(theme.accent_end);
    ctx.data_mut(|d| {
        d.insert_temp(accent_end_id(), Some(end));
        d.insert_temp(gloss_id(), gloss);
    });
}

/// The glossy-button style of the active theme and how strong it currently is
/// (0 to 1, less than 1 while a theme fades in or out); `None` for flat buttons
/// (and for the system theme).
pub fn gloss(ctx: &egui::Context) -> Option<(GlossStyle, f32)> {
    ctx.data(|d| {
        d.get_temp::<Option<(GlossStyle, f32)>>(gloss_id())
            .flatten()
    })
}

/// Page background: a bit darker than the navigation panel, which keeps the
/// theme's regular `panel_fill`. Works for both dark and light themes.
pub fn page_background(visuals: &egui::Visuals) -> Color32 {
    let factor = if visuals.dark_mode { 0.6 } else { 0.92 };
    let base = visuals.panel_fill;
    let darken = |channel: u8| (channel as f32 * factor).round() as u8;
    Color32::from_rgb(darken(base.r()), darken(base.g()), darken(base.b()))
}

/// What the system theme looks like (following the OS light/dark setting) as a
/// concrete [`Theme`], so another theme can change into it and out of it.
pub fn system_look(ctx: &egui::Context) -> Theme {
    let dark = ctx.system_theme() != Some(egui::Theme::Light);
    let visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let rgb = |c: Color32| [c.r(), c.g(), c.b()];
    let accent = visuals.selection.bg_fill;
    Theme {
        dark,
        panel: rgb(visuals.panel_fill),
        page: rgb(page_background(&visuals)),
        text: rgb(visuals.text_color()),
        accent: rgb(accent),
        accent_end: rgb(derived_accent_end(accent)),
        gloss: None,
    }
}

/// How long a theme takes to change into another, in seconds.
pub const TRANSITION_SECONDS: f64 = 0.35;

fn ease(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

/// The colors between `a` and `b`; `t` is 0 (`a`) to 1 (`b`). Things that cannot
/// be blended (dark or light base) switch halfway.
pub fn blend(a: &Theme, b: &Theme, t: f32) -> Theme {
    let mix = |x: [u8; 3], y: [u8; 3]| {
        let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        [
            channel(x[0], y[0]),
            channel(x[1], y[1]),
            channel(x[2], y[2]),
        ]
    };
    let later = t >= 0.5;
    Theme {
        dark: if later { b.dark } else { a.dark },
        panel: mix(a.panel, b.panel),
        page: mix(a.page, b.page),
        text: mix(a.text, b.text),
        accent: mix(a.accent, b.accent),
        accent_end: mix(a.accent_end, b.accent_end),
        gloss: if later { b.gloss } else { a.gloss },
    }
}

/// The gloss between two themes: it fades in, fades out, or (between two
/// different styles) the old one fades out before the new one fades in.
pub fn gloss_between(
    from: Option<GlossStyle>,
    to: Option<GlossStyle>,
    t: f32,
) -> Option<(GlossStyle, f32)> {
    let shown = match (from, to) {
        (None, None) => None,
        (Some(a), None) => Some((a, 1.0 - t)),
        (None, Some(b)) => Some((b, t)),
        (Some(a), Some(b)) if a == b => Some((a, 1.0)),
        (Some(a), Some(_)) if t < 0.5 => Some((a, 1.0 - 2.0 * t)),
        (Some(_), Some(b)) => Some((b, 2.0 * t - 1.0)),
    };
    shown.filter(|(_, strength)| *strength > 0.0)
}

/// One theme changing into another over [`TRANSITION_SECONDS`].
#[derive(Clone, Copy, Debug)]
pub struct Transition {
    from: Theme,
    to: Theme,
    /// What to apply for good when it is over (`None` is the system theme).
    target: Option<Theme>,
    started: f64,
}

impl Transition {
    /// Starts changing from `from` (what is on screen now) to `target` at time
    /// `now` (seconds). `to` is `target` as colors; for the system theme that
    /// is its [`system_look`].
    pub fn new(from: Theme, target: Option<Theme>, to: Theme, now: f64) -> Self {
        Self {
            from,
            to,
            target,
            started: now,
        }
    }

    pub fn is_over(&self, now: f64) -> bool {
        // A hair of slack, so adding the duration to the start counts as over.
        now - self.started >= TRANSITION_SECONDS - 1e-9
    }

    /// Shows the theme at time `now` (or, once over, the final theme).
    /// Returns what is on screen.
    pub fn apply(&self, ctx: &egui::Context, now: f64) -> Theme {
        if self.is_over(now) {
            apply(ctx, self.target);
            return self.to;
        }
        let t = ease((now - self.started) / TRANSITION_SECONDS);
        let theme = blend(&self.from, &self.to, t);
        apply_look(
            ctx,
            &theme,
            gloss_between(self.from.gloss, self.to.gloss, t),
        );
        theme
    }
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
    fn custom(panel: [u8; 3], gloss: Option<GlossStyle>) -> Theme {
        Theme {
            panel,
            gloss,
            ..Theme::dark()
        }
    }

    #[test]
    fn blending_themes_moves_every_color_from_one_to_the_other() {
        let a = Theme::dark();
        let b = Theme::light();
        assert_eq!(blend(&a, &b, 0.0), a);
        assert_eq!(blend(&a, &b, 1.0), b);
        let middle = blend(&a, &b, 0.5);
        for (m, (x, y)) in [
            (middle.panel, (a.panel, b.panel)),
            (middle.page, (a.page, b.page)),
            (middle.text, (a.text, b.text)),
            (middle.accent, (a.accent, b.accent)),
            (middle.accent_end, (a.accent_end, b.accent_end)),
        ] {
            for channel in 0..3 {
                let (lo, hi) = (x[channel].min(y[channel]), x[channel].max(y[channel]));
                assert!(
                    (lo..=hi).contains(&m[channel]),
                    "{m:?} between {x:?} and {y:?}"
                );
            }
        }
        // The dark/light base cannot be blended: it switches halfway.
        assert!(blend(&a, &b, 0.49).dark && !blend(&a, &b, 0.5).dark);
    }

    #[test]
    fn gloss_fades_in_out_or_hands_over_between_styles() {
        use GlossStyle::{Aqua, Glass};
        assert_eq!(gloss_between(None, None, 0.5), None);
        assert_eq!(
            gloss_between(Some(Aqua), Some(Aqua), 0.3),
            Some((Aqua, 1.0))
        );
        assert_eq!(gloss_between(None, Some(Aqua), 0.25), Some((Aqua, 0.25)));
        assert_eq!(gloss_between(Some(Aqua), None, 0.25), Some((Aqua, 0.75)));
        // Gone at the end of a fade-out and at the start of a fade-in.
        assert_eq!(gloss_between(Some(Aqua), None, 1.0), None);
        assert_eq!(gloss_between(None, Some(Aqua), 0.0), None);
        // Another style: the old one fades out, then the new one fades in.
        assert_eq!(
            gloss_between(Some(Aqua), Some(Glass), 0.25),
            Some((Aqua, 0.5))
        );
        assert_eq!(gloss_between(Some(Aqua), Some(Glass), 0.5), None);
        assert_eq!(
            gloss_between(Some(Aqua), Some(Glass), 0.75),
            Some((Glass, 0.5))
        );
    }

    #[test]
    fn the_system_look_matches_the_system_visuals() {
        let ctx = egui::Context::default();
        let look = system_look(&ctx);
        // Without an OS setting to ask, it is dark.
        assert!(look.dark);
        let visuals = egui::Visuals::dark();
        assert_eq!(color(look.panel), visuals.panel_fill);
        assert_eq!(color(look.page), page_background(&visuals));
        assert_eq!(color(look.accent), visuals.selection.bg_fill);
        assert_eq!(
            color(look.accent_end),
            derived_accent_end(visuals.selection.bg_fill)
        );
        assert_eq!(look.gloss, None);
    }

    #[test]
    fn a_transition_runs_from_the_old_theme_to_the_new_one_and_then_settles() {
        let ctx = egui::Context::default();
        let from = custom([10, 10, 10], None);
        let to = custom([210, 110, 60], Some(GlossStyle::Aqua));
        let transition = Transition::new(from, Some(to), to, 100.0);
        let panel = |ctx: &egui::Context| ctx.global_style().visuals.panel_fill;

        // The start looks like the old theme, no gloss yet.
        assert_eq!(transition.apply(&ctx, 100.0).panel, [10, 10, 10]);
        ctx.run_ui(Default::default(), |_| {})
            .textures_delta
            .clear();
        assert_eq!(panel(&ctx), Color32::from_rgb(10, 10, 10));
        assert_eq!(gloss(&ctx), None);

        // Partway, the colors are in between and the gloss is fading in.
        let middle = transition.apply(&ctx, 100.0 + TRANSITION_SECONDS / 2.0);
        assert!(middle.panel[0] > 10 && middle.panel[0] < 210, "{middle:?}");
        let (style, strength) = gloss(&ctx).expect("the gloss is fading in");
        assert_eq!(style, GlossStyle::Aqua);
        assert!(strength > 0.0 && strength < 1.0, "{strength}");
        assert!(!transition.is_over(100.0 + TRANSITION_SECONDS / 2.0));

        // Colors only move one way (no flicker back and forth).
        let mut last = 0;
        for step in 0..=20 {
            let now = 100.0 + TRANSITION_SECONDS * step as f64 / 20.0;
            let red = transition.apply(&ctx, now).panel[0];
            assert!(red >= last, "step {step}: {red} after {last}");
            last = red;
        }

        // At the end it is exactly the new theme, applied for good.
        let end = 100.0 + TRANSITION_SECONDS;
        assert!(transition.is_over(end));
        assert_eq!(transition.apply(&ctx, end), to);
        assert_eq!(gloss(&ctx), Some((GlossStyle::Aqua, 1.0)));
        assert_eq!(panel(&ctx), Color32::from_rgb(210, 110, 60));
    }

    #[test]
    fn a_transition_to_the_system_theme_hands_back_to_the_system_at_the_end() {
        let ctx = egui::Context::default();
        let custom_theme = custom([10, 10, 10], Some(GlossStyle::Glass));
        let system = system_look(&ctx);
        let transition = Transition::new(custom_theme, None, system, 0.0);
        transition.apply(&ctx, TRANSITION_SECONDS / 2.0);
        assert!(accent_end(&ctx).is_some(), "still a custom look partway");
        transition.apply(&ctx, TRANSITION_SECONDS);
        assert_eq!(accent_end(&ctx), None, "the system theme has no end color");
        assert_eq!(gloss(&ctx), None);
    }
}
