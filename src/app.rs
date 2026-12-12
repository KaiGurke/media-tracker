//! Main application state and UI layout.

use eframe::egui;

use crate::models::{MediaEntry, MediaType, View};
use crate::ui;

pub struct MediaTrackerApp {
    pub current_view: View,
    pub entries: Vec<MediaEntry>,
    pub search_query: String,

    // Form fields for adding media
    new_title: String,
    new_status: String,
    new_rating: u8,
    new_notes: String,
}

impl Default for MediaTrackerApp {
    fn default() -> Self {
        Self {
            current_view: View::Explore,
            entries: Vec::new(),
            search_query: String::new(),
            new_title: String::new(),
            new_status: "Watching".to_string(),
            new_rating: 0,
            new_notes: String::new(),
        }
    }
}

impl eframe::App for MediaTrackerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Left navigation
        ui::show_nav(ui, &mut self.current_view);

        // Main content
        egui::CentralPanel::default().show(ui, |ui| {
            // Search bar (Explore + category pages only)
            if self.current_view.shows_search() {
                ui.horizontal(|ui| {
                    ui.label("🔍");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("Search media...")
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
            }

            match self.current_view {
                View::Explore => {
                    ui.heading("Explore");
                    ui.label("All your media will appear here later.");
                    ui.add_space(12.0);
                    ui.separator();
                    self.show_add_form(ui);
                    self.show_entry_list(ui);
                }
                View::Movies => {
                    ui.heading("Movies");
                    ui.label("Movie list will go here.");
                    ui.add_space(12.0);
                    self.show_add_form(ui);
                    self.show_filtered_list(ui, MediaType::Movie);
                }
                View::Tv => {
                    ui.heading("TV");
                    ui.label("TV shows list will go here.");
                    ui.add_space(12.0);
                    self.show_add_form(ui);
                    self.show_filtered_list(ui, MediaType::Tv);
                }
                View::Anime => {
                    ui.heading("Anime");
                    ui.label("Anime list will go here.");
                    ui.add_space(12.0);
                    self.show_add_form(ui);
                    self.show_filtered_list(ui, MediaType::Anime);
                }
                View::Manga => {
                    ui.heading("Manga");
                    ui.label("Manga list will go here.");
                    ui.add_space(12.0);
                    self.show_add_form(ui);
                    self.show_filtered_list(ui, MediaType::Manga);
                }
                View::VideoGames => {
                    ui.heading("Video Games");
                    ui.label("Video games list will go here.");
                    ui.add_space(12.0);
                    self.show_add_form(ui);
                    self.show_filtered_list(ui, MediaType::VideoGame);
                }
                View::Settings => {
                    ui.heading("Settings");
                    ui.label("Settings will go here later.");
                }
            }
        });
    }
}

impl MediaTrackerApp {
    fn show_add_form(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("➕ Add new media", |ui| {
            ui.horizontal(|ui| {
                ui.label("Title:");
                ui.text_edit_singleline(&mut self.new_title);
            });

            ui.horizontal(|ui| {
                ui.label("Status:");
                ui.text_edit_singleline(&mut self.new_status);
            });

            ui.horizontal(|ui| {
                ui.label("Rating (0–10):");
                ui.add(egui::Slider::new(&mut self.new_rating, 0..=10));
            });

            ui.horizontal(|ui| {
                ui.label("Notes:");
                ui.text_edit_singleline(&mut self.new_notes);
            });

            if ui.button("Add").clicked() && !self.new_title.trim().is_empty() {
                let media_type =
                    MediaType::from_view(self.current_view).unwrap_or(MediaType::Anime);

                self.entries.push(MediaEntry {
                    title: self.new_title.trim().to_string(),
                    media_type,
                    status: self.new_status.clone(),
                    rating: self.new_rating,
                    notes: self.new_notes.clone(),
                });

                self.new_title.clear();
                self.new_notes.clear();
                self.new_rating = 0;
                self.new_status = "Watching".to_string();
            }
        });
    }

    fn show_entry_list(&self, ui: &mut egui::Ui) {
        let query = self.search_query.to_lowercase();
        let filtered: Vec<&MediaEntry> = self
            .entries
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.title.to_lowercase().contains(&query)
                    || e.notes.to_lowercase().contains(&query)
                    || e.status.to_lowercase().contains(&query)
            })
            .collect();

        ui.add_space(12.0);
        ui.heading(format!("Your media ({})", filtered.len()));

        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in filtered {
                Self::render_entry(ui, entry);
            }
        });
    }

    fn show_filtered_list(&self, ui: &mut egui::Ui, media_type: MediaType) {
        let query = self.search_query.to_lowercase();
        let filtered: Vec<&MediaEntry> = self
            .entries
            .iter()
            .filter(|e| e.media_type == media_type)
            .filter(|e| {
                query.is_empty()
                    || e.title.to_lowercase().contains(&query)
                    || e.notes.to_lowercase().contains(&query)
                    || e.status.to_lowercase().contains(&query)
            })
            .collect();

        ui.add_space(8.0);
        ui.heading(format!("{} ({})", media_type.as_str(), filtered.len()));

        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in filtered {
                Self::render_entry(ui, entry);
            }
        });
    }

    fn render_entry(ui: &mut egui::Ui, entry: &MediaEntry) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(&entry.title);
                ui.label(format!("[{}]", entry.media_type.as_str()));
                ui.label(format!("• {}", entry.status));
                if entry.rating > 0 {
                    ui.label(format!("★ {}", entry.rating));
                }
            });
            if !entry.notes.is_empty() {
                ui.label(&entry.notes);
            }
        });
        ui.add_space(4.0);
    }
}
