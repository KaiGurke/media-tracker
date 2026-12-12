//! Left navigation panel.

use eframe::egui;

use crate::models::View;

/// Draws the left navigation bar and updates `current_view` when the user clicks.
pub fn show_nav(ui: &mut egui::Ui, current_view: &mut View) {
    egui::Panel::left("nav_panel")
        .exact_size(200.0)
        .resizable(false)
        .show(ui, |ui| {
            ui.add_space(8.0);

            // Explore
            if ui
                .selectable_label(*current_view == View::Explore, "Explore")
                .clicked()
            {
                *current_view = View::Explore;
            }

            ui.add_space(16.0);

            // Categories header
            ui.label(egui::RichText::new("Categories").strong().size(14.0));
            ui.separator();
            ui.add_space(4.0);

            for view in [
                View::Movies,
                View::Tv,
                View::Anime,
                View::Manga,
                View::VideoGames,
            ] {
                if ui
                    .selectable_label(*current_view == view, view.label())
                    .clicked()
                {
                    *current_view = view;
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // Settings
            if ui
                .selectable_label(*current_view == View::Settings, "Settings")
                .clicked()
            {
                *current_view = View::Settings;
            }

            // Footer
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("by KaiGurke using Grok")
                        .small()
                        .weak(),
                );
                ui.label(
                    egui::RichText::new(format!("Build v{}", env!("CARGO_PKG_VERSION")))
                        .small()
                        .weak(),
                );
                ui.add_space(8.0);
            });
        });
}
