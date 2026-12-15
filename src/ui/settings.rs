//! The Settings page: language, theme and media folder.

use std::path::Path;

use eframe::egui;

use crate::i18n::{t, Text};
use crate::models::{Language, Settings, ThemePreset};
use crate::ui::icons::{self, Icon};

/// What happened on the Settings page this frame.
#[derive(Default)]
pub struct SettingsOutcome {
    /// Any setting changed (and should be saved).
    pub changed: bool,
    /// The language or theme changed (theme must be re-applied).
    pub theme_changed: bool,
    /// The user is still typing in a text box, so saving can wait.
    pub editing_text: bool,
}

fn preset_name(lang: Language, preset: ThemePreset) -> &'static str {
    match preset {
        ThemePreset::System => t(lang, Text::ThemeSystem),
        ThemePreset::Dark => t(lang, Text::ThemeDark),
        ThemePreset::Light => t(lang, Text::ThemeLight),
        ThemePreset::Midnight => t(lang, Text::ThemeMidnight),
        ThemePreset::Forest => t(lang, Text::ThemeForest),
        ThemePreset::Custom => t(lang, Text::ThemeCustom),
    }
}

fn section(ui: &mut egui::Ui, icon: Icon, title: &str) {
    ui.add_space(12.0);
    icons::heading_label(ui, icon, title, 15.0);
    ui.separator();
    ui.add_space(4.0);
}

/// Draws the settings and edits `settings` in place.
pub fn show_settings(
    ui: &mut egui::Ui,
    settings: &mut Settings,
    data_path: &Path,
    settings_path: &Path,
) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    let lang = settings.language;

    // Language
    section(ui, Icon::Languages, t(lang, Text::Language));
    let mut language = settings.language;
    egui::ComboBox::from_id_salt("settings_language")
        .selected_text(language.native_name())
        .show_ui(ui, |ui| {
            for option in Language::all() {
                ui.selectable_value(&mut language, option, option.native_name());
            }
        });
    if language != settings.language {
        settings.language = language;
        outcome.changed = true;
    }

    // Theme
    section(ui, Icon::Palette, t(lang, Text::Theme));
    let mut preset = settings.theme_preset;
    egui::ComboBox::from_id_salt("settings_theme")
        .selected_text(preset_name(lang, preset))
        .show_ui(ui, |ui| {
            for option in ThemePreset::all() {
                ui.selectable_value(&mut preset, option, preset_name(lang, option));
            }
        });
    if preset != settings.theme_preset {
        settings.select_preset(preset);
        outcome.changed = true;
        outcome.theme_changed = true;
    }

    // The system theme has no colors of its own to edit.
    if settings.theme_preset != ThemePreset::System {
        ui.add_space(6.0);
        let mut theme = settings.custom_theme;

        ui.horizontal(|ui| {
            ui.label(t(lang, Text::BaseStyle));
            ui.selectable_value(&mut theme.dark, true, t(lang, Text::ThemeDark));
            ui.selectable_value(&mut theme.dark, false, t(lang, Text::ThemeLight));
        });
        egui::Grid::new("theme_colors")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(t(lang, Text::PanelColor));
                ui.color_edit_button_srgb(&mut theme.panel);
                ui.end_row();

                ui.label(t(lang, Text::PageColor));
                ui.color_edit_button_srgb(&mut theme.page);
                ui.end_row();

                ui.label(t(lang, Text::TextColor));
                ui.color_edit_button_srgb(&mut theme.text);
                ui.end_row();

                ui.label(t(lang, Text::AccentColor));
                ui.color_edit_button_srgb(&mut theme.accent);
                ui.end_row();

                ui.label(t(lang, Text::AccentColorEnd));
                ui.color_edit_button_srgb(&mut theme.accent_end);
                ui.end_row();
            });

        if theme != settings.custom_theme {
            settings.custom_theme = theme;
            settings.theme_preset = ThemePreset::Custom;
            outcome.changed = true;
            outcome.theme_changed = true;
        }
        ui.add_space(2.0);
        ui.weak(t(lang, Text::ThemeEditHint));
    }

    // Media folder
    section(ui, Icon::FolderOpen, t(lang, Text::MediaFolder));
    ui.weak(t(lang, Text::MediaFolderHelp));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let mut folder = settings.media_dir.clone().unwrap_or_default();
        let response = ui.add(
            egui::TextEdit::singleline(&mut folder)
                .desired_width(320.0)
                .hint_text(t(lang, Text::NoFolder)),
        );
        if response.changed() {
            settings.media_dir = (!folder.trim().is_empty()).then_some(folder);
            outcome.changed = true;
        }
        outcome.editing_text = response.has_focus();

        if ui
            .add(icons::button(Icon::FolderOpen, t(lang, Text::ChooseFolder)))
            .clicked()
        {
            let mut dialog = rfd::FileDialog::new();
            if let Some(dir) = settings.media_dir_path().filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(picked) = dialog.pick_folder() {
                settings.media_dir = Some(picked.to_string_lossy().into_owned());
                outcome.changed = true;
            }
        }
    });

    // Where things are stored
    section(ui, Icon::Database, t(lang, Text::Data));
    ui.label(t(lang, Text::SettingsSavedTo));
    ui.monospace(data_path.display().to_string());
    ui.add_space(6.0);
    ui.label(t(lang, Text::SettingsFileLocation));
    ui.monospace(settings_path.display().to_string());

    outcome
}
