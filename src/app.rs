//! Main application state and UI layout.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, Order, Sense};

use crate::background::{self, BackgroundCache, Fader, Layer, Lookup, Wanted};
use crate::game_info::{self, GameInfo};
use crate::i18n::{self, t, ProgressKind, Text};
use crate::models::{
    CardStyle, ChapterProgress, EpisodeProgress, Language, MediaEntry, MediaType, Settings, Status,
    Theme, ThemeChoice, View,
};
use crate::themes::{self, ThemeLibrary};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, page_background};
use crate::{storage, ui};

/// Upper limits for the season/episode (volume/chapter) inputs in the dialog.
const MAX_UNITS: u32 = 99;
const MAX_ITEMS: u32 = 9999;
/// Episode/chapter count given to a newly added season/volume when there is
/// nothing to copy.
const DEFAULT_ITEMS: u32 = 12;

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

    // Settings
    settings: Settings,
    settings_path: PathBuf,
    settings_saving_enabled: bool,
    /// Settings changed and still have to be written to disk.
    settings_dirty: bool,
    /// The theme has to be (re-)applied to egui.
    theme_dirty: bool,
    /// Custom themes from the themes folder.
    themes: ThemeLibrary,
    /// The window had the keyboard focus in the last frame. Coming back to it
    /// re-reads the themes folder, so a theme edited in another app shows up.
    window_focused: bool,
    /// The themes folder was read since the Settings page was opened.
    themes_checked_on_settings: bool,
    /// Background images of the active theme, loaded on demand.
    backgrounds: BackgroundCache,
    /// Fades between background pictures when the page or the theme changes.
    fader: Fader,
    /// The pictures of every page of the active theme were queued for loading.
    prefetched: bool,
    /// The theme that is on screen now, as colors (partway while a theme changes
    /// into another). `None` until the first theme was applied.
    shown_theme: Option<Theme>,
    /// A theme changing into another, if one is.
    theme_transition: Option<theme::Transition>,
    /// The user is typing in a settings text box.
    settings_text_focus: bool,
    /// Last failure to open an entry's file (dismissable).
    open_error: Option<String>,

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
    /// Chapters in each volume, one item per volume (Manga / Book / Comic only).
    form_volumes: Vec<u32>,
    /// Like `form_progress`, for chapters.
    form_chapter_progress: ChapterProgress,
    /// Linked file as stored in the entry; empty means none.
    form_file: String,
    /// Store / listing URL for video games; empty means none.
    form_game_url: String,
    /// Last error while fetching game data from a URL (dismissable).
    form_fetch_error: Option<String>,
    /// Result of the background "Fetch data" request, while one is running.
    form_fetch_rx: Option<std::sync::mpsc::Receiver<Result<GameInfo, String>>>,

    /// Progress was changed in the list and still has to be written to disk.
    progress_dirty: bool,
}

/// Height shared by the search box and the add button, so they line up.
const SEARCH_ROW_HEIGHT: f32 = 28.0;

/// The width of the Add/Save and Cancel buttons in the dialog, and the gap
/// between them.
const DIALOG_BUTTON_WIDTH: f32 = 100.0;
const DIALOG_BUTTON_GAP: f32 = 12.0;
const DIALOG_BUTTONS_WIDTH: f32 = 2.0 * DIALOG_BUTTON_WIDTH + DIALOG_BUTTON_GAP;

/// How tall the scrolling part of the dialog may be in a window `screen_height`
/// tall: what is left after the title bar, the buttons and some air around.
fn dialog_form_max_height(screen_height: f32) -> f32 {
    (screen_height - 170.0).max(160.0)
}
const ADD_BUTTON_WIDTH: f32 = 28.0;

/// The search box with the "+" (add) button next to it, both exactly
/// `SEARCH_ROW_HEIGHT` tall. Returns the responses of the search box and the
/// add button.
fn search_row(
    ui: &mut egui::Ui,
    query: &mut String,
    hint: &str,
    add_tooltip: &str,
) -> (egui::Response, egui::Response) {
    let (_, search, add) = search_row_parts(ui, query, hint, add_tooltip);
    (search, add)
}

/// [`search_row`], also returning the response of the magnifier icon in front
/// of the search box: `(icon, search box, add button)`.
fn search_row_parts(
    ui: &mut egui::Ui,
    query: &mut String,
    hint: &str,
    add_tooltip: &str,
) -> (egui::Response, egui::Response, egui::Response) {
    ui.horizontal(|ui| {
        // A row is only as tall as an ordinary line until something taller is
        // added. Without this the icon would be centered in that short line,
        // a few points above the middle of the search box.
        ui.set_min_height(SEARCH_ROW_HEIGHT);
        let icon = ui.label(icons::rich(Icon::Search, 16.0).weak());
        let width =
            (ui.available_width() - ADD_BUTTON_WIDTH - ui.spacing().item_spacing.x).max(60.0);
        let search = ui.add(
            egui::TextEdit::singleline(query)
                .hint_text(hint)
                .desired_width(width)
                .min_size(egui::vec2(0.0, SEARCH_ROW_HEIGHT))
                .align(egui::Align2::LEFT_CENTER),
        );
        // Glossy themes get a gradient button that matches the navigation bar.
        let add = if theme::gloss(ui.ctx()).is_some() {
            ui::accent_icon_button(
                ui,
                egui::vec2(ADD_BUTTON_WIDTH, SEARCH_ROW_HEIGHT),
                Icon::Plus,
                16.0,
            )
        } else {
            ui.add_sized(
                [ADD_BUTTON_WIDTH, SEARCH_ROW_HEIGHT],
                egui::Button::new(icons::rich(Icon::Plus, 16.0)),
            )
        }
        .on_hover_text(add_tooltip);
        (icon, search, add)
    })
    .inner
}

/// Id of the dimmed backdrop drawn behind the add/edit dialog.
fn backdrop_id() -> egui::Id {
    egui::Id::unique("dialog_dim")
}

