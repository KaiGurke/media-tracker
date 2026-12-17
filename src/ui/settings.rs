//! The Settings page: language, theme and media folder.

use std::path::Path;

use eframe::egui;

use crate::i18n::{t, Text};
use crate::models::{Language, Settings, ThemeChoice};
use crate::themes::ThemeLibrary;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;

/// What happened on the Settings page this frame.
#[derive(Default)]
pub struct SettingsOutcome {
    /// Any setting changed (and should be saved).
    pub changed: bool,
    /// The language or theme changed (theme must be re-applied).
    pub theme_changed: bool,
    /// The user is still typing in a text box, so saving can wait.
    pub editing_text: bool,
    /// The user asked to read the themes folder again.
    pub reload_themes: bool,
    /// Something went wrong that the user should be told about.
    pub error: Option<String>,
}

/// The name of a theme choice in the theme list.
fn choice_name(lang: Language, choice: &ThemeChoice, themes: &ThemeLibrary) -> String {
    match choice {
        ThemeChoice::System => t(lang, Text::ThemeSystem).to_string(),
        ThemeChoice::Dark => t(lang, Text::ThemeDark).to_string(),
        ThemeChoice::Light => t(lang, Text::ThemeLight).to_string(),
        ThemeChoice::File(id) => match themes.get(id) {
            Some(entry) => entry.name.clone(),
            None => format!("{id} ({})", t(lang, Text::ThemeFileMissing)),
        },
    }
}

/// Opens `dir` in the system's file manager, creating it first if needed.
/// Returns a message if that did not work.
fn open_folder(dir: &Path) -> Option<String> {
    std::fs::create_dir_all(dir)
        .and_then(|()| open::that(dir))
        .err()
        .map(|e| format!("Could not open the folder {}: {e}", dir.display()))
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
    themes: &ThemeLibrary,
    image_problems: &[String],
    data_path: &Path,
    settings_path: &Path,
) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    let lang = settings.language;

    // Language
    section(ui, Icon::Languages, t(lang, Text::Language));
    let mut language = settings.language;
    theme::dropdown(ui, |ui| {
        egui::ComboBox::from_id_salt("settings_language")
            .selected_text(language.native_name())
            .show_ui(ui, |ui| {
                for option in Language::all() {
                    ui.selectable_value(&mut language, option, option.native_name());
                }
            });
    });
    if language != settings.language {
        settings.language = language;
        outcome.changed = true;
    }

    // Theme
    section(ui, Icon::Palette, t(lang, Text::Theme));
    let mut choice = settings.theme.clone();
    ui.horizontal(|ui| {
        theme::dropdown(ui, |ui| {
            egui::ComboBox::from_id_salt("settings_theme")
                .selected_text(choice_name(lang, &choice, themes))
                .show_ui(ui, |ui| {
                    for built_in in [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light] {
                        let name = choice_name(lang, &built_in, themes);
                        ui.selectable_value(&mut choice, built_in, name);
                    }
                    if !themes.themes.is_empty() {
                        ui.separator();
                    }
                    for entry in &themes.themes {
                        ui.selectable_value(
                            &mut choice,
                            ThemeChoice::File(entry.id.clone()),
                            &entry.name,
                        );
                    }
                });
        });

        if ui
            .add(icons::button(
                Icon::FolderOpen,
                t(lang, Text::OpenThemesFolder),
            ))
            .on_hover_text(t(lang, Text::OpenThemesFolderTooltip))
            .clicked()
        {
            outcome.error = open_folder(&themes.dir);
        }
        if ui
            .add(icons::button(Icon::RefreshCw, t(lang, Text::ReloadThemes)))
            .on_hover_text(t(lang, Text::ReloadThemesTooltip))
            .clicked()
        {
            outcome.reload_themes = true;
        }
    });
    if choice != settings.theme {
        settings.theme = choice;
        outcome.changed = true;
        outcome.theme_changed = true;
    }
    ui.add_space(2.0);
    ui.weak(t(lang, Text::ThemesHelp));

    if !themes.problems.is_empty() {
        ui.add_space(6.0);
        ui.colored_label(
            egui::Color32::YELLOW,
            icons::with_text(Icon::TriangleAlert, t(lang, Text::ThemeProblems)),
        );
        for problem in &themes.problems {
            ui.weak(problem);
        }
    }
    if !image_problems.is_empty() {
        ui.add_space(6.0);
        ui.colored_label(
            egui::Color32::YELLOW,
            icons::with_text(Icon::TriangleAlert, t(lang, Text::ThemeImageProblems)),
        );
        for problem in image_problems {
            ui.weak(problem);
        }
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
    ui.add_space(6.0);
    ui.label(t(lang, Text::ThemesLoadedFrom));
    ui.monospace(themes.dir.display().to_string());

    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Theme;
    use crate::themes::ThemeEntry;

    fn library() -> ThemeLibrary {
        let mut library = ThemeLibrary::default();
        library.dir = "/data/themes".into();
        library.themes = vec![ThemeEntry {
            id: "sunset".into(),
            name: "Sunset Glow".into(),
            theme: Theme::dark(),
            backgrounds: Default::default(),
        }];
        library.problems = vec!["broken.json: expected value at line 1 column 2".into()];
        library
    }

    #[test]
    fn theme_names_in_the_list() {
        let themes = library();
        let name = |choice| choice_name(Language::English, &choice, &themes);
        assert_eq!(name(ThemeChoice::System), "System");
        assert_eq!(name(ThemeChoice::Dark), "Dark");
        assert_eq!(name(ThemeChoice::File("sunset".into())), "Sunset Glow");
        assert_eq!(
            name(ThemeChoice::File("gone".into())),
            "gone (file not found)"
        );
    }

    #[test]
    fn the_settings_page_draws_with_custom_themes_and_problems() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut settings = Settings {
            theme: ThemeChoice::File("sunset".into()),
            ..Settings::default()
        };
        let themes = library();
        let mut outcome = None;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                outcome = Some(show_settings(
                    ui,
                    &mut settings,
                    &themes,
                    &["xp.json: image \"bliss.jpg\" not found".to_string()],
                    Path::new("/data/entries.json"),
                    Path::new("/data/settings.json"),
                ));
            },
        );
        output.textures_delta.clear();
        let outcome = outcome.unwrap();
        // Drawing alone changes nothing.
        assert!(!outcome.changed && !outcome.theme_changed && !outcome.reload_themes);
        assert!(outcome.error.is_none());
        assert_eq!(settings.theme, ThemeChoice::File("sunset".into()));
    }
}
