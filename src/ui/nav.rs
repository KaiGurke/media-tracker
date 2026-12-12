//! Left navigation panel.

use eframe::egui;

use crate::i18n::{self, Text, t};
use crate::models::{Language, MediaEntry, MediaType, View};

/// Font size of the navigation buttons.
const BUTTON_SIZE: f32 = 17.0;
/// Font size of the section titles ("Categories", "Preferences").
const TITLE_SIZE: f32 = 11.0;
/// Font size of the item counts shown at the right of a button.
const COUNT_SIZE: f32 = 14.0;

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

/// Paint a horizontal accent gradient over `rect` (used for selected nav items).
fn paint_accent_gradient(ui: &egui::Ui, rect: egui::Rect) {
    let start = ui.visuals().selection.bg_fill;
    let end = crate::ui::theme::accent_end(ui.ctx()).unwrap_or_else(|| {
        egui::Color32::from_rgb(
            start.r().saturating_add(40).min(255),
            start.g().saturating_sub(20),
            start.b().saturating_add(60).min(255),
        )
    });
    let mut mesh = egui::epaint::Mesh::with_texture(egui::TextureId::default());
    let left = rect.left_top();
    let right = rect.right_top();
    let bottom_left = rect.left_bottom();
    let bottom_right = rect.right_bottom();
    let i0 = mesh.vertices.len() as u32;
    mesh.vertices.push(egui::epaint::Vertex {
        pos: left,
        uv: egui::pos2(0.0, 0.0),
        color: start,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: right,
        uv: egui::pos2(1.0, 0.0),
        color: end,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: bottom_right,
        uv: egui::pos2(1.0, 1.0),
        color: end,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: bottom_left,
        uv: egui::pos2(0.0, 1.0),
        color: start,
    });
    mesh.indices
        .extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// A navigation button with an optional item count on the right.
/// The count is left out when it is 0. Returns `true` when clicked.
fn nav_button(ui: &mut egui::Ui, selected: bool, label: &str, count: usize) -> bool {
    // Justified layout: the button fills the row, so the highlight spans the panel.
    let response = ui
        .with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
            ui.selectable_label(selected, egui::RichText::new(label).size(BUTTON_SIZE))
        })
        .inner;

    // Overlay a gradient on the selected item so the accent reads as a gradient.
    if selected {
        paint_accent_gradient(ui, response.rect);
        // Redraw the label text on top of the gradient.
        ui.painter().text(
            response.rect.left_center() + egui::vec2(ui.spacing().button_padding.x, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(BUTTON_SIZE),
            ui.visuals().selection.stroke.color,
        );
    }

    if count > 0 {
        ui.painter().text(
            egui::pos2(
                response.rect.right() - ui.spacing().button_padding.x,
                response.rect.center().y,
            ),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            egui::FontId::proportional(COUNT_SIZE),
            if selected {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().weak_text_color()
            },
        );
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
