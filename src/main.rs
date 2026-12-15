#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod models;
mod storage;
mod ui;

use app::MediaTrackerApp;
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
        Box::new(|cc| {
            ui::icons::install(&cc.egui_ctx);
            Ok(Box::new(MediaTrackerApp::new()))
        }),
    )
}
