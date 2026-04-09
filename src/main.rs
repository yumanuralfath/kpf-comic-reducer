#[cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui::{self, IconData};
use kpf_comic_reducer::{YumanaApp, init_config};
use log::{error, info};

fn main() -> eframe::Result {
    env_logger::init();

    match init_config() {
        Ok(config) => {
            info!("Config siap: {:?}", config);
        }
        Err(e) => {
            error!("Error: {}", e);
        }
    }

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
        Box::new(|_cc| Ok(Box::<YumanaApp>::default())),
    )
}
