//! Main application state and UI layout.

use eframe::egui::{self, Align2, Color32, Order, Sense};

use crate::models::{MediaEntry, MediaType, Status, View};
use crate::ui;

pub struct MediaTrackerApp {
    pub current_view: View,
    pub entries: Vec<MediaEntry>,
    pub search_query: String,

    // Add / Edit dialog
    dialog_open: bool,
    editing_index: Option<usize>,
    form_title: String,
    form_status: Status,
    form_category: MediaType,
    form_rating: u8,
    form_notes: String,
}

impl Default for MediaTrackerApp {
    fn default() -> Self {
        Self {
            current_view: View::Explore,
            entries: Vec::new(),
            search_query: String::new(),
            dialog_open: false,
            editing_index: None,
            form_title: String::new(),
            form_status: Status::Watching,
            form_category: MediaType::Anime,
            form_rating: 0,
            form_notes: String::new(),
        }
    }
}

impl eframe::App for MediaTrackerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Left navigation
        ui::show_nav(ui, &mut self.current_view);

        // Main content
        egui::CentralPanel::default().show(ui, |ui| {
            // Search bar + Add button (Explore + category pages only)
            if self.current_view.shows_search() {
                ui.horizontal(|ui| {
                    ui.label("🔍");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("Search media...")
                            .desired_width(ui.available_width() - 40.0),
                    );

                    if ui
                        .add_sized([28.0, 24.0], egui::Button::new("+"))
                        .on_hover_text("Add new media")
                        .clicked()
                    {
                        self.open_add_dialog();
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
            }

            match self.current_view {
                View::Explore => {
                    ui.heading("Explore");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, None);
                }
                View::Movies => {
                    ui.heading("Movies");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::Movie));
                }
                View::Tv => {
                    ui.heading("TV");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::Tv));
                }
                View::Anime => {
                    ui.heading("Anime");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::Anime));
                }
                View::Manga => {
                    ui.heading("Manga");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::Manga));
                }
                View::VideoGames => {
                    ui.heading("Video Games");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::VideoGame));
                }
                View::Settings => {
                    ui.heading("Settings");
                    ui.label("Settings will go here later.");
                }
            }
        });

        // Modal dialog (drawn on top)
        if self.dialog_open {
            self.show_dialog(ui);
        }
    }
}

impl MediaTrackerApp {
    fn open_add_dialog(&mut self) {
        self.editing_index = None;
        self.form_title.clear();
        self.form_status = Status::Watching;
        self.form_category =
            MediaType::from_view(self.current_view).unwrap_or(MediaType::Anime);
        self.form_rating = 0;
        self.form_notes.clear();
        self.dialog_open = true;
    }

    fn open_edit_dialog(&mut self, index: usize) {
        if let Some(entry) = self.entries.get(index) {
            self.editing_index = Some(index);
            self.form_title = entry.title.clone();
            self.form_status = entry.status;
            self.form_category = entry.media_type;
            self.form_rating = entry.rating;
            self.form_notes = entry.notes.clone();
            self.dialog_open = true;
        }
    }

    fn close_dialog(&mut self) {
        self.dialog_open = false;
        self.editing_index = None;
    }

    fn submit_dialog(&mut self) {
        let title = self.form_title.trim().to_string();
        if title.is_empty() {
            return;
        }

        let entry = MediaEntry {
            title,
            media_type: self.form_category,
            status: self.form_status,
            rating: self.form_rating,
            notes: self.form_notes.trim().to_string(),
        };

        if let Some(index) = self.editing_index {
            if let Some(existing) = self.entries.get_mut(index) {
                *existing = entry;
            }
        } else {
            self.entries.push(entry);
        }

        self.close_dialog();
    }