/// Unit picker (season / volume), item picker (episode / chapter) and progress
/// bar for one entry in the list. `layout` holds the number of items in each
/// unit and `done_at` counts the finished items for a position. Returns the new
/// `(unit, item)` position if the user changed it this frame.
fn show_progress(
    ui: &mut egui::Ui,
    id: (&'static str, usize),
    lang: Language,
    kind: ProgressKind,
    layout: &[u32],
    position: (u32, u32),
    done_at: impl Fn(u32, u32) -> u32,
) -> Option<(u32, u32)> {
    let units = layout.len() as u32;
    let mut current = position;

    ui.horizontal(|ui| {
        ui.label(i18n::progress_heading(lang, kind));

        if units > 1 {
            let shown = current.0.clamp(1, units);
            theme::dropdown(ui, |ui| {
                egui::ComboBox::from_id_salt(id)
                    .selected_text(format!("{} {shown}", i18n::unit_name(lang, kind)))
                    .show_ui(ui, |ui| {
                        for unit in 1..=units {
                            let clicked = ui
                                .selectable_label(
                                    unit == shown,
                                    format!("{} {unit}", i18n::unit_name(lang, kind)),
                                )
                                .clicked();
                            if clicked && unit != shown {
                                // Moving to another unit starts it from scratch.
                                current = (unit, 0);
                            }
                        }
                    });
            });
        }

        let unit = current.0.clamp(1, units);
        let in_unit = layout[unit as usize - 1];
        let mut item = current.1.min(in_unit);
        let changed = ui
            .add(
                egui::DragValue::new(&mut item)
                    .range(0..=in_unit)
                    .prefix(format!("{} ", i18n::item_name(lang, kind)))
                    .suffix(format!(" / {in_unit}")),
            )
            .changed();
        if changed {
            current = (unit, item);
        }

        let total: u32 = layout.iter().sum();
        let done = done_at(current.0, current.1);
        ui.add(
            egui::ProgressBar::new(done as f32 / total as f32)
                .desired_width(150.0)
                .text(i18n::progress_total(lang, kind, done, total)),
        );
    });

    (current != position).then_some(current)
}

/// Number of seasons / volumes plus the episode / chapter count of each one.
fn show_layout_editor(
    ui: &mut egui::Ui,
    lang: Language,
    kind: ProgressKind,
    layout: &mut Vec<u32>,
) {
    icons::label(ui, Icon::Layers, i18n::layout_heading(lang, kind));
    let mut units = layout.len() as u32;
    if ui
        .add(egui::DragValue::new(&mut units).range(0..=MAX_UNITS))
        .changed()
    {
        // New units start with the same length as the last one.
        let fill = layout.last().copied().unwrap_or(DEFAULT_ITEMS);
        layout.resize(units as usize, fill);
    }

    if !layout.is_empty() {
        ui.add_space(4.0);
        ui.label(i18n::layout_items_heading(lang, kind));
        ui.horizontal_wrapped(|ui| {
            for (index, items) in layout.iter_mut().enumerate() {
                ui.label(i18n::unit_short(lang, kind, index + 1));
                ui.add(egui::DragValue::new(items).range(1..=MAX_ITEMS));
                ui.add_space(6.0);
            }
        });
    }
}

impl MediaTrackerApp {
    /// Creates the app, loading any previously saved entries and settings.
    pub fn new() -> Self {
        Self::with_data_path(storage::default_path())
    }

    fn with_data_path(data_path: PathBuf) -> Self {
        let loaded = storage::load(&data_path);
        let settings_path = storage::settings_path_for(&data_path);
        let loaded_settings = storage::load_settings(&settings_path);

        let mut settings = loaded_settings.settings;

        // Themes: create the folder on first start and convert the theme of an
        // old settings file into the new form.
        let themes_dir = themes::dir_for(&settings_path);
        let mut theme_warnings = Vec::new();
        if let Err(e) = themes::ensure_defaults(&themes_dir) {
            theme_warnings.push(format!(
                "Could not create the themes folder {}: {e}.",
                themes_dir.display()
            ));
        }
        let had_old_theme = settings.legacy_theme_preset.is_some();
        if let Some((id, name, theme)) = settings.migrate_legacy_theme() {
            if let Err(e) = themes::write_new(&themes_dir, &id, &name, &theme) {
                theme_warnings.push(format!("Could not save your old custom theme: {e}."));
                settings.theme = Default::default();
            }
        }

        let load_warning = [loaded.warning, loaded_settings.warning]
            .into_iter()
            .flatten()
            .chain(theme_warnings)
            .reduce(|all, next| format!("{all} {next}"));

        Self {
            current_view: View::Browse,
            entries: loaded.entries,
            search_query: String::new(),
            data_path,
            saving_enabled: loaded.saving_enabled,
            load_warning,
            save_error: None,
            settings,
            settings_path,
            settings_saving_enabled: loaded_settings.saving_enabled,
            // Old theme fields are dropped from the file on the next save.
            settings_dirty: had_old_theme,
            theme_dirty: true,
            themes: ThemeLibrary::load(&themes_dir),
            window_focused: true,
            themes_checked_on_settings: false,
            backgrounds: BackgroundCache::default(),
            fader: Fader::default(),
            prefetched: false,
            shown_theme: None,
            theme_transition: None,
            settings_text_focus: false,
            open_error: None,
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
            form_volumes: Vec::new(),
            form_chapter_progress: ChapterProgress::default(),
            form_file: String::new(),
            form_game_url: String::new(),
            form_fetch_error: None,
            form_fetch_rx: None,
            progress_dirty: false,
        }
    }
}

impl eframe::App for MediaTrackerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Coming back from another app: pick up edited or new theme files.
        let focused = ui.ctx().input(|i| i.focused);
        if focused && !self.window_focused {
            self.reload_themes();
        }
        self.window_focused = focused;
        if self.current_view != View::Settings {
            self.themes_checked_on_settings = false;
        }

        let now = ui.ctx().input(|i| i.time);
        self.update_theme(ui.ctx(), now);
        let lang = self.settings.language;

        // Left navigation
        ui::show_nav(ui, &mut self.current_view, &self.entries, lang);

        // Main content
        let page_color = |rgb: [u8; 3]| Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let background = match (
            &self.theme_transition,
            self.shown_theme,
            self.active_theme(),
        ) {
            // While a theme changes into another, the page color changes too.
            (Some(_), Some(shown), _) => page_color(shown.page),
            (_, _, Some(theme)) => page_color(theme.page),
            _ => page_background(ui.visuals()),
        };
        // A theme's background image goes behind the pages only. It is laid out
        // over the whole window and cut to the page area, so it continues
        // behind the navigation bar, which is drawn first and stays plain.
        let page_rect = ui.available_rect_before_wrap();
        let wanted = self.wanted_background(ui.ctx());
        self.fader.update(now, wanted);
        let layers = self.fader.layers(now);
        if !layers.is_empty() {
            let window = ui.ctx().content_rect();
            ui.painter().rect_filled(page_rect, 0.0, background);
            for (layer, alpha) in layers {
                background::paint(ui.painter(), page_rect, window, layer, alpha);
            }
        }
        if self.fader.is_fading(now) {
            ui.ctx().request_repaint();
        }
        // With a picture the panel itself must not paint over it.
        let fill = if self.fader.layers(now).is_empty() {
            background
        } else {
            Color32::TRANSPARENT
        };
        let page_frame = egui::Frame::central_panel(ui.style()).fill(fill);
        egui::CentralPanel::default()
            .frame(page_frame)
            .show(ui, |ui| {
                self.show_notices(ui);

                // Search bar + Add button (Browse + category pages only)
                if self.current_view.shows_search() {
                    let (_, add) = search_row(
                        ui,
                        &mut self.search_query,
                        t(lang, Text::SearchHint),
                        t(lang, Text::AddTooltip),
                    );
                    if add.clicked() {
                        self.open_add_dialog();
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                }

                ui.heading(icons::with_text(
                    icons::view_icon(self.current_view),
                    i18n::view_label(lang, self.current_view),
                ));
                ui.add_space(8.0);
                match self.current_view {
                    View::Settings => self.show_settings_page(ui),
                    view => self.show_entry_list(ui, MediaType::from_view(view)),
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

        // Same for settings; also wait while a text box is being typed in.
        if self.settings_dirty && !self.settings_text_focus && !ui.input(|i| i.pointer.any_down()) {
            self.settings_dirty = false;
            self.save_settings();
        }
    }

    fn on_exit(&mut self) {
        // Don't lose a setting that was still being typed.
        if self.settings_dirty {
            self.settings_dirty = false;
            self.save_settings();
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

    /// Writes the settings to disk.
    fn save_settings(&mut self) {
        if !self.settings_saving_enabled {
            return;
        }
        match storage::save_settings(&self.settings_path, &self.settings) {
            Ok(()) => self.save_error = None,
            Err(e) => {
                self.save_error = Some(format!(
                    "Could not save settings to {}: {e}",
                    self.settings_path.display()
                ));
            }
        }
    }

    /// The colors to draw with, or `None` to follow the system theme.
    fn active_theme(&self) -> Option<Theme> {
        self.settings.active_theme(&self.themes.themes)
    }

    /// Puts the active theme on screen: at once the first time, then by
    /// changing smoothly from the theme that was shown. Call once per frame
    /// with the time in seconds.
    fn update_theme(&mut self, ctx: &egui::Context, now: f64) {
        if self.theme_dirty {
            self.theme_dirty = false;
            self.prefetched = false;
            let target = self.active_theme();
            let to = target.unwrap_or_else(|| theme::system_look(ctx));
            match self.shown_theme {
                Some(from) if from != to => {
                    self.theme_transition = Some(theme::Transition::new(from, target, to, now));
                }
                _ => {
                    // First theme, or nothing changes: no animation.
                    self.theme_transition = None;
                    theme::apply(ctx, target);
                    self.shown_theme = Some(to);
                }
            }
        }
        if let Some(transition) = self.theme_transition {
            self.shown_theme = Some(transition.apply(ctx, now));
            if transition.is_over(now) {
                self.theme_transition = None;
            } else {
                ctx.request_repaint();
            }
        }
    }

    /// What the current page should show behind it: its picture (once loaded),
    /// "keep what is there" while the picture loads, or nothing.
    fn wanted_background(&mut self, ctx: &egui::Context) -> Wanted {
        let ThemeChoice::File(id) = &self.settings.theme else {
            return Wanted::Nothing;
        };
        let Some(entry) = self.themes.get(id) else {
            return Wanted::Nothing;
        };

        // Fetch the pictures of the other pages ahead of time.
        if !self.prefetched {
            self.prefetched = true;
            let mut all: Vec<_> = themes::PAGE_KEYS
                .iter()
                .filter_map(|page| entry.backgrounds.for_page(page))
                .collect();
            // Cards that blur what is behind them need a blurrier copy as well.
            let card = entry.theme.card_style();
            if card.is_see_through() && card.blur > 0 {
                let frosted: Vec<_> = all.iter().map(|b| b.blurred_more(card.blur)).collect();
                all.extend(frosted);
            }
            self.backgrounds.prefetch(ctx, &all);
        }

        let Some(wanted) = entry
            .backgrounds
            .for_page(themes::page_key(self.current_view))
        else {
            return Wanted::Nothing;
        };
        match self.backgrounds.lookup(ctx, &wanted) {
            Lookup::Ready(texture) => Wanted::Image(Layer {
                texture,
                dim: wanted.dim,
            }),
            Lookup::Loading => Wanted::Loading,
            Lookup::Failed => Wanted::Nothing,
        }
    }

    /// The blurred picture to show through see-through cards on this page, once
    /// it is loaded. It uses the active theme's card blur, so only one blurred
    /// copy per picture is needed, however the colors are changing at the time.
    fn card_frost(&mut self, ctx: &egui::Context, style: &CardStyle) -> Option<ui::card::Frost> {
        if !style.is_see_through() {
            return None;
        }
        let ThemeChoice::File(id) = &self.settings.theme else {
            return None;
        };
        let entry = self.themes.get(id)?;
        let blur = entry.theme.card_style().blur;
        if blur == 0 {
            // Nothing extra to blur: the page's own picture shows through.
            return None;
        }
        let page = entry
            .backgrounds
            .for_page(themes::page_key(self.current_view))?;
        let now = ctx.input(|i| i.time);
        let (_, alpha) = *self.fader.layers(now).last()?;
        let Lookup::Ready(texture) = self.backgrounds.lookup(ctx, &page.blurred_more(blur)) else {
            return None;
        };
        Some(ui::card::Frost {
            texture: texture.id(),
            texture_size: texture.resolution_vec2(),
            window: ctx.content_rect(),
            dim: page.dim,
            alpha,
        })
    }

    /// Reads the themes folder again and re-applies the active theme if its
    /// colors changed (or its file appeared or vanished).
    fn reload_themes(&mut self) {
        let before = self.active_theme();
        self.themes = self.themes.reload();
        self.backgrounds.forget_failures();
        if self.active_theme() != before {
            self.theme_dirty = true;
        }
        // Pictures may have been added or changed.
        self.prefetched = false;
    }

    fn show_settings_page(&mut self, ui: &mut egui::Ui) {
        if !self.themes_checked_on_settings {
            self.themes_checked_on_settings = true;
            self.reload_themes();
        }
        let mut image_problems = self.themes.image_problems.clone();
        image_problems.extend(self.backgrounds.errors());
        let outcome = ui::show_settings(
            ui,
            &mut self.settings,
            &self.themes,
            &image_problems,
            &self.data_path,
            &self.settings_path,
        );
        self.settings_text_focus = outcome.editing_text;
        if outcome.reload_themes {
            self.reload_themes();
        }
        if let Some(error) = outcome.error {
            self.open_error = Some(error);
        }
        if outcome.changed {
            self.settings_dirty = true;
        }
        if outcome.theme_changed {
            self.theme_dirty = true;
        }
    }

    /// Banner for load problems, failed saves and files that won't open.
    fn show_notices(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language;
        let mut dismiss_warning = false;
        let mut dismiss_open_error = false;

        if let Some(warning) = &self.load_warning {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::YELLOW,
                    icons::with_text(Icon::TriangleAlert, warning),
                );
                if icons::small_button(ui, Icon::X, t(lang, Text::Dismiss)).clicked() {
                    dismiss_warning = true;
                }
            });
            ui.add_space(6.0);
        }
        if let Some(error) = &self.open_error {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    icons::with_text(Icon::TriangleAlert, error),
                );
                if icons::small_button(ui, Icon::X, t(lang, Text::Dismiss)).clicked() {
                    dismiss_open_error = true;
                }
            });
            ui.add_space(6.0);
        }
        if let Some(error) = &self.save_error {
            ui.colored_label(
                Color32::LIGHT_RED,
                icons::with_text(Icon::TriangleAlert, error),
            );
            ui.add_space(6.0);
        }

        if dismiss_warning {
            self.load_warning = None;
        }
        if dismiss_open_error {
            self.open_error = None;
        }
    }

    /// Opens the file linked to an entry with the system's default app.
    fn open_entry_file(&mut self, index: usize) {
        let lang = self.settings.language;
        let Some(stored) = self
            .entries
            .get(index)
            .and_then(|entry| entry.file.as_deref())
        else {
            return;
        };
        let path = self.settings.resolve_file(stored);
        let shown = path.display().to_string();

        self.open_error = if !path.exists() {
            Some(i18n::file_not_found(lang, &shown))
        } else {
            open::that_detached(&path)
                .err()
                .map(|e| i18n::could_not_open(lang, &shown, &e.to_string()))
        };
    }

    /// Opens the game's store page in the default browser.
    fn open_game_page(&mut self, index: usize) {
        let lang = self.settings.language;
        let Some(stored) = self
            .entries
            .get(index)
            .and_then(|entry| entry.game_url.as_deref())
        else {
            return;
        };
        self.open_error = match game_info::normalize_url(stored) {
            Ok(url) => open::that_detached(&url)
                .err()
                .map(|e| i18n::could_not_open(lang, &url, &e.to_string())),
            Err(e) => Some(i18n::could_not_open(lang, stored, &e)),
        };
    }

    /// Lets the user pick a file, starting in the media folder from the
    /// settings. Returns it in the form stored in an entry.
    fn choose_file(&self) -> Option<String> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = self.settings.media_dir_path().filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        dialog
            .pick_file()
            .map(|picked| self.settings.stored_file(&picked))
    }

    fn open_add_dialog(&mut self) {
        self.editing_index = None;
        self.form_title.clear();
        self.form_status = Status::Watching;
        self.form_category = MediaType::from_view(self.current_view).unwrap_or(MediaType::Anime);
        self.form_rating = 0;
        self.form_notes.clear();
        self.form_tags.clear();
        self.form_tag_input.clear();
        self.form_nsfw = false;
        self.form_seasons.clear();
        self.form_progress = EpisodeProgress::default();
        self.form_volumes.clear();
        self.form_chapter_progress = ChapterProgress::default();
        self.form_file.clear();
        self.form_game_url.clear();
        self.form_fetch_error = None;
        self.form_fetch_rx = None;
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
            self.form_volumes = entry.volume_chapters.clone();
            self.form_chapter_progress = entry.chapter_progress;
            self.form_file = entry.file.clone().unwrap_or_default();
            self.form_game_url = entry.game_url.clone().unwrap_or_default();
            self.form_fetch_error = None;
            self.form_fetch_rx = None;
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
        let has_chapters = self.form_category.has_chapters();
        let file = self.form_file.trim();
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
            // Volumes and chapters only apply to Manga, Books and Comics.
            volume_chapters: if has_chapters {
                self.form_volumes.clone()
            } else {
                Vec::new()
            },
            chapter_progress: if has_chapters {
                self.form_chapter_progress
            } else {
                ChapterProgress::default()
            },
            file: (!file.is_empty()).then(|| file.to_string()),
            game_url: if self.form_category == MediaType::VideoGame {
                let url = self.form_game_url.trim();
                (!url.is_empty()).then(|| url.to_string())
            } else {
                None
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
        let lang = self.settings.language;
        icons::label(ui, Icon::Tag, t(lang, Text::Tags));

        let response = ui.add(
            egui::TextEdit::singleline(&mut self.form_tag_input)
                .desired_width(f32::INFINITY)
                .hint_text(t(lang, Text::TagHint)),
        );
        let enter_pressed = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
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
                        .small_button(format!("{tag}  {}", icons::glyph(Icon::X)))
                        .on_hover_text(t(lang, Text::RemoveTag))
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

    /// Game store / listing URL for video games. Pasting a link and clicking
    /// "Fetch data" (or leaving the field while the title is empty) loads the
    /// title and genre tags in the background and puts them into the form.
    fn show_game_url_editor(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language;
        self.poll_fetch(ui.ctx());
        let fetching = self.form_fetch_rx.is_some();
        icons::label(ui, Icon::Link, t(lang, Text::GameUrl));
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.form_game_url)
                    .desired_width(230.0)
                    .hint_text(t(lang, Text::GameUrlHint)),
            );
            let fetch_clicked = ui
                .add_enabled(
                    !fetching,
                    icons::button(Icon::CloudDownload, t(lang, Text::FetchData)),
                )
                .clicked();
            let should_fetch = fetch_clicked
                || (response.lost_focus()
                    && !self.form_game_url.trim().is_empty()
                    && self.form_title.trim().is_empty());
            if should_fetch && !fetching {
                self.start_fetch(ui.ctx());
            }
            if fetching {
                ui.spinner();
            }
        });
        if let Some(err) = &self.form_fetch_error {
            ui.colored_label(
                Color32::LIGHT_RED,
                icons::with_text(Icon::TriangleAlert, err),
            );
        }
    }

    /// Start loading title and genres for the URL in the form on a worker
    /// thread, so a slow store never freezes the window.
    fn start_fetch(&mut self, ctx: &egui::Context) {
        let url = self.form_game_url.trim().to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(game_info::fetch(&url));
            ctx.request_repaint();
        });
        self.form_fetch_error = None;
        self.form_fetch_rx = Some(rx);
    }

    /// Apply the result of a finished fetch to the form.
    fn poll_fetch(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = &self.form_fetch_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(info)) => {
                self.apply_game_info(info);
                self.form_fetch_rx = None;
            }
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                let lang = self.settings.language;
                self.form_fetch_error = Some(t(lang, Text::FetchDataFailed).to_string());
                self.form_fetch_rx = None;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100))
            }
        }
    }

    /// Title replaces the form title; genres are added to the tags. Adult
    /// genres switch the NSFW option on instead of becoming tags.
    fn apply_game_info(&mut self, info: GameInfo) {
        if info.nsfw {
            self.form_nsfw = true;
        }
        if !info.title.is_empty() {
            self.form_title = info.title;
        }
        for genre in &info.genres {
            // A comma would split one genre into several tags.
            let genre = genre.replace(',', " ");
            let genre = genre.split_whitespace().collect::<Vec<_>>().join(" ");
            add_tags(&mut self.form_tags, &genre);
        }
    }

    /// The linked file: a path box, a picker that starts in the media folder
    /// from the settings, and a button to remove the link.
    fn show_file_editor(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language;
        icons::label(ui, Icon::File, t(lang, Text::File));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.form_file)
                    .desired_width(230.0)
                    .hint_text(t(lang, Text::FileHint)),
            );
            if ui
                .add(icons::button(Icon::FolderOpen, t(lang, Text::ChooseFile)))
                .clicked()
            {
                if let Some(file) = self.choose_file() {
                    self.form_file = file;
                }
            }
            if !self.form_file.is_empty()
                && ui
                    .add(icons::button(Icon::X, t(lang, Text::ClearFile)))
                    .clicked()
            {
                self.form_file.clear();
            }
        });
    }

    fn show_dialog(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let lang = self.settings.language;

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
            t(lang, Text::EditMedia)
        } else {
            t(lang, Text::AddMedia)
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(Order::Foreground)
            .show(&ctx, |ui| {
                ui.set_min_width(400.0);

                // The form scrolls when it is taller than the window (lots of
                // seasons or volumes); the Add and Cancel buttons below it
                // always stay in view.
                let max_height = dialog_form_max_height(ctx.content_rect().height());
                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.add_space(4.0);

                        // Title
                        icons::label(ui, Icon::Type, t(lang, Text::Title));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.form_title)
                                .desired_width(f32::INFINITY)
                                .hint_text(t(lang, Text::TitleHint)),
                        );
                        ui.add_space(8.0);

                        // Status dropdown (labels depend on category: Playing / Reading / Watching)
                        icons::label(
                            ui,
                            icons::status_icon(self.form_status),
                            t(lang, Text::Status),
                        );
                        theme::dropdown(ui, |ui| {
                            egui::ComboBox::from_id_salt("form_status")
                                .selected_text(icons::with_text(
                                    icons::status_icon(self.form_status),
                                    i18n::status_name(lang, self.form_status, self.form_category),
                                ))
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for status in Status::all() {
                                        ui.selectable_value(
                                            &mut self.form_status,
                                            status,
                                            icons::with_text(
                                                icons::status_icon(status),
                                                i18n::status_name(lang, status, self.form_category),
                                            ),
                                        );
                                    }
                                });
                        });
                        ui.add_space(8.0);

                        // Category dropdown
                        icons::label(
                            ui,
                            icons::media_type_icon(self.form_category),
                            t(lang, Text::Category),
                        );
                        theme::dropdown(ui, |ui| {
                            egui::ComboBox::from_id_salt("form_category")
                                .selected_text(icons::with_text(
                                    icons::media_type_icon(self.form_category),
                                    i18n::media_type_name(lang, self.form_category),
                                ))
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for media_type in MediaType::all() {
                                        ui.selectable_value(
                                            &mut self.form_category,
                                            media_type,
                                            icons::with_text(
                                                icons::media_type_icon(media_type),
                                                i18n::media_type_name(lang, media_type),
                                            ),
                                        );
                                    }
                                });
                        });
                        ui.add_space(8.0);

                        // Seasons and episodes (TV and Anime only)
                        if self.form_category.has_episodes() {
                            show_layout_editor(
                                ui,
                                lang,
                                ProgressKind::Episodes,
                                &mut self.form_seasons,
                            );
                            ui.add_space(8.0);
                        }

                        // Volumes and chapters (Manga, Books and Comics only)
                        if self.form_category.has_chapters() {
                            show_layout_editor(
                                ui,
                                lang,
                                ProgressKind::Chapters,
                                &mut self.form_volumes,
                            );
                            ui.add_space(8.0);
                        }

                        // Game store URL (Video Games only) — can auto-fill the title
                        if self.form_category == MediaType::VideoGame {
                            self.show_game_url_editor(ui);
                            ui.add_space(8.0);
                        }

                        // Rating (only once the entry is completed)
                        if self.form_status == Status::Completed {
                            icons::label(ui, Icon::Star, t(lang, Text::Rating));
                            ui.add(egui::Slider::new(&mut self.form_rating, 0..=10));
                            ui.add_space(8.0);
                        }

                        // Tags
                        self.show_tag_editor(ui);
                        ui.add_space(8.0);

                        // NSFW
                        ui.toggle_value(
                            &mut self.form_nsfw,
                            icons::with_text(Icon::EyeOff, t(lang, Text::Nsfw)),
                        )
                        .on_hover_text(t(lang, Text::NsfwTooltip));
                        ui.add_space(8.0);

                        // Linked file
                        self.show_file_editor(ui);
                        ui.add_space(8.0);

                        // Notes
                        icons::label(ui, Icon::StickyNote, t(lang, Text::Notes));
                        ui.add(
                            egui::TextEdit::multiline(&mut self.form_notes)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3)
                                .hint_text(t(lang, Text::NotesHint)),
                        );
                    });
                ui.add_space(12.0);

                // Add/Save and Cancel, grouped together in the middle
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - DIALOG_BUTTONS_WIDTH) / 2.0).max(0.0));
                    {
                        let (add_icon, add_label) = if is_edit {
                            (Icon::Save, t(lang, Text::Save))
                        } else {
                            (Icon::Plus, t(lang, Text::Add))
                        };
                        if ui
                            .add_sized(
                                [DIALOG_BUTTON_WIDTH, 28.0],
                                icons::button(add_icon, add_label),
                            )
                            .clicked()
                        {
                            self.submit_dialog();
                        }
                        ui.add_space(DIALOG_BUTTON_GAP);
                        if ui
                            .add_sized(
                                [DIALOG_BUTTON_WIDTH, 28.0],
                                icons::button(Icon::X, t(lang, Text::Cancel)),
                            )
                            .clicked()
                        {
                            self.close_dialog();
                        }
                    }
                });
                ui.add_space(4.0);
            });
    }

    /// Show entries, optionally filtered by category. Applies search query.
    fn show_entry_list(&mut self, ui: &mut egui::Ui, filter_type: Option<MediaType>) {
        let lang = self.settings.language;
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
                    || i18n::status_name(lang, e.status, e.media_type)
                        .to_lowercase()
                        .contains(&query)
            })
            .map(|(i, _)| i)
            .collect();

        ui.label(i18n::item_count(lang, indices.len()));
        ui.add_space(8.0);

        let card_style = self
            .shown_theme
            .map(|shown| shown.card_style())
            .unwrap_or_else(|| {
                let panel = ui.visuals().panel_fill;
                CardStyle::solid([panel.r(), panel.g(), panel.b()])
            });
        let frost = self.card_frost(ui.ctx(), &card_style);
        let card_radius = card_style
            .radius
            .map_or_else(|| theme::radius(ui.ctx()), f32::from);

        // Track requests made in the loop and apply them afterwards
        let mut to_delete: Option<usize> = None;
        let mut to_edit: Option<usize> = None;
        let mut to_open: Option<usize> = None;
        let mut to_open_page: Option<usize> = None;
        let mut episode_change: Option<(usize, EpisodeProgress)> = None;
        let mut chapter_change: Option<(usize, ChapterProgress)> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if indices.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(icons::rich(Icon::Inbox, 40.0).weak());
                    ui.add_space(6.0);
                    ui.weak(t(lang, Text::NoMedia));
                });
                return;
            }

            for &index in &indices {
                let entry = &self.entries[index];
                // The card background is painted afterwards, into this slot, once
                // the size of the card is known; the slot keeps it behind the text.
                let slot = ui.painter().add(egui::Shape::Noop);
                let card = egui::Frame::group(ui.style())
                    .fill(Color32::TRANSPARENT)
                    .corner_radius(card_radius)
                    // Rounder corners need more room so the text stays clear of them.
                    .inner_margin((card_radius * 0.6).clamp(10.0, 24.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        icons::rich(icons::media_type_icon(entry.media_type), 16.0)
                                            .weak(),
                                    );
                                    ui.strong(&entry.title);
                                    ui.label(format!(
                                        "[{}]",
                                        i18n::media_type_name(lang, entry.media_type)
                                    ));
                                    if entry.nsfw {
                                        ui.label(
                                            egui::RichText::new(icons::with_text(
                                                Icon::EyeOff,
                                                t(lang, Text::Nsfw),
                                            ))
                                            .small()
                                            .strong()
                                            .color(Color32::LIGHT_RED),
                                        );
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(icons::with_text(
                                        icons::status_icon(entry.status),
                                        i18n::status_name(lang, entry.status, entry.media_type),
                                    ));
                                    if entry.status == Status::Completed && entry.rating > 0 {
                                        ui.label("·");
                                        ui.label(
                                            icons::rich(Icon::Star, 14.0)
                                                .color(Color32::from_rgb(240, 190, 60)),
                                        );
                                        ui.label(entry.rating.to_string());
                                    }
                                });
                                if entry.has_episode_tracking() {
                                    if let Some((season, episode)) = show_progress(
                                        ui,
                                        ("progress_season", index),
                                        lang,
                                        ProgressKind::Episodes,
                                        &entry.season_episodes,
                                        (entry.progress.season, entry.progress.episode),
                                        |season, episode| {
                                            entry.episodes_watched_at(EpisodeProgress {
                                                season,
                                                episode,
                                            })
                                        },
                                    ) {
                                        episode_change =
                                            Some((index, EpisodeProgress { season, episode }));
                                    }
                                }
                                if entry.has_chapter_tracking() {
                                    if let Some((volume, chapter)) = show_progress(
                                        ui,
                                        ("progress_volume", index),
                                        lang,
                                        ProgressKind::Chapters,
                                        &entry.volume_chapters,
                                        (
                                            entry.chapter_progress.volume,
                                            entry.chapter_progress.chapter,
                                        ),
                                        |volume, chapter| {
                                            entry.chapters_read_at(ChapterProgress {
                                                volume,
                                                chapter,
                                            })
                                        },
                                    ) {
                                        chapter_change =
                                            Some((index, ChapterProgress { volume, chapter }));
                                    }
                                }
                                if !entry.tags.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.weak(icons::rich(Icon::Tags, 13.0));
                                        for tag in &entry.tags {
                                            ui.weak(format!("#{tag}"));
                                        }
                                    });
                                }
                                if !entry.notes.is_empty() {
                                    ui.weak(icons::with_text(Icon::StickyNote, &entry.notes));
                                }
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                if icons::small_button(ui, Icon::Trash2, t(lang, Text::Delete))
                                    .clicked()
                                {
                                    to_delete = Some(index);
                                }
                                if icons::small_button(ui, Icon::Pencil, t(lang, Text::Edit))
                                    .clicked()
                                {
                                    to_edit = Some(index);
                                }
                                if let Some(url) = &entry.game_url {
                                    if ui
                                        .small_button(icons::with_text(
                                            Icon::ExternalLink,
                                            t(lang, Text::GamePage),
                                        ))
                                        .on_hover_text(format!(
                                            "{}\n{url}",
                                            t(lang, Text::GamePageTooltip)
                                        ))
                                        .clicked()
                                    {
                                        to_open_page = Some(index);
                                    }
                                }
                                if let Some(file) = &entry.file {
                                    if ui
                                        .small_button(icons::with_text(
                                            Icon::Play,
                                            t(lang, Text::Open),
                                        ))
                                        .on_hover_text(format!(
                                            "{}\n{file}",
                                            t(lang, Text::OpenTooltip)
                                        ))
                                        .clicked()
                                    {
                                        to_open = Some(index);
                                    }
                                }
                            });
                        });
                    });
                ui.painter().set(
                    slot,
                    egui::Shape::Vec(ui::card::shapes(
                        card.response.rect,
                        card_radius,
                        theme::feather(ui.ctx()),
                        &card_style,
                        frost.as_ref(),
                    )),
                );
                ui.add_space(6.0);
            }
        });

        // Apply before deleting, so the index still points at the right entry.
        if let Some((index, progress)) = episode_change {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.progress = progress;
                self.progress_dirty = true;
            }
        }
        if let Some((index, progress)) = chapter_change {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.chapter_progress = progress;
                self.progress_dirty = true;
            }
        }
        if let Some(index) = to_open {
            self.open_entry_file(index);
        }
        if let Some(index) = to_open_page {
            self.open_game_page(index);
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

    #[test]
    fn fetched_game_data_fills_title_and_adds_genre_tags_without_duplicates() {
        let mut app = test_app("fetch-apply");
        app.open_add_dialog();
        app.form_tags = vec!["action".into()];
        app.apply_game_info(GameInfo {
            title: "Portal 2".into(),
            genres: vec!["Action".into(), "Puzzle, Co-op".into(), "Adventure".into()],
            ..Default::default()
        });
        assert_eq!(app.form_title, "Portal 2");
        assert_eq!(app.form_tags, vec!["action", "Puzzle Co-op", "Adventure"]);

        assert!(!app.form_nsfw);
        app.apply_game_info(GameInfo {
            title: "Adult Game".into(),
            genres: vec!["RPG".into()],
            nsfw: true,
        });
        assert!(app.form_nsfw, "an adult genre switches NSFW on");
        assert!(!app
            .form_tags
            .iter()
            .any(|t| t.to_lowercase().contains("sex")));

        // Nothing found for the title: the typed one stays.
        app.apply_game_info(GameInfo {
            title: String::new(),
            genres: vec![],
            ..Default::default()
        });
        assert_eq!(app.form_title, "Adult Game");
    }

    /// An app that never touches the user's real save files.
    fn test_app(name: &str) -> MediaTrackerApp {
        let path = std::env::temp_dir()
            .join(format!(
                "media-tracker-app-test-{}-{name}",
                std::process::id()
            ))
            .join("entries.json");
        let mut app = MediaTrackerApp::with_data_path(path);
        app.saving_enabled = false;
        app.settings_saving_enabled = false;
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
        app.form_volumes = vec![8, 9];
        app.form_chapter_progress = ChapterProgress {
            volume: 2,
            chapter: 3,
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
        // Episodes never leak chapters into an anime entry.
        assert!(app.entries[1].volume_chapters.is_empty());
    }

    #[test]
    fn volumes_and_chapters_are_only_kept_for_manga_books_and_comics() {
        let mut app = test_app("chapters");
        fill_form(&mut app, MediaType::Movie, Status::Watching);
        app.submit_dialog();
        fill_form(&mut app, MediaType::Anime, Status::Watching);
        app.submit_dialog();
        for category in [MediaType::Manga, MediaType::Book, MediaType::Comic] {
            fill_form(&mut app, category, Status::Watching);
            app.submit_dialog();
        }

        for entry in &app.entries[..2] {
            assert!(entry.volume_chapters.is_empty());
            assert!(entry.chapter_progress == ChapterProgress::default());
        }
        for entry in &app.entries[2..] {
            assert_eq!(entry.volume_chapters, vec![8, 9]);
            assert!(
                entry.chapter_progress
                    == ChapterProgress {
                        volume: 2,
                        chapter: 3
                    }
            );
            // ...and no episodes.
            assert!(entry.season_episodes.is_empty());
            assert!(entry.progress == EpisodeProgress::default());
        }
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
    fn editing_keeps_chapter_progress_and_clamps_it_to_fewer_volumes() {
        let mut app = test_app("edit-chapters");
        fill_form(&mut app, MediaType::Manga, Status::Watching);
        app.submit_dialog();

        app.open_edit_dialog(0);
        app.submit_dialog();
        assert!(
            app.entries[0].chapter_progress
                == ChapterProgress {
                    volume: 2,
                    chapter: 3
                }
        );

        // Dropping to one 2-chapter volume pulls the progress back.
        app.open_edit_dialog(0);
        app.form_volumes = vec![2];
        app.submit_dialog();
        assert!(
            app.entries[0].chapter_progress
                == ChapterProgress {
                    volume: 1,
                    chapter: 2
                }
        );
    }

    #[test]
    fn switching_the_category_drops_the_other_kind_of_progress() {
        let mut app = test_app("switch-category");
        fill_form(&mut app, MediaType::Manga, Status::Watching);
        app.submit_dialog();

        // Turn the manga into an anime: chapters go, seasons from the form stay.
        app.open_edit_dialog(0);
        app.form_category = MediaType::Anime;
        app.form_seasons = vec![12];
        app.submit_dialog();

        assert!(app.entries[0].volume_chapters.is_empty());
        assert!(app.entries[0].chapter_progress == ChapterProgress::default());
        assert_eq!(app.entries[0].season_episodes, vec![12]);
    }

    #[test]
    fn linked_file_is_trimmed_and_blank_means_none() {
        let mut app = test_app("file");
        fill_form(&mut app, MediaType::Movie, Status::Planned);
        app.form_file = "  Movies/akira.mkv ".into();
        app.submit_dialog();
        fill_form(&mut app, MediaType::Movie, Status::Planned);
        app.form_file = "   ".into();
        app.submit_dialog();

        assert_eq!(app.entries[0].file.as_deref(), Some("Movies/akira.mkv"));
        assert!(app.entries[1].file.is_none());

        // The link comes back when the entry is edited.
        app.open_edit_dialog(0);
        assert_eq!(app.form_file, "Movies/akira.mkv");
    }

    #[test]
    fn opening_a_missing_file_shows_an_error_instead_of_launching_anything() {
        let mut app = test_app("open-missing");
        app.settings.media_dir = Some(
            std::env::temp_dir()
                .join("media-tracker-no-such-folder")
                .to_string_lossy()
                .into_owned(),
        );
        app.entries.push(MediaEntry {
            file: Some("nope/film.mkv".into()),
            ..MediaEntry::new("Film", MediaType::Movie, Status::Planned)
        });

        app.open_entry_file(0);
        let error = app.open_error.clone().expect("an error should be shown");
        assert!(error.contains("film.mkv"), "error names the file: {error}");

        // Entries without a file do nothing.
        app.open_error = None;
        app.entries
            .push(MediaEntry::new("Book", MediaType::Book, Status::Planned));
        app.open_entry_file(1);
        assert!(app.open_error.is_none());
    }

    #[test]
    fn missing_file_error_is_in_the_chosen_language() {
        let mut app = test_app("open-missing-lang");
        app.settings.language = Language::German;
        app.entries.push(MediaEntry {
            file: Some("/no/such/film.mkv".into()),
            ..MediaEntry::new("Film", MediaType::Movie, Status::Planned)
        });

        app.open_entry_file(0);
        assert!(app.open_error.unwrap().starts_with("Datei nicht gefunden"));
    }

    #[test]
    fn settings_changes_are_saved_next_to_the_entries() {
        let path = std::env::temp_dir()
            .join(format!(
                "media-tracker-app-test-{}-settings",
                std::process::id()
            ))
            .join("entries.json");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());

        let mut app = MediaTrackerApp::with_data_path(path.clone());
        app.settings.language = Language::Dutch;
        app.settings.media_dir = Some("/media".into());
        app.save_settings();

        let reloaded = MediaTrackerApp::with_data_path(path);
        assert!(reloaded.settings.language == Language::Dutch);
        assert_eq!(reloaded.settings.media_dir.as_deref(), Some("/media"));
    }

    /// Runs a few frames of the open dialog on a screen of `size` and returns
    /// the dialog window's rectangle and everything it drew.
    fn show_dialog_frames(
        ctx: &egui::Context,
        app: &mut MediaTrackerApp,
        size: egui::Vec2,
    ) -> (egui::Rect, Vec<egui::epaint::ClippedShape>) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut shapes = Vec::new();
        // Enough frames for the window to finish fading in, so its colors are
        // the theme's own.
        for _ in 0..40 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.show_dialog(ui));
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        // The dialog is anchored to the middle of the screen.
        let layer = ctx
            .layer_id_at(screen.center())
            .expect("the dialog is at the middle of the screen");
        let window = ctx
            .memory(|m| m.area_rect(layer.id))
            .expect("the dialog window exists");
        (window, shapes)
    }

    /// Where the text `label` (ending a text, like a button's icon and label) is
    /// drawn: the middle of it.
    fn text_center(shapes: &[egui::epaint::ClippedShape], label: &str) -> Option<egui::Pos2> {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text().trim_end().ends_with(label) => {
                Some(text.pos + text.galley.rect.center().to_vec2())
            }
            _ => None,
        })
    }

    #[test]
    fn add_and_cancel_are_grouped_in_the_middle_of_the_dialog() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("dialog-buttons");
        app.open_add_dialog();
        let (window, shapes) = show_dialog_frames(&ctx, &mut app, egui::vec2(900.0, 600.0));

        let add = text_center(&shapes, "Add").expect("the Add button is drawn");
        let cancel = text_center(&shapes, "Cancel").expect("the Cancel button is drawn");
        let middle = (add.x + cancel.x) / 2.0;
        assert!(
            (middle - window.center().x).abs() < 8.0,
            "the pair is at {middle} but the dialog's middle is at {}",
            window.center().x
        );
        // Grouped: one button width and a small gap apart, not at the two edges.
        let apart = cancel.x - add.x;
        assert!(
            (DIALOG_BUTTON_WIDTH..DIALOG_BUTTONS_WIDTH + 30.0).contains(&apart),
            "{apart} between the buttons"
        );
        assert!((add.y - cancel.y).abs() < 1.0, "on one line");
    }

    #[test]
    fn a_tall_form_scrolls_and_the_buttons_stay_in_view() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("dialog-scroll");
        app.open_add_dialog();
        app.form_category = MediaType::Anime;
        let screen = egui::vec2(900.0, 600.0);

        let (short, _) = show_dialog_frames(&ctx, &mut app, screen);
        // Sixty seasons: the form is many times taller than the screen.
        app.form_seasons = vec![12; 60];
        let (tall, shapes) = show_dialog_frames(&ctx, &mut app, screen);

        assert!(
            tall.bottom() <= screen.y,
            "the window ends at {}",
            tall.bottom()
        );
        assert!(tall.top() >= 0.0, "the window starts at {}", tall.top());
        assert!(tall.height() > short.height(), "it grows up to the screen");
        let add = text_center(&shapes, "Add").expect("the Add button is drawn");
        let cancel = text_center(&shapes, "Cancel").expect("the Cancel button is drawn");
        assert!(add.y < tall.bottom() && cancel.y < tall.bottom());
        assert!(
            add.y > tall.top() + 100.0,
            "below the form, not scrolled away"
        );
    }

    /// The fills of every rectangle drawn in `shapes`.
    fn rect_fills(shapes: &[egui::epaint::ClippedShape]) -> Vec<Color32> {
        fn collect(shape: &egui::Shape, out: &mut Vec<Color32>) {
            match shape {
                egui::Shape::Rect(rect) => out.push(rect.fill),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let mut fills = Vec::new();
        for clipped in shapes {
            collect(&clipped.shape, &mut fills);
        }
        fills
    }

    #[test]
    fn buttons_and_dropdowns_in_the_dialog_use_the_theme_colors() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("dialog-colors");
        app.open_add_dialog();
        let button = Color32::from_rgb(200, 30, 30);
        let dropdown = Color32::from_rgb(30, 200, 30);

        let mut fills = |button: Option<[u8; 3]>, dropdown: Option<[u8; 3]>| {
            theme::apply(
                &ctx,
                Some(Theme {
                    button,
                    dropdown,
                    ..Theme::dark()
                }),
            );
            rect_fills(&show_dialog_frames(&ctx, &mut app, egui::vec2(900.0, 600.0)).1)
        };

        let plain = fills(None, None);
        assert!(!plain.contains(&button) && !plain.contains(&dropdown));

        let both = fills(Some([200, 30, 30]), Some([30, 200, 30]));
        let count = |color| both.iter().filter(|fill| **fill == color).count();
        // Cancel, Add and the "Choose file" button are buttons; Status and
        // Category are dropdowns.
        assert!(count(button) >= 3, "{} buttons", count(button));
        assert_eq!(count(dropdown), 2, "the two dropdowns");

        // Without a dropdown color the dropdowns look like the buttons.
        let follow = fills(Some([200, 30, 30]), None);
        assert!(!follow.contains(&dropdown));
        assert!(follow.iter().filter(|fill| **fill == button).count() >= 5);
    }

    #[test]
    fn the_form_height_follows_the_window() {
        assert_eq!(dialog_form_max_height(600.0), 430.0);
        assert!(dialog_form_max_height(100.0) >= 160.0, "never collapses");
        assert!(dialog_form_max_height(1400.0) > dialog_form_max_height(600.0));
    }

    #[test]
    fn clicking_the_backdrop_does_not_cover_the_dialog() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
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

        assert!(
            app.dialog_open,
            "clicking the backdrop leaves the dialog open"
        );
    }

    #[test]
    fn dialog_and_pages_render_in_every_language() {
        // Draws the whole app (every page, dialog open for each category) in each
        // language, to catch panics such as bad indexing in the progress widgets.
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        for lang in Language::all() {
            let ctx = egui::Context::default();
            icons::install(&ctx);
            let mut app = test_app(&format!("render-{}", lang.native_name()));
            app.settings.language = lang;
            fill_form(&mut app, MediaType::Anime, Status::Watching);
            app.submit_dialog();
            fill_form(&mut app, MediaType::Manga, Status::Watching);
            app.form_file = "x.cbz".into();
            app.submit_dialog();
            fill_form(&mut app, MediaType::Book, Status::Completed);
            app.submit_dialog();

            let views = [
                View::Browse,
                View::Anime,
                View::Manga,
                View::Books,
                View::Settings,
            ];
            for view in views {
                app.current_view = view;
                for dialog in [false, true] {
                    if dialog {
                        app.open_edit_dialog(1);
                    } else {
                        app.close_dialog();
                    }
                    let input = egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    };
                    for _ in 0..2 {
                        let mut output = ctx.run_ui(input.clone(), |ui| {
                            eframe::App::ui(&mut app, ui, &mut eframe::Frame::_new_kittest());
                        });
                        output.textures_delta.clear();
                    }
                }
            }
        }
    }

    #[test]
    fn search_box_and_add_button_line_up() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let mut query = String::new();
        let mut rects = None;
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let (search, add) = search_row(ui, &mut query, "Search", "Add");
                rects = Some((search.rect, add.rect));
            });
        });
        output.textures_delta.clear();

        let (search, add) = rects.unwrap();
        assert!(
            (search.height() - add.height()).abs() < 0.01,
            "search box is {} tall but the add button is {}",
            search.height(),
            add.height()
        );
        assert!((search.top() - add.top()).abs() < 0.01, "tops must match");
        assert!(
            (search.bottom() - add.bottom()).abs() < 0.01,
            "bottoms must match"
        );
        assert_eq!(search.height(), SEARCH_ROW_HEIGHT);
        // The search box takes the rest of the row, up to the button.
        assert!(add.left() > search.right());
        assert!(add.left() - search.right() < 10.0);
    }

    #[test]
    fn search_icon_is_centered_on_the_search_box() {
        for glossy in [false, true] {
            let ctx = egui::Context::default();
            icons::install(&ctx);
            if glossy {
                let theme = Theme {
                    gloss: Some(crate::models::GlossStyle::Aqua),
                    ..Theme::dark()
                };
                theme::apply(&ctx, Some(theme));
            }
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
            let mut query = String::new();
            let mut rects = None;
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let (icon, search, _) = search_row_parts(ui, &mut query, "Search", "Add");
                    rects = Some((icon.rect, search.rect));
                });
            });
            output.textures_delta.clear();

            let (icon, search) = rects.unwrap();
            assert!(
                (icon.center().y - search.center().y).abs() < 0.5,
                "the icon's middle is at {} but the search box's middle is at {} (glossy: {glossy})",
                icon.center().y,
                search.center().y
            );
            assert!(
                icon.right() <= search.left(),
                "the icon is in front of the box"
            );
        }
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
    /// The `entries.json` path in an empty folder of its own.
    fn fresh_data_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "media-tracker-theme-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("entries.json")
    }

    #[test]
    fn the_first_start_creates_the_themes_folder_with_the_shipped_themes() {
        let path = fresh_data_path("first-start");
        let app = MediaTrackerApp::with_data_path(path.clone());

        let dir = path.with_file_name("themes");
        assert_eq!(app.themes.dir, dir);
        assert!(dir.join("midnight.json").is_file() && dir.join("forest.json").is_file());
        let names: Vec<&str> = app.themes.themes.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Forest", "Midnight"]);
        assert!(app.load_warning.is_none());
        assert!(app.active_theme().is_none(), "System stays the default");
    }

    #[test]
    fn an_old_settings_file_keeps_its_theme() {
        let path = fresh_data_path("migrate");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            storage::settings_path_for(&path),
            r#"{"language": "German", "theme_preset": "Custom", "custom_theme": {
                "dark": true, "panel": [1,2,3], "page": [4,5,6], "text": [7,8,9],
                "accent": [10,11,12], "accent_end": [13,14,15]
            }}"#,
        )
        .unwrap();

        let mut app = MediaTrackerApp::with_data_path(path.clone());
        // The colors the user edited are now a theme file, and selected.
        assert!(path.with_file_name("themes").join("custom.json").is_file());
        assert_eq!(
            app.settings.theme,
            crate::models::ThemeChoice::File("custom".into())
        );
        assert_eq!(app.active_theme().unwrap().accent, [10, 11, 12]);
        assert!(app.settings.language == Language::German);

        // The old fields are dropped from the settings file when it is saved.
        assert!(app.settings_dirty);
        app.save_settings();
        let saved = std::fs::read_to_string(storage::settings_path_for(&path)).unwrap();
        assert!(!saved.contains("theme_preset") && !saved.contains("custom_theme"));
        assert!(saved.contains("custom"));

        // And the next start finds everything as it was.
        let again = MediaTrackerApp::with_data_path(path);
        assert_eq!(again.active_theme().unwrap().accent, [10, 11, 12]);
        assert!(!again.settings_dirty);
    }

    #[test]
    fn editing_the_active_theme_file_changes_the_theme_after_a_reload() {
        let path = fresh_data_path("reload");
        let mut app = MediaTrackerApp::with_data_path(path.clone());
        let file = path.with_file_name("themes").join("forest.json");
        app.settings.theme = crate::models::ThemeChoice::File("forest".into());
        app.theme_dirty = false;
        let before = app.active_theme().unwrap();

        // Nothing changed on disk: nothing to re-apply.
        app.reload_themes();
        assert!(!app.theme_dirty);

        // The user edits the accent in their text editor.
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace("#78C882", "#FF0000")).unwrap();
        app.reload_themes();
        assert!(app.theme_dirty, "the new colors have to be applied");
        assert_eq!(app.active_theme().unwrap().accent, [255, 0, 0]);
        assert_ne!(app.active_theme().unwrap().accent, before.accent);

        // A new file shows up in the list.
        std::fs::write(
            path.with_file_name("themes").join("sunset.json"),
            r##"{"name": "Sunset", "panel": "#201010", "page": "#100808",
                 "text": "#EEE", "accent": "#FF8000"}"##,
        )
        .unwrap();
        app.reload_themes();
        assert!(app.themes.get("sunset").is_some());

        // A broken edit is reported, and the theme falls back to the system's
        // instead of crashing.
        std::fs::write(&file, "{ oops").unwrap();
        app.reload_themes();
        assert_eq!(app.themes.problems.len(), 1);
        assert!(app.active_theme().is_none());
    }
    /// Everything drawn in one frame of the whole app.
    fn draw_frame(
        ctx: &egui::Context,
        app: &mut MediaTrackerApp,
        screen: egui::Rect,
    ) -> Vec<egui::epaint::ClippedShape> {
        // Every frame is a tenth of a second later, so animations move on.
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(ctx.cumulative_pass_nr() as f64 * 0.1),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest());
        });
        output.textures_delta.clear();
        output.shapes
    }

    /// The meshes that draw a picture (every texture except egui's font atlas).
    fn picture_meshes(
        shapes: &[egui::epaint::ClippedShape],
    ) -> Vec<(usize, egui::Rect, egui::Rect)> {
        shapes
            .iter()
            .enumerate()
            .filter_map(|(index, clipped)| match &clipped.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                    Some((index, clipped.clip_rect, mesh.calc_bounds()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_theme_background_is_drawn_behind_the_pages_and_not_in_the_navbar() {
        let path = fresh_data_path("background");
        let mut app = MediaTrackerApp::with_data_path(path.clone());
        let themes = path.with_file_name("themes");
        image::RgbImage::from_pixel(64, 40, image::Rgb([200, 40, 40]))
            .save(themes.join("pic.png"))
            .unwrap();
        std::fs::write(
            themes.join("pic.json"),
            r##"{
                "panel": "#202020", "page": "#101010", "text": "#FFF", "accent": "#08F",
                "background": { "image": "pic.png", "dim": 0.5 },
                "page_backgrounds": { "settings": { "image": "" } }
            }"##,
        )
        .unwrap();
        app.reload_themes();
        app.settings.theme = ThemeChoice::File("pic".into());
        app.theme_dirty = true;

        let ctx = egui::Context::default();
        icons::install(&ctx);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));

        // The picture loads in the background; until then the page is plain.
        let started = std::time::Instant::now();
        loop {
            let shapes = draw_frame(&ctx, &mut app, window);
            if !picture_meshes(&shapes).is_empty() {
                break;
            }
            assert!(started.elapsed().as_secs() < 10, "the picture never showed");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // It fades in; let that finish.
        let mut shapes = Vec::new();
        for _ in 0..6 {
            shapes = draw_frame(&ctx, &mut app, window);
        }

        let pictures = picture_meshes(&shapes);
        assert_eq!(pictures.len(), 1);
        let (index, clip, bounds) = pictures[0];
        // Only the page shows the picture; the navigation bar (200 wide) does not.
        assert!(clip.left() >= 200.0, "clipped to the page, got {clip:?}");
        assert_eq!(clip.right(), 900.0);
        // But it is laid out over the whole window, so it continues behind the bar.
        assert!(
            bounds.contains_rect(window),
            "{bounds:?} should cover {window:?}"
        );

        // A dim layer of the right strength follows, over the page only.
        let dim = shapes[index + 1..]
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.fill.a() > 0 && rect.fill.a() < 255 => {
                    Some((clipped.clip_rect, rect.rect, rect.fill))
                }
                _ => None,
            })
            .expect("a dim layer");
        assert_eq!(dim.0, clip);
        assert_eq!(dim.1, clip);
        assert_eq!(dim.2, Color32::from_black_alpha(128));

        // Nothing opaque the size of the page is painted over the picture
        // afterwards (small things like the search box are fine).
        let covered = shapes[index + 1..]
            .iter()
            .any(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => {
                    rect.fill.a() == 255 && rect.rect.width() > 600.0 && rect.rect.height() > 400.0
                }
                _ => false,
            });
        assert!(!covered, "the page background must not hide the picture");
        // And nothing of the picture is drawn where the navbar is.
        assert!(shapes
            .iter()
            .filter(|clipped| clipped.clip_rect.right() <= 200.0)
            .all(|clipped| !matches!(&clipped.shape,
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default())));

        // A page that turns the picture off shows the plain page color again.
        app.current_view = View::Settings;
        // The picture fades out, which takes a few frames.
        for _ in 0..6 {
            shapes = draw_frame(&ctx, &mut app, window);
        }
        assert!(picture_meshes(&shapes).is_empty());
        let plain = shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => {
                rect.fill == Color32::from_rgb(16, 16, 16) && rect.rect.width() > 400.0
            }
            _ => false,
        });
        assert!(
            plain,
            "the settings page is drawn in the theme's page color"
        );
    }

    /// Like [`draw_frame`], with groups of shapes (such as a card's background
    /// layers) opened up, so every shape is a separate entry.
    fn draw_flat(
        ctx: &egui::Context,
        app: &mut MediaTrackerApp,
        screen: egui::Rect,
    ) -> Vec<egui::epaint::ClippedShape> {
        fn open(
            shape: egui::Shape,
            clip_rect: egui::Rect,
            out: &mut Vec<egui::epaint::ClippedShape>,
        ) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        open(shape, clip_rect, out);
                    }
                }
                shape => out.push(egui::epaint::ClippedShape {
                    clip_rect,
                    shape,
                    transform_after_tessellation: Default::default(),
                }),
            }
        }
        let mut flat = Vec::new();
        for clipped in draw_frame(ctx, app, screen) {
            open(clipped.shape, clipped.clip_rect, &mut flat);
        }
        flat
    }

    /// Meshes that are not pictures (a flat or gradient color), with their bounds
    /// and the clip rect they were drawn in.
    fn color_meshes(
        shapes: &[egui::epaint::ClippedShape],
    ) -> Vec<(usize, egui::Rect, &std::sync::Arc<egui::epaint::Mesh>)> {
        shapes
            .iter()
            .enumerate()
            .filter_map(|(index, clipped)| match &clipped.shape {
                egui::Shape::Mesh(mesh)
                    if mesh.texture_id == egui::TextureId::default()
                        && mesh.vertices.iter().all(|v| v.uv == egui::epaint::WHITE_UV) =>
                {
                    Some((index, mesh.calc_bounds(), mesh))
                }
                _ => None,
            })
            .collect()
    }

    /// An app showing one movie, using a theme file with the given extra JSON.
    fn app_with_card_theme(name: &str, extra: &str) -> MediaTrackerApp {
        let path = fresh_data_path(name);
        let mut app = MediaTrackerApp::with_data_path(path.clone());
        let themes = path.with_file_name("themes");
        image::RgbImage::from_pixel(64, 40, image::Rgb([200, 40, 40]))
            .save(themes.join("pic.png"))
            .unwrap();
        std::fs::write(
            themes.join("card.json"),
            format!(
                r##"{{ "panel": "#202020", "page": "#101010", "text": "#FFF", "accent": "#08F"{extra} }}"##
            ),
        )
        .unwrap();
        app.reload_themes();
        app.settings.theme = ThemeChoice::File("card".into());
        app.theme_dirty = true;
        app.entries
            .push(MediaEntry::new("Film", MediaType::Movie, Status::Planned));
        app.current_view = View::Browse;
        app
    }

    #[test]
    fn entry_cards_have_a_background_in_the_panel_color_by_default() {
        let mut app = app_with_card_theme("card-default", "");
        let ctx = egui::Context::default();
        icons::install(&ctx);
        theme::set_feather(&ctx, 0.0);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let shapes = draw_flat(&ctx, &mut app, window);

        let cards: Vec<_> = color_meshes(&shapes)
            .into_iter()
            .filter(|(_, bounds, _)| bounds.left() >= 200.0 && bounds.height() < 200.0)
            .filter(|(_, _, mesh)| {
                mesh.vertices
                    .iter()
                    .all(|v| v.color == Color32::from_rgb(32, 32, 32))
            })
            .collect();
        assert_eq!(cards.len(), 1, "one entry, one card background");
        let (index, bounds, _) = cards[0];
        assert!(
            bounds.width() > 300.0,
            "the card spans the page: {bounds:?}"
        );

        // It is painted before (behind) the title text.
        let title = shapes
            .iter()
            .position(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text() == "Film",
                _ => false,
            })
            .expect("the title is drawn");
        assert!(index < title, "the card is behind its text");
    }

    #[test]
    fn entry_cards_can_have_a_gradient_and_an_opacity() {
        let mut app = app_with_card_theme(
            "card-gradient",
            r##", "cards": { "color": "#FF0000", "gradient_end": "#0000FF", "opacity": 0.5 }"##,
        );
        let ctx = egui::Context::default();
        icons::install(&ctx);
        theme::set_feather(&ctx, 0.0);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        // The theme changes in with an animation; let it finish.
        let mut shapes = Vec::new();
        for _ in 0..6 {
            shapes = draw_flat(&ctx, &mut app, window);
        }

        let card = color_meshes(&shapes)
            .into_iter()
            .find(|(_, bounds, mesh)| {
                bounds.left() >= 200.0
                    && bounds.height() < 200.0
                    && mesh.vertices.iter().all(|v| v.color.a() == 128)
            })
            .expect("a half see-through card");
        let (_, bounds, mesh) = card;
        let top = mesh
            .vertices
            .iter()
            .filter(|v| v.pos.y < bounds.top() + 3.0)
            .map(|v| v.color)
            .next()
            .unwrap();
        let bottom = mesh
            .vertices
            .iter()
            .filter(|v| v.pos.y > bounds.bottom() - 3.0)
            .map(|v| v.color)
            .next()
            .unwrap();
        assert!(top.r() > bottom.r(), "red at the top: {top:?} {bottom:?}");
        assert!(
            bottom.b() > top.b(),
            "blue at the bottom: {top:?} {bottom:?}"
        );
    }

    #[test]
    fn see_through_cards_blur_the_picture_behind_them() {
        let mut app = app_with_card_theme(
            "card-frost",
            r##", "background": { "image": "pic.png", "blur": 0 },
                 "cards": { "color": "#FFFFFF", "opacity": 0.3, "blur": 10 }"##,
        );
        let ctx = egui::Context::default();
        icons::install(&ctx);
        theme::set_feather(&ctx, 0.0);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));

        // The page picture and the blurrier copy for the card load in the
        // background.
        let started = std::time::Instant::now();
        let mut shapes;
        loop {
            shapes = draw_flat(&ctx, &mut app, window);
            if picture_meshes(&shapes).len() == 2 {
                break;
            }
            assert!(
                started.elapsed().as_secs() < 10,
                "the frosted card never showed its picture"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        for _ in 0..6 {
            shapes = draw_flat(&ctx, &mut app, window);
        }

        let pictures = picture_meshes(&shapes);
        assert_eq!(pictures.len(), 2, "the page picture and the card's copy");
        let (page_index, _, page_bounds) = pictures[0];
        let (card_index, _, card_bounds) = pictures[1];
        assert!(
            page_bounds.contains_rect(window),
            "the page picture is first"
        );
        assert!(
            card_bounds.height() < 200.0 && card_bounds.left() >= 200.0,
            "the second picture is only as big as the card: {card_bounds:?}"
        );
        assert!(card_index > page_index, "the card is drawn over the page");

        // It is a different (blurrier) texture than the page's own.
        let texture = |index: usize| match &shapes[index].shape {
            egui::Shape::Mesh(mesh) => mesh.texture_id,
            _ => unreachable!(),
        };
        assert_ne!(texture(page_index), texture(card_index));

        // The card color (30% white) goes over the picture.
        let tint = color_meshes(&shapes)
            .into_iter()
            .find(|(index, bounds, mesh)| {
                *index > card_index
                    && bounds == &card_bounds
                    && mesh.vertices.iter().all(|v| v.color.a() == 77)
            });
        assert!(tint.is_some(), "the card color is drawn over its picture");
    }

    /// Whether some vertex of `mesh` sits (almost) exactly on the corner of its
    /// own bounds, which only happens with square corners.
    fn has_square_corner(mesh: &egui::epaint::Mesh) -> bool {
        let corner = mesh.calc_bounds().left_top();
        mesh.vertices.iter().any(|v| v.pos.distance(corner) < 0.01)
    }

    #[test]
    fn the_border_radius_shapes_the_add_button_and_the_cards() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let shapes_with = |radius: u8, extra: &str| {
            let mut app = app_with_card_theme(
                &format!("radius-{radius}"),
                &format!(r#", "glossy": true, "border_radius": {radius}{extra}"#),
            );
            let ctx = egui::Context::default();
            icons::install(&ctx);
            theme::set_feather(&ctx, 0.0);
            let mut shapes = Vec::new();
            // The theme fades in; let that finish.
            for _ in 0..6 {
                shapes = draw_flat(&ctx, &mut app, window);
            }
            shapes
        };
        // The gradient of the add button (28 by 28) and of the entry card.
        let find = |shapes: &[egui::epaint::ClippedShape]| {
            let meshes = color_meshes(shapes);
            let add = meshes
                .iter()
                .find(|(_, bounds, _)| {
                    (bounds.width() - 28.0).abs() < 0.1 && (bounds.height() - 28.0).abs() < 0.1
                })
                .map(|(_, _, mesh)| egui::epaint::Mesh::clone(mesh))
                .expect("the add button");
            let card = meshes
                .iter()
                .find(|(_, bounds, _)| {
                    bounds.left() >= 200.0 && bounds.width() > 300.0 && bounds.height() < 200.0
                })
                .map(|(_, _, mesh)| egui::epaint::Mesh::clone(mesh))
                .expect("the card");
            (add, card)
        };

        let (add, card) = find(&shapes_with(0, ""));
        assert!(has_square_corner(&add), "radius 0: a square add button");
        assert!(has_square_corner(&card), "radius 0: square cards");

        let (add, card) = find(&shapes_with(8, ""));
        assert!(!has_square_corner(&add) && !has_square_corner(&card));

        // A big radius makes the 28 by 28 add button a circle: even the middle
        // of its corner arcs is far from the corner of its bounds.
        let (add, card) = find(&shapes_with(40, ""));
        let corner = add.calc_bounds().left_top();
        let nearest = add
            .vertices
            .iter()
            .map(|v| v.pos.distance(corner))
            .fold(f32::MAX, f32::min);
        assert!(nearest > 3.5, "a circle: {nearest}");
        assert!(!has_square_corner(&card));

        // Cards can have a radius of their own, apart from the buttons.
        let (add, card) = find(&shapes_with(40, r#", "cards": { "border_radius": 0 }"#));
        assert!(!has_square_corner(&add), "the add button stays round");
        assert!(has_square_corner(&card), "the cards are square");
    }

    #[test]
    fn solid_cards_do_not_load_a_blurred_copy_of_the_picture() {
        let mut app = app_with_card_theme(
            "card-solid",
            r##", "background": { "image": "pic.png" },
                 "cards": { "color": "#FFFFFF", "blur": 10 }"##,
        );
        let ctx = egui::Context::default();
        icons::install(&ctx);
        theme::set_feather(&ctx, 0.0);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let started = std::time::Instant::now();
        loop {
            let shapes = draw_flat(&ctx, &mut app, window);
            if !picture_meshes(&shapes).is_empty() {
                break;
            }
            assert!(started.elapsed().as_secs() < 10, "the picture never showed");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        for _ in 0..6 {
            let shapes = draw_flat(&ctx, &mut app, window);
            assert_eq!(
                picture_meshes(&shapes).len(),
                1,
                "only the page picture: nothing shows through an opaque card"
            );
        }
    }

    #[test]
    fn themes_without_a_background_draw_no_picture() {
        let path = fresh_data_path("no-background");
        let mut app = MediaTrackerApp::with_data_path(path);
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        for choice in [
            ThemeChoice::System,
            ThemeChoice::Dark,
            ThemeChoice::File("midnight".into()),
        ] {
            app.settings.theme = choice;
            app.theme_dirty = true;
            let shapes = draw_frame(&ctx, &mut app, window);
            assert!(picture_meshes(&shapes).is_empty());
        }
    }
    /// The number of triangles drawn in a frame (every glossy layer adds some).
    fn triangle_count(shapes: &[egui::epaint::ClippedShape]) -> usize {
        shapes
            .iter()
            .map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) => mesh.indices.len() / 3,
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn glossy_themes_add_a_highlight_to_the_nav_buttons_and_the_add_button() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let draw_with = |gloss: Option<crate::models::GlossStyle>| {
            let ctx = egui::Context::default();
            icons::install(&ctx);
            let mut app = test_app("gloss");
            app.settings.theme = ThemeChoice::Dark;
            theme::apply(
                &ctx,
                Some(Theme {
                    gloss,
                    ..Theme::dark()
                }),
            );
            app.theme_dirty = false;
            draw_frame(&ctx, &mut app, window)
        };

        let flat = triangle_count(&draw_with(None));
        let mut looks = Vec::new();
        for style in crate::models::GlossStyle::all() {
            let glossy = triangle_count(&draw_with(Some(style)));
            // Nine nav buttons plus the add button each get a highlight.
            assert!(glossy > flat + 10 * 4, "{style:?}: {glossy} vs {flat}");
            looks.push(glossy);
        }
        looks.sort();
        looks.dedup();
        assert_eq!(looks.len(), 6, "the six styles are built differently");
    }

    /// How long a whole frame takes with each look, once the gloss is cached.
    /// Run with `cargo test frame_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn frame_timing() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        for gloss in [
            None,
            Some(crate::models::GlossStyle::Aqua),
            Some(crate::models::GlossStyle::Orb),
            Some(crate::models::GlossStyle::Vista),
            Some(crate::models::GlossStyle::Visor),
        ] {
            let ctx = egui::Context::default();
            icons::install(&ctx);
            let mut app = test_app("frame-timing");
            app.settings.theme = ThemeChoice::Dark;
            theme::apply(
                &ctx,
                Some(Theme {
                    gloss,
                    ..Theme::dark()
                }),
            );
            app.theme_dirty = false;
            let start = std::time::Instant::now();
            draw_frame(&ctx, &mut app, window);
            let first = start.elapsed();
            let start = std::time::Instant::now();
            let frames = 30;
            for _ in 0..frames {
                draw_frame(&ctx, &mut app, window);
            }
            println!(
                "{gloss:?}: first frame {first:?}, later frames {:?}",
                start.elapsed() / frames
            );
        }
    }

    #[test]
    fn the_glossy_add_button_still_lines_up_with_the_search_box() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        theme::apply(
            &ctx,
            Some(Theme {
                gloss: Some(crate::models::GlossStyle::Glass),
                ..Theme::dark()
            }),
        );
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let mut query = String::new();
        let mut rects = None;
        let mut clicked = false;
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        // Two frames: the theme takes effect at the start of the next pass.
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let (search, add) = search_row(ui, &mut query, "Search", "Add");
                    rects = Some((search.rect, add.rect));
                    clicked |= add.clicked();
                });
            });
            output.textures_delta.clear();
        }
        let (search, add) = rects.unwrap();
        assert_eq!(add.height(), SEARCH_ROW_HEIGHT);
        assert_eq!(add.width(), ADD_BUTTON_WIDTH);
        assert!((search.top() - add.top()).abs() < 0.01);
        assert!((search.bottom() - add.bottom()).abs() < 0.01);
        assert!(!clicked);
    }
    /// The panel color egui currently draws with.
    fn panel_color(ctx: &egui::Context) -> [u8; 3] {
        let color = ctx.global_style().visuals.panel_fill;
        [color.r(), color.g(), color.b()]
    }

    #[test]
    fn switching_themes_changes_the_colors_smoothly() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("transition");

        // The first theme is simply there, no animation at startup.
        app.settings.theme = ThemeChoice::Dark;
        draw_frame(&ctx, &mut app, window);
        assert!(app.theme_transition.is_none());
        assert_eq!(panel_color(&ctx), Theme::dark().panel);

        // Switching to another theme starts at the old colors...
        app.settings.theme = ThemeChoice::File("midnight".into());
        app.theme_dirty = true;
        draw_frame(&ctx, &mut app, window);
        assert!(app.theme_transition.is_some());
        assert_eq!(panel_color(&ctx), Theme::dark().panel);

        // ...moves through colors in between, one step at a time...
        let midnight = app.active_theme().unwrap().panel;
        assert_ne!(midnight, Theme::dark().panel);
        let mut seen = Vec::new();
        for _ in 0..6 {
            draw_frame(&ctx, &mut app, window);
            seen.push(panel_color(&ctx));
        }
        let blue = |color: [u8; 3]| color[2];
        assert!(
            seen.windows(2).all(|pair| blue(pair[0]) <= blue(pair[1])),
            "{seen:?}"
        );
        assert!(
            seen.iter()
                .any(|color| *color != Theme::dark().panel && *color != midnight),
            "some frames are in between: {seen:?}"
        );

        // ...and ends exactly on the new theme.
        assert_eq!(*seen.last().unwrap(), midnight);
        assert!(app.theme_transition.is_none());
        assert_eq!(app.shown_theme, app.active_theme());
    }

    #[test]
    fn the_window_keeps_redrawing_while_a_theme_changes_and_then_stops() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("transition-repaint");
        app.settings.theme = ThemeChoice::Dark;
        draw_frame(&ctx, &mut app, window);

        let redraw_wanted = |app: &mut MediaTrackerApp| {
            let input = egui::RawInput {
                screen_rect: Some(window),
                time: Some(ctx.cumulative_pass_nr() as f64 * 0.1),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest());
            });
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                == std::time::Duration::ZERO
        };

        app.settings.theme = ThemeChoice::Light;
        app.theme_dirty = true;
        assert!(redraw_wanted(&mut app), "the first step of the change");
        assert!(redraw_wanted(&mut app), "and the next");
        for _ in 0..6 {
            redraw_wanted(&mut app);
        }
        assert!(app.theme_transition.is_none());
        assert!(
            !redraw_wanted(&mut app),
            "nothing moves any more: no redraw needed"
        );
    }

    #[test]
    fn nothing_animates_when_the_theme_does_not_really_change() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("no-transition");
        app.settings.theme = ThemeChoice::Dark;
        draw_frame(&ctx, &mut app, window);

        // For example after changing the language: same theme, marked dirty.
        app.theme_dirty = true;
        draw_frame(&ctx, &mut app, window);
        assert!(app.theme_transition.is_none());

        // The system theme looks the same as before when nothing else changed.
        app.settings.theme = ThemeChoice::System;
        app.theme_dirty = true;
        draw_frame(&ctx, &mut app, window);
        assert!(
            app.theme_transition.is_some(),
            "dark theme to system look is a change"
        );
        for _ in 0..6 {
            draw_frame(&ctx, &mut app, window);
        }
        assert!(app.theme_transition.is_none());
        app.theme_dirty = true;
        draw_frame(&ctx, &mut app, window);
        assert!(app.theme_transition.is_none());
    }

    #[test]
    fn changing_the_theme_again_halfway_continues_from_what_is_on_screen() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut app = test_app("transition-interrupted");
        app.settings.theme = ThemeChoice::Dark;
        draw_frame(&ctx, &mut app, window);

        app.settings.theme = ThemeChoice::Light;
        app.theme_dirty = true;
        for _ in 0..3 {
            draw_frame(&ctx, &mut app, window);
        }
        let on_screen = panel_color(&ctx);
        assert_ne!(on_screen, Theme::dark().panel);
        assert_ne!(on_screen, Theme::light().panel);

        // Turn back to Dark: no jump, it starts from the colors on screen.
        app.settings.theme = ThemeChoice::Dark;
        app.theme_dirty = true;
        draw_frame(&ctx, &mut app, window);
        assert_eq!(panel_color(&ctx), on_screen);
        for _ in 0..6 {
            draw_frame(&ctx, &mut app, window);
        }
        assert_eq!(panel_color(&ctx), Theme::dark().panel);
    }
}
