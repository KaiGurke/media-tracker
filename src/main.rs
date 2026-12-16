#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod background;
mod game_info;
mod i18n;
mod models;
mod storage;
mod themes;
mod ui;

use app::MediaTrackerApp;
use eframe::egui;

/// The window opens at this size.
const START_SIZE: [f32; 2] = [900.0, 600.0];
/// The smallest size the window can be dragged to. Below this the entry rows
/// run into their buttons and the add/edit dialog no longer fits.
const MIN_SIZE: [f32; 2] = [800.0, 600.0];

const _: () = assert!(START_SIZE[0] >= MIN_SIZE[0] && START_SIZE[1] >= MIN_SIZE[1]);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(START_SIZE)
            .with_min_inner_size(MIN_SIZE)
            .with_title("Media Tracker"),
        ..Default::default()
    };

    eframe::run_native(
        "Media Tracker",
        options,
        Box::new(|cc| {
            ui::icons::install(&cc.egui_ctx);
            Ok(Box::new(MediaTrackerApp::new()))
        }),
    )
}