    fn show_dialog(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();

        // Dimmed background overlay
        egui::Area::new(egui::Id::unique("dialog_dim"))
            .order(Order::Foreground)
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(&ctx, |ui| {
                let screen = ctx.viewport_rect();
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(160));
                // Capture clicks so they don't go through
                let response = ui.allocate_rect(screen, Sense::click());
                if response.clicked() {
                    // Click outside closes — optional; leave open for now
                }
            });

        let is_edit = self.editing_index.is_some();
        let title = if is_edit {
            "Edit media"
        } else {
            "Add new media"
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(Order::Foreground)
            .show(&ctx, |ui| {
                ui.set_min_width(360.0);
                ui.add_space(4.0);

                // Title
                ui.label("Title");
                ui.add(
                    egui::TextEdit::singleline(&mut self.form_title)
                        .desired_width(f32::INFINITY)
                        .hint_text("Enter title..."),
                );
                ui.add_space(8.0);

                // Status dropdown
                ui.label("Status");
                egui::ComboBox::from_id_salt("form_status")
                    .selected_text(self.form_status.as_str())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for status in Status::all() {
                            ui.selectable_value(
                                &mut self.form_status,
                                status,
                                status.as_str(),
                            );
                        }
                    });
                ui.add_space(8.0);

                // Category dropdown
                ui.label("Category");
                egui::ComboBox::from_id_salt("form_category")
                    .selected_text(self.form_category.as_str())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for media_type in MediaType::all() {
                            ui.selectable_value(
                                &mut self.form_category,
                                media_type,
                                media_type.as_str(),
                            );
                        }
                    });
                ui.add_space(8.0);

                // Rating
                ui.label("Rating (0–10)");
                ui.add(egui::Slider::new(&mut self.form_rating, 0..=10));
                ui.add_space(8.0);

                // Notes
                ui.label("Notes");
                ui.add(
                    egui::TextEdit::multiline(&mut self.form_notes)
                        .desired_width(f32::INFINITY)
                        .desired_rows(3)
                        .hint_text("Optional notes..."),
                );
                ui.add_space(16.0);

                // Buttons centered at bottom
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.horizontal(|ui| {
                        let add_label = if is_edit { "Save" } else { "Add" };
                        if ui.button(add_label).clicked() {
                            self.submit_dialog();
                        }
                        if ui.button("Cancel").clicked() {
                            self.close_dialog();
                        }
                    });
                });
                ui.add_space(4.0);
            });
    }

    /// Show entries, optionally filtered by category. Applies search query.
    fn show_entry_list(&mut self, ui: &mut egui::Ui, filter_type: Option<MediaType>) {
        let query = self.search_query.to_lowercase();

        // Collect matching indices so we can edit/delete safely
        let indices: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| filter_type.is_none_or(|t| e.media_type == t))
            .filter(|(_, e)| {
                query.is_empty()
                    || e.title.to_lowercase().contains(&query)
                    || e.notes.to_lowercase().contains(&query)
                    || e.status.as_str().to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();

        ui.label(format!("{} item(s)", indices.len()));
        ui.add_space(8.0);

        // Track delete request outside the loop
        let mut to_delete: Option<usize> = None;
        let mut to_edit: Option<usize> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if indices.is_empty() {
                ui.weak("No media yet. Click + to add something.");
                return;
            }

            for &index in &indices {
                let entry = &self.entries[index];
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&entry.title);
                                ui.label(format!("[{}]", entry.media_type.as_str()));
                            });
                            ui.horizontal(|ui| {
                                ui.label(entry.status.as_str());
                                if entry.rating > 0 {
                                    ui.label(format!("· ★ {}", entry.rating));
                                }
                            });
                            if !entry.notes.is_empty() {
                                ui.weak(&entry.notes);
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                            if ui.small_button("Delete").clicked() {
                                to_delete = Some(index);
                            }
                            if ui.small_button("Edit").clicked() {
                                to_edit = Some(index);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });

        if let Some(index) = to_delete {
            self.entries.remove(index);
        }
        if let Some(index) = to_edit {
            self.open_edit_dialog(index);
        }
    }
}
