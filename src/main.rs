//! RackPlan — planification de baies informatiques.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cabling;
mod catalog;
mod catalog_data;
mod labels;
mod model;
mod photo;
mod render;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RackPlan")
            .with_inner_size([1500.0, 950.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .unwrap_or_default(),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "RackPlan",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
