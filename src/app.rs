//! Main application state and UI layout.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, Order, Sense};

use crate::models::{EpisodeProgress, MediaEntry, MediaType, Status, View};
use crate::{storage, ui};

/// Upper limits for the season/episode inputs in the dialog.
const MAX_SEASONS: u32 = 99;
const MAX_EPISODES: u32 = 9999;
/// Episode count given to a newly added season when there is nothing to copy.
const DEFAULT_EPISODES: u32 = 12;

/// Page background: a bit darker than the navigation panel, which keeps the
/// theme's regular `panel_fill`. Works for both dark and light themes.
fn page_background(visuals: &egui::Visuals) -> Color32 {
    let factor = if visuals.dark_mode { 0.6 } else { 0.92 };
    let base = visuals.panel_fill;
    let darken = |channel: u8| (channel as f32 * factor).round() as u8;
    Color32::from_rgb(darken(base.r()), darken(base.g()), darken(base.b()))
}

/// Adds the comma-separated tags in `input` to `tags`. Blank entries and
/// duplicates (ignoring case) are skipped, and a leading `#` is dropped.
fn add_tags(tags: &mut Vec<String>, input: &str) {
    for part in input.split(',') {
        let tag = part.trim().trim_start_matches('#').trim();
        if tag.is_empty() {
            continue;
        }
        let lower = tag.to_lowercase();
        if !tags.iter().any(|existing| existing.to_lowercase() == lower) {
            tags.push(tag.to_string());
        }
    }
}

pub struct MediaTrackerApp {
    pub current_view: View,
    pub entries: Vec<MediaEntry>,
    pub search_query: String,

    // Persistence
    data_path: PathBuf,
    saving_enabled: bool,
    /// Problem found while loading (dismissable).
    load_warning: Option<String>,
    /// Most recent failed save; cleared by the next successful save.
    save_error: Option<String>,

    // Add / Edit dialog
    dialog_open: bool,
    editing_index: Option<usize>,
    form_title: String,
    form_status: Status,
    form_category: MediaType,
    form_rating: u8,
    form_notes: String,
    form_tags: Vec<String>,
    form_tag_input: String,
    form_nsfw: bool,
    /// Episodes in each season, one item per season (TV / Anime only).
    form_seasons: Vec<u32>,
    /// Progress of the entry being edited. It is changed from the list, not
    /// the dialog, and only carried along so editing doesn't reset it.
    form_progress: EpisodeProgress,

    /// Progress was changed in the list and still has to be written to disk.
    progress_dirty: bool,
}

/// Id of the dimmed backdrop drawn behind the add/edit dialog.
fn backdrop_id() -> egui::Id {
    egui::Id::unique("dialog_dim")
}

/// Season picker, episode picker and progress bar for one entry in the list.
/// Returns the new progress if the user changed it this frame.
fn show_progress(
    ui: &mut egui::Ui,
    index: usize,
    entry: &MediaEntry,
) -> Option<EpisodeProgress> {
    let seasons = entry.season_episodes.len() as u32;
    let mut progress = entry.progress;

    ui.horizontal(|ui| {
        ui.label("Watched up to:");

        if seasons > 1 {
            let shown = progress.season.clamp(1, seasons);
            egui::ComboBox::from_id_salt(("progress_season", index))
                .selected_text(format!("Season {shown}"))
                .show_ui(ui, |ui| {
                    for season in 1..=seasons {
                        let clicked = ui
                            .selectable_label(season == shown, format!("Season {season}"))
                            .clicked();
                        if clicked && season != shown {
                            // Moving to another season starts it from scratch.
                            progress = EpisodeProgress { season, episode: 0 };
                        }
                    }
                });
        }

        let season = progress.season.clamp(1, seasons);
        let in_season = entry.season_episodes[season as usize - 1];
        let mut episode = progress.episode.min(in_season);
        let changed = ui
            .add(
                egui::DragValue::new(&mut episode)
                    .range(0..=in_season)
                    .prefix("Episode ")
                    .suffix(format!(" / {in_season}")),
            )
            .changed();
        if changed {
            progress = EpisodeProgress { season, episode };
        }

        let total = entry.total_episodes();
        let watched = entry.episodes_watched_at(progress);
        ui.add(
            egui::ProgressBar::new(watched as f32 / total as f32)
                .desired_width(150.0)
                .text(format!("{watched} / {total} episodes")),
        );
    });

    (progress != entry.progress).then_some(progress)
}

