#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_title("Media Tracker"),
        ..Default::default()
    };

    eframe::run_native(
        "Media Tracker",
        options,
        Box::new(|_cc| Ok(Box::new(MediaTrackerApp::default()))),
    )
}

// --- Navigation ---

#[derive(Clone, Copy, PartialEq)]
enum View {
    Explore,
    Movies,
    Tv,
    Anime,
    Manga,
    VideoGames,
}

impl View {
    fn label(&self) -> &'static str {
        match self {
            View::Explore => "Explore",
            View::Movies => "Movies",
            View::Tv => "TV",
            View::Anime => "Anime",
            View::Manga => "Manga",
            View::VideoGames => "Video Games",
        }
    }
}

// --- Data model ---

#[derive(Clone, PartialEq)]
enum MediaType {
    Movie,
    Tv,
    Anime,
    Manga,
    VideoGame,
}

impl MediaType {
    fn as_str(&self) -> &'static str {
        match self {
            MediaType::Movie => "Movie",
            MediaType::Tv => "TV",
            MediaType::Anime => "Anime",
            MediaType::Manga => "Manga",
            MediaType::VideoGame => "Video Game",
        }
    }
}

#[derive(Clone)]
struct MediaEntry {
    title: String,
    media_type: MediaType,
    status: String,
    rating: u8,
    notes: String,
}

// --- App state ---

struct MediaTrackerApp {
    current_view: View,
    entries: Vec<MediaEntry>,

    // Temporary form fields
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
            new_title: String::new(),
            new_status: "Watching".to_string(),
            new_rating: 0,
            new_notes: String::new(),
        }
    }
}

impl eframe::App for MediaTrackerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // ========== LEFT NAVIGATION BAR ==========
        egui::Panel::left("nav_panel")
            .exact_size(200.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(8.0);

                // Explore button
                let explore_selected = self.current_view == View::Explore;
                if ui
                    .selectable_label(explore_selected, "Explore")
                    .clicked()
                {
                    self.current_view = View::Explore;
                }

                ui.add_space(16.0);

                // Categories header + separator
                ui.label(egui::RichText::new("Categories").strong().size(14.0));
                ui.separator();

                ui.add_space(4.0);

                // Category buttons
                for view in [
                    View::Movies,
                    View::Tv,
                    View::Anime,
                    View::Manga,
                    View::VideoGames,
                ] {
                    let selected = self.current_view == view;
                    if ui.selectable_label(selected, view.label()).clicked() {
                        self.current_view = view;
                    }
                }

                // Push footer to the bottom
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

        // ========== MAIN CONTENT AREA ==========
        egui::CentralPanel::default().show(ui, |ui| {
            match self.current_view {
                View::Explore => {
                    ui.heading("Explore");
                    ui.label("All your media will appear here later.");
                    ui.add_space(12.0);
                    ui.separator();

                    // Temporary: keep the old add form here for now so you can still test
                    self.show_add_form(ui);
                    self.show_entry_list(ui);
                }
                View::Movies => {
                    ui.heading("Movies");
                    ui.label("Movie list will go here.");
                }
                View::Tv => {
                    ui.heading("TV");
                    ui.label("TV shows list will go here.");
                }
                View::Anime => {
                    ui.heading("Anime");
                    ui.label("Anime list will go here.");
                }
                View::Manga => {
                    ui.heading("Manga");
                    ui.label("Manga list will go here.");
                }
                View::VideoGames => {
                    ui.heading("Video Games");
                    ui.label("Video games list will go here.");
                }
            }
        });
    }
}

// Helper methods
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
                self.entries.push(MediaEntry {
                    title: self.new_title.trim().to_string(),
                    media_type: MediaType::Anime, // temporary default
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
        ui.add_space(12.0);
        ui.heading(format!("Your media ({})", self.entries.len()));

        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in &self.entries {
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
        });
    }
}