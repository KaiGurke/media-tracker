//! Left navigation panel.

use eframe::egui;

use crate::i18n::{self, Text, t};
use crate::models::{Language, MediaEntry, MediaType, View};
use crate::ui::theme;

/// Font size of the navigation buttons.
const BUTTON_SIZE: f32 = 17.0;
/// Font size of the section titles ("Categories", "Preferences").
const TITLE_SIZE: f32 = 11.0;
/// Font size of the item counts shown at the right of a button.
const COUNT_SIZE: f32 = 14.0;
/// Height of one navigation button.
const NAV_BUTTON_HEIGHT: f32 = 30.0;
/// Thickness of the lighter line along the top edge of each button.
const TOP_BORDER: f32 = 1.0;
/// Space between a button's edge and its label / count.
const BUTTON_TEXT_PAD: f32 = 10.0;

/// How many items belong to `view`: everything for Browse, the matching
/// category for a category page, and 0 for pages that list nothing.
fn count_for(view: View, entries: &[MediaEntry]) -> usize {
    match view {
        View::Browse => entries.len(),
        View::Settings => 0,
        _ => MediaType::from_view(view)
            .map(|media_type| {
                entries
                    .iter()
                    .filter(|e| e.media_type == media_type)
                    .count()
            })
            .unwrap_or(0),
    }
}

/// Blend `a` towards `b` by `t` (0 gives `a`, 1 gives `b`).
fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// A flat-colored mesh filling `rect` that fades from `left` to `right`.
///
/// The vertices go through `colored_vertex`, which gives them egui's white
/// texture coordinate. (Using other coordinates makes the mesh sample the font
/// texture, which mangles the colors.)
fn gradient_mesh(
    rect: egui::Rect,
    left: egui::Color32,
    right: egui::Color32,
) -> egui::epaint::Mesh {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

/// The accent gradient (start, end) of the active theme.
fn accent_gradient(ui: &egui::Ui) -> (egui::Color32, egui::Color32) {
    let start = ui.visuals().selection.bg_fill;
    let end = theme::accent_end(ui.ctx()).unwrap_or_else(|| {
        // No custom theme: derive an end color from the start color.
        egui::Color32::from_rgb(
            start.r().saturating_add(40),
            start.g().saturating_sub(20),
            start.b().saturating_add(60),
        )
    });
    (start, end)
}

/// How strongly the accent shows in a button: faint at rest, stronger under
/// the pointer and full for the selected page.
fn accent_strength(selected: bool, hovered: bool, pressed: bool) -> f32 {
    if selected {
        1.0
    } else if pressed {
        0.8
    } else if hovered {
        0.6
    } else {
        0.3
    }
}

/// The colors one navigation button is drawn with.
struct ButtonStyle {
    left: egui::Color32,
    right: egui::Color32,
    border_left: egui::Color32,
    border_right: egui::Color32,
    text: egui::Color32,
}

fn button_style(
    panel: egui::Color32,
    text: egui::Color32,
    (start, end): (egui::Color32, egui::Color32),
    strength: f32,
) -> ButtonStyle {
    let left = mix(panel, start, strength);
    let right = mix(panel, end, strength);
    ButtonStyle {
        left,
        right,
        // The top line is a lighter version of the full accent gradient.
        border_left: mix(start, egui::Color32::WHITE, 0.45),
        border_right: mix(end, egui::Color32::WHITE, 0.45),
        // Strong accents need black or white text; faint ones keep the theme's.
        text: if strength >= 0.5 {
            theme::contrast_on(mix(left, right, 0.5))
        } else {
            text
        },
    }
}

/// A navigation button with an accent gradient, a thin lighter line along its
/// top edge and an optional item count on the right (left out when 0).
/// Returns `true` when clicked.
fn nav_button(ui: &mut egui::Ui, selected: bool, label: &str, count: usize) -> bool {
    let size = egui::vec2(ui.available_width(), NAV_BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let strength = accent_strength(
            selected,
            response.hovered(),
            response.is_pointer_button_down_on(),
        );
        let style = button_style(
            ui.visuals().panel_fill,
            ui.visuals().text_color(),
            accent_gradient(ui),
            strength,
        );
        let painter = ui.painter();

        // Gradient background, then the lighter line on the top edge only.
        painter.add(egui::Shape::mesh(gradient_mesh(
            rect,
            style.left,
            style.right,
        )));
        let top_line = egui::Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right(), rect.top() + TOP_BORDER),
        );
        painter.add(egui::Shape::mesh(gradient_mesh(
            top_line,
            style.border_left,
            style.border_right,
        )));

        painter.text(
            rect.left_center() + egui::vec2(BUTTON_TEXT_PAD, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(BUTTON_SIZE),
            style.text,
        );
        if count > 0 {
            painter.text(
                rect.right_center() - egui::vec2(BUTTON_TEXT_PAD, 0.0),
                egui::Align2::RIGHT_CENTER,
                count.to_string(),
                egui::FontId::proportional(COUNT_SIZE),
                if strength >= 0.5 {
                    style.text
                } else {
                    ui.visuals().weak_text_color()
                },
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.5, style.text),
                egui::StrokeKind::Inside,
            );
        }
    }

    response.clicked()
}