impl MediaTrackerApp {
    /// Creates the app, loading any previously saved entries from disk.
    pub fn new() -> Self {
        Self::with_data_path(storage::default_path())
    }

    fn with_data_path(data_path: PathBuf) -> Self {
        let loaded = storage::load(&data_path);

        Self {
            current_view: View::Browse,
            entries: loaded.entries,
            search_query: String::new(),
            data_path,
            saving_enabled: loaded.saving_enabled,
            load_warning: loaded.warning,
            save_error: None,
            dialog_open: false,
            editing_index: None,
            form_title: String::new(),
            form_status: Status::Watching,
            form_category: MediaType::Anime,
            form_rating: 0,
            form_notes: String::new(),
            form_tags: Vec::new(),
            form_tag_input: String::new(),
            form_nsfw: false,
            form_seasons: Vec::new(),
            form_progress: EpisodeProgress::default(),
            progress_dirty: false,
        }
    }
}

impl eframe::App for MediaTrackerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Left navigation
        ui::show_nav(ui, &mut self.current_view, &self.entries);

        // Main content
        let page_frame =
            egui::Frame::central_panel(ui.style()).fill(page_background(ui.visuals()));
        egui::CentralPanel::default().frame(page_frame).show(ui, |ui| {
            self.show_notices(ui);

            // Search bar + Add button (Browse + category pages only)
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
                View::Browse => {
                    ui.heading("Browse");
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
                View::Books => {
                    ui.heading("Books");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::Book));
                }
                View::Comics => {
                    ui.heading("Comics");
                    ui.add_space(8.0);
                    self.show_entry_list(ui, Some(MediaType::Comic));
                }
                View::Settings => {
                    ui.heading("Settings");
                    ui.add_space(8.0);
                    ui.label("Your entries are saved automatically to:");
                    ui.monospace(self.data_path.display().to_string());
                    ui.add_space(8.0);
                    ui.weak("More settings will go here later.");
                }
            }
        });

        // Modal dialog (drawn on top)
        if self.dialog_open {
            self.show_dialog(ui);
        }

        // Progress is changed by dragging, so wait until the mouse is released
        // instead of writing the file on every frame of the drag.
        if self.progress_dirty && !ui.input(|i| i.pointer.any_down()) {
            self.progress_dirty = false;
            self.save();
        }
    }
}

impl MediaTrackerApp {
    /// Writes all entries to disk. Called after every change to `entries`.
    fn save(&mut self) {
        if !self.saving_enabled {
            return;
        }
        match storage::save(&self.data_path, &self.entries) {
            Ok(()) => self.save_error = None,
            Err(e) => {
                self.save_error = Some(format!(
                    "Could not save to {}: {e}",
                    self.data_path.display()
                ));
            }
        }
    }

