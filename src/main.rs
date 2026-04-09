use eframe::egui::{self, IconData};
use kpf_comic_reducer::YumanaApp;

#[cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    env_logger::init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 300.0])
            .with_title("KPF Comic Reducer")
            .with_maximize_button(true)
            .with_icon(IconData::default())
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "KPF Comic Reducer",
        options,
        Box::new(|_cc| Ok(Box::<app::YumanaApp>::default())),
    )
}