/// A small section title shown above a separator.
fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).strong().size(TITLE_SIZE));
    ui.separator();
}

/// Draws the left navigation bar and updates `current_view` when the user clicks.
pub fn show_nav(
    ui: &mut egui::Ui,
    current_view: &mut View,
    entries: &[MediaEntry],
    lang: Language,
) {
    egui::Panel::left("nav_panel")
        .exact_size(200.0)
        .resizable(false)
        .show(ui, |ui| {
            ui.add_space(8.0);

            // Browse
            let count = count_for(View::Browse, entries);
            if nav_button(
                ui,
                *current_view == View::Browse,
                t(lang, Text::Browse),
                count,
            ) {
                *current_view = View::Browse;
            }

            ui.add_space(16.0);

            // Categories
            section_title(ui, t(lang, Text::Categories));
            ui.add_space(4.0);

            for view in [
                View::Movies,
                View::Tv,
                View::Anime,
                View::Manga,
                View::VideoGames,
                View::Books,
                View::Comics,
            ] {
                let count = count_for(view, entries);
                if nav_button(
                    ui,
                    *current_view == view,
                    i18n::view_label(lang, view),
                    count,
                ) {
                    *current_view = view;
                }
            }

            ui.add_space(16.0);

            // Preferences
            section_title(ui, t(lang, Text::Preferences));
            ui.add_space(4.0);

            if nav_button(
                ui,
                *current_view == View::Settings,
                t(lang, Text::Settings),
                0,
            ) {
                *current_view = View::Settings;
            }

            // Footer
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("by KaiGurke using AI").small().weak());
                ui.label(
                    egui::RichText::new(format!("Build v{}", env!("CARGO_PKG_VERSION")))
                        .small()
                        .weak(),
                );
                ui.add_space(8.0);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Status;

    fn entry(media_type: MediaType) -> MediaEntry {
        MediaEntry::new("x", media_type, Status::Planned)
    }

    use eframe::egui::epaint::Mesh;
    use std::sync::Arc;

    use crate::models::Theme;

    /// Runs one frame of the navigation bar and returns what it drew.
    fn draw_nav(ctx: &egui::Context, view: View) -> Vec<Arc<Mesh>> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut view = view;
        let mut output = ctx.run_ui(input, |ui| {
            show_nav(ui, &mut view, &[], Language::English);
        });
        output.textures_delta.clear();

        fn collect(shape: &egui::Shape, out: &mut Vec<Arc<Mesh>>) {
            match shape {
                egui::Shape::Mesh(mesh) => out.push(mesh.clone()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let mut meshes = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut meshes);
        }
        meshes
    }

    /// Color of the top-left (`left`) or top-right vertex of a gradient mesh.
    fn left_color(mesh: &Mesh) -> egui::Color32 {
        mesh.vertices[0].color
    }
    fn right_color(mesh: &Mesh) -> egui::Color32 {
        mesh.vertices[1].color
    }
    fn brightness(color: egui::Color32) -> u32 {
        color.r() as u32 + color.g() as u32 + color.b() as u32
    }

    #[test]
    fn gradient_mesh_fades_left_to_right_without_sampling_the_font_texture() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 30.0));
        let red = egui::Color32::from_rgb(200, 0, 0);
        let blue = egui::Color32::from_rgb(0, 0, 200);
        let mesh = gradient_mesh(rect, red, blue);

        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.indices.len(), 6);
        assert_eq!(mesh.calc_bounds(), rect);
        for vertex in &mesh.vertices {
            assert_eq!(
                vertex.uv,
                egui::epaint::WHITE_UV,
                "every vertex must use the white texel, or the font atlas tints the gradient"
            );
        }
        // Left side is the start color, right side the end color.
        assert_eq!(left_color(&mesh), red);
        assert_eq!(right_color(&mesh), blue);
        assert_eq!(mesh.vertices[2].color, blue);
        assert_eq!(mesh.vertices[3].color, red);
    }

    #[test]
    fn every_nav_button_has_a_gradient_and_a_lighter_top_line() {
        let ctx = egui::Context::default();
        let meshes = draw_nav(&ctx, View::Browse);

        // Browse + 7 categories + Settings = 9 buttons, each with a gradient
        // and a top line.
        let (lines, buttons): (Vec<_>, Vec<_>) = meshes
            .iter()
            .partition(|m| (m.calc_bounds().height() - TOP_BORDER).abs() < 0.01);
        assert_eq!(buttons.len(), 9, "one gradient per button");
        assert_eq!(lines.len(), 9, "one top line per button");

        for button in &buttons {
            let bounds = button.calc_bounds();
            assert!((bounds.height() - NAV_BUTTON_HEIGHT).abs() < 0.01);
            assert_ne!(
                left_color(button),
                right_color(button),
                "must be a gradient"
            );

            // The line sits on the top edge only and spans the button.
            let line = lines
                .iter()
                .find(|l| (l.calc_bounds().top() - bounds.top()).abs() < 0.01)
                .expect("each button has a line on its top edge");
            let line_bounds = line.calc_bounds();
            assert_eq!(line_bounds.left(), bounds.left());
            assert_eq!(line_bounds.right(), bounds.right());
            assert!(line_bounds.bottom() < bounds.center().y, "top edge only");

            // ...and is lighter than the button.
            assert!(brightness(left_color(line)) > brightness(left_color(button)));
            assert!(brightness(right_color(line)) > brightness(right_color(button)));
        }
    }

    #[test]
    fn selected_button_shows_the_full_accent_gradient_of_the_theme() {
        let ctx = egui::Context::default();
        theme::apply(&ctx, Some(Theme::midnight()));
        let meshes = draw_nav(&ctx, View::Browse);
        let theme = Theme::midnight();

        // The first gradient drawn is the Browse button, which is selected.
        let browse = &meshes[0];
        assert_eq!(
            left_color(browse),
            egui::Color32::from_rgb(theme.accent[0], theme.accent[1], theme.accent[2])
        );
        assert_eq!(
            right_color(browse),
            egui::Color32::from_rgb(
                theme.accent_end[0],
                theme.accent_end[1],
                theme.accent_end[2]
            ),
            "the end of the gradient is the theme's end color"
        );

        // Unselected buttons only show a faint version of it.
        let movies = meshes
            .iter()
            .filter(|m| (m.calc_bounds().height() - NAV_BUTTON_HEIGHT).abs() < 0.01)
            .nth(1)
            .unwrap();
        assert_ne!(left_color(movies), left_color(browse));
        assert!(brightness(left_color(movies)) < brightness(left_color(browse)));
    }

    #[test]
    fn button_text_stays_readable_on_the_accent() {
        let panel = egui::Color32::from_rgb(20, 20, 30);
        let text = egui::Color32::from_rgb(230, 230, 230);
        let bright = (
            egui::Color32::from_rgb(250, 250, 120),
            egui::Color32::from_rgb(250, 200, 120),
        );
        let dark = (
            egui::Color32::from_rgb(10, 20, 80),
            egui::Color32::from_rgb(40, 20, 100),
        );
        assert_eq!(
            button_style(panel, text, bright, 1.0).text,
            egui::Color32::BLACK
        );
        assert_eq!(
            button_style(panel, text, dark, 1.0).text,
            egui::Color32::WHITE
        );
        // Faint (unselected) buttons keep the theme's text color.
        assert_eq!(button_style(panel, text, bright, 0.3).text, text);
    }

    #[test]
    fn counts_books_and_comics() {
        let entries = vec![
            entry(MediaType::Book),
            entry(MediaType::Book),
            entry(MediaType::Book),
            entry(MediaType::Comic),
        ];

        assert_eq!(count_for(View::Books, &entries), 3);
        assert_eq!(count_for(View::Comics, &entries), 1);
        assert_eq!(count_for(View::Browse, &entries), 4);
        assert_eq!(count_for(View::Manga, &entries), 0);
    }

    #[test]
    fn counts_total_and_per_category() {
        let entries = vec![
            entry(MediaType::Anime),
            entry(MediaType::Anime),
            entry(MediaType::Movie),
            entry(MediaType::VideoGame),
        ];

        assert_eq!(count_for(View::Browse, &entries), 4);
        assert_eq!(count_for(View::Anime, &entries), 2);
        assert_eq!(count_for(View::Movies, &entries), 1);
        assert_eq!(count_for(View::VideoGames, &entries), 1);
        // Categories with no items count 0, which the nav hides.
        assert_eq!(count_for(View::Tv, &entries), 0);
        assert_eq!(count_for(View::Manga, &entries), 0);
        assert_eq!(count_for(View::Settings, &entries), 0);
    }

    #[test]
    fn empty_list_counts_zero_everywhere() {
        assert_eq!(count_for(View::Browse, &[]), 0);
        assert_eq!(count_for(View::Anime, &[]), 0);
    }
}