    /// Banner for load problems and failed saves.
    fn show_notices(&mut self, ui: &mut egui::Ui) {
        let mut dismiss_warning = false;

        if let Some(warning) = &self.load_warning {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::YELLOW, format!("⚠ {warning}"));
                if ui.small_button("Dismiss").clicked() {
                    dismiss_warning = true;
                }
            });
            ui.add_space(6.0);
        }
        if let Some(error) = &self.save_error {
            ui.colored_label(Color32::LIGHT_RED, format!("⚠ {error}"));
            ui.add_space(6.0);
        }

        if dismiss_warning {
            self.load_warning = None;
        }
    }

    fn open_add_dialog(&mut self) {
        self.editing_index = None;
        self.form_title.clear();
        self.form_status = Status::Watching;
        self.form_category =
            MediaType::from_view(self.current_view).unwrap_or(MediaType::Anime);
        self.form_rating = 0;
        self.form_notes.clear();
        self.form_tags.clear();
        self.form_tag_input.clear();
        self.form_nsfw = false;
        self.form_seasons.clear();
        self.form_progress = EpisodeProgress::default();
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
            self.form_tags = entry.tags.clone();
            self.form_tag_input.clear();
            self.form_nsfw = entry.nsfw;
            self.form_seasons = entry.season_episodes.clone();
            self.form_progress = entry.progress;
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

        // Text still sitting in the tag box counts as a tag, so it isn't lost.
        add_tags(&mut self.form_tags, &self.form_tag_input);
        self.form_tag_input.clear();

        let has_episodes = self.form_category.has_episodes();
        let mut entry = MediaEntry {
            title,
            media_type: self.form_category,
            status: self.form_status,
            // A rating only exists once the entry is completed.
            rating: if self.form_status == Status::Completed {
                self.form_rating
            } else {
                0
            },
            notes: self.form_notes.trim().to_string(),
            tags: self.form_tags.clone(),
            nsfw: self.form_nsfw,
            // Seasons and episodes only apply to TV and Anime.
            season_episodes: if has_episodes {
                self.form_seasons.clone()
            } else {
                Vec::new()
            },
            progress: if has_episodes {
                self.form_progress
            } else {
                EpisodeProgress::default()
            },
        };
        entry.clamp_progress();

        if let Some(index) = self.editing_index {
            if let Some(existing) = self.entries.get_mut(index) {
                *existing = entry;
            }
        } else {
            self.entries.push(entry);
        }

        self.save();
        self.close_dialog();
    }

    /// Tag input for the dialog: type a tag and press Enter (or type a comma)
    /// to add it; click a tag chip to remove it.
    fn show_tag_editor(&mut self, ui: &mut egui::Ui) {
        ui.label("Tags");

        let response = ui.add(
            egui::TextEdit::singleline(&mut self.form_tag_input)
                .desired_width(f32::INFINITY)
                .hint_text("Type a tag and press Enter..."),
        );
        let enter_pressed =
            response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter_pressed || self.form_tag_input.contains(',') {
            add_tags(&mut self.form_tags, &self.form_tag_input);
            self.form_tag_input.clear();
            if enter_pressed {
                // Keep typing: Enter takes focus away from the box by default.
                response.request_focus();
            }
        }

        let mut remove: Option<usize> = None;
        if !self.form_tags.is_empty() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (index, tag) in self.form_tags.iter().enumerate() {
                    if ui
                        .small_button(format!("{tag} ×"))
                        .on_hover_text("Remove tag")
                        .clicked()
                    {
                        remove = Some(index);
                    }
                }
            });
        }
        if let Some(index) = remove {
            self.form_tags.remove(index);
        }
    }

    /// Number of seasons plus the episode count of each one, for TV and Anime.
    fn show_season_editor(&mut self, ui: &mut egui::Ui) {
        ui.label("Seasons");
        let mut seasons = self.form_seasons.len() as u32;
        if ui
            .add(egui::DragValue::new(&mut seasons).range(0..=MAX_SEASONS))
            .changed()
        {
            // New seasons start with the same length as the last one.
            let fill = self.form_seasons.last().copied().unwrap_or(DEFAULT_EPISODES);
            self.form_seasons.resize(seasons as usize, fill);
        }

        if !self.form_seasons.is_empty() {
            ui.add_space(4.0);
            ui.label("Episodes per season");
            ui.horizontal_wrapped(|ui| {
                for (index, episodes) in self.form_seasons.iter_mut().enumerate() {
                    ui.label(format!("S{}", index + 1));
                    ui.add(egui::DragValue::new(episodes).range(1..=MAX_EPISODES));
                    ui.add_space(6.0);
                }
            });
        }
    }

    fn show_dialog(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();

        // Dimmed background overlay. It must sit in a lower layer than the
        // dialog window: egui raises whatever area is clicked to the top of its
        // layer, so clicking the backdrop used to pull it over the window.
        egui::Area::new(backdrop_id())
            .order(Order::Middle)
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

                // Seasons and episodes (TV and Anime only)
                if self.form_category.has_episodes() {
                    self.show_season_editor(ui);
                    ui.add_space(8.0);
                }

                // Rating (only once the entry is completed)
                if self.form_status == Status::Completed {
                    ui.label("Rating (0–10)");
                    ui.add(egui::Slider::new(&mut self.form_rating, 0..=10));
                    ui.add_space(8.0);
                }

                // Tags
                self.show_tag_editor(ui);
                ui.add_space(8.0);

                // NSFW
                ui.toggle_value(&mut self.form_nsfw, "NSFW")
                    .on_hover_text("Mark this entry as NSFW");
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
                    || e.tags.iter().any(|t| t.to_lowercase().contains(&query))
                    || e.status.as_str().to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();

        ui.label(format!("{} item(s)", indices.len()));
        ui.add_space(8.0);

        // Track delete request outside the loop
        let mut to_delete: Option<usize> = None;
        let mut to_edit: Option<usize> = None;
        let mut progress_change: Option<(usize, EpisodeProgress)> = None;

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
                                if entry.nsfw {
                                    ui.label(
                                        egui::RichText::new("NSFW")
                                            .small()
                                            .strong()
                                            .color(Color32::LIGHT_RED),
                                    );
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(entry.status.as_str());
                                if entry.status == Status::Completed && entry.rating > 0 {
                                    ui.label(format!("· ★ {}", entry.rating));
                                }
                            });
                            if entry.has_episode_tracking() {
                                if let Some(progress) = show_progress(ui, index, entry) {
                                    progress_change = Some((index, progress));
                                }
                            }
                            if !entry.tags.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for tag in &entry.tags {
                                        ui.weak(format!("#{tag}"));
                                    }
                                });
                            }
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

        // Apply before deleting, so the index still points at the right entry.
        if let Some((index, progress)) = progress_change
            && let Some(entry) = self.entries.get_mut(index)
        {
            entry.progress = progress;
            self.progress_dirty = true;
        }
        if let Some(index) = to_delete {
            self.entries.remove(index);
            self.save();
        }
        if let Some(index) = to_edit {
            self.open_edit_dialog(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_tags_trims_splits_and_ignores_hash() {
        let mut tags = Vec::new();
        add_tags(&mut tags, "  action ,#Comedy,, slice of life ");
        assert_eq!(tags, vec!["action", "Comedy", "slice of life"]);
    }

    #[test]
    fn add_tags_skips_duplicates_ignoring_case() {
        let mut tags = vec!["Action".to_string()];
        add_tags(&mut tags, "action, ACTION, drama");
        assert_eq!(tags, vec!["Action", "drama"]);
    }

    #[test]
    fn add_tags_ignores_blank_input() {
        let mut tags = Vec::new();
        add_tags(&mut tags, "   ,  , #");
        assert!(tags.is_empty());
    }

    /// An app that never touches the user's real save file.
    fn test_app(name: &str) -> MediaTrackerApp {
        let path = std::env::temp_dir()
            .join(format!("media-tracker-app-test-{}-{name}", std::process::id()))
            .join("entries.json");
        let mut app = MediaTrackerApp::with_data_path(path);
        app.saving_enabled = false;
        app
    }

    /// Opens the add dialog and fills it in like a user would.
    fn fill_form(app: &mut MediaTrackerApp, category: MediaType, status: Status) {
        app.open_add_dialog();
        app.form_title = "Some Show".into();
        app.form_category = category;
        app.form_status = status;
        app.form_rating = 8;
        app.form_seasons = vec![12, 10];
        app.form_progress = EpisodeProgress {
            season: 2,
            episode: 4,
        };
    }

    #[test]
    fn rating_is_only_kept_for_completed_entries() {
        let mut app = test_app("rating");
        fill_form(&mut app, MediaType::Movie, Status::Watching);
        app.submit_dialog();
        fill_form(&mut app, MediaType::Movie, Status::Completed);
        app.submit_dialog();

        assert_eq!(app.entries[0].rating, 0, "rating must be dropped");
        assert_eq!(app.entries[1].rating, 8);
    }

    #[test]
    fn seasons_and_progress_are_only_kept_for_tv_and_anime() {
        let mut app = test_app("episodes");
        fill_form(&mut app, MediaType::Movie, Status::Watching);
        app.submit_dialog();
        fill_form(&mut app, MediaType::Anime, Status::Watching);
        app.submit_dialog();

        assert!(app.entries[0].season_episodes.is_empty());
        assert!(app.entries[0].progress == EpisodeProgress::default());
        assert_eq!(app.entries[1].season_episodes, vec![12, 10]);
        assert!(
            app.entries[1].progress
                == EpisodeProgress {
                    season: 2,
                    episode: 4
                }
        );
    }

    #[test]
    fn editing_keeps_progress_and_clamps_it_to_fewer_seasons() {
        let mut app = test_app("edit-progress");
        fill_form(&mut app, MediaType::Tv, Status::Watching);
        app.submit_dialog();

        // Editing without touching the seasons leaves the progress alone.
        app.open_edit_dialog(0);
        app.submit_dialog();
        assert!(
            app.entries[0].progress
                == EpisodeProgress {
                    season: 2,
                    episode: 4
                }
        );

        // Dropping to a single 3-episode season pulls the progress back.
        app.open_edit_dialog(0);
        app.form_seasons = vec![3];
        app.submit_dialog();
        assert!(
            app.entries[0].progress
                == EpisodeProgress {
                    season: 1,
                    episode: 3
                }
        );
    }

    #[test]
    fn clicking_the_backdrop_does_not_cover_the_dialog() {
        let ctx = egui::Context::default();
        let mut app = test_app("backdrop");
        app.open_add_dialog();

        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let dialog_center = screen.center();
        let outside_dialog = egui::pos2(20.0, 20.0);

        let mut run_frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.show_dialog(ui));
            // No renderer here, so there is nothing to upload the textures to.
            output.textures_delta.clear();
        };
        let button = |pressed| egui::Event::PointerButton {
            pos: outside_dialog,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };

        // Let the dialog open and settle, then click outside of it.
        run_frame(vec![]);
        run_frame(vec![]);
        run_frame(vec![egui::Event::PointerMoved(outside_dialog)]);
        run_frame(vec![button(true)]);
        run_frame(vec![button(false)]);
        run_frame(vec![]);
        run_frame(vec![]);

        let on_dialog = ctx
            .layer_id_at(dialog_center)
            .expect("something should be at the center of the screen");
        assert_ne!(
            on_dialog.id,
            backdrop_id(),
            "the dimmed backdrop must not end up on top of the dialog window"
        );

        // The backdrop still blocks the page behind it (the dialog is modal).
        let on_backdrop = ctx
            .layer_id_at(outside_dialog)
            .expect("something should be under the pointer");
        assert_eq!(on_backdrop.id, backdrop_id());

        assert!(app.dialog_open, "clicking the backdrop leaves the dialog open");
    }

    #[test]
    fn page_background_is_darker_than_panel() {
        for visuals in [egui::Visuals::dark(), egui::Visuals::light()] {
            let panel = visuals.panel_fill;
            let page = page_background(&visuals);
            assert!(page.r() < panel.r() && page.g() < panel.g() && page.b() < panel.b());
            assert_eq!(page.a(), 255, "page background must stay opaque");
        }
    }
}
