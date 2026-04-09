use eframe::egui;
mod core;
mod ui;

pub use core::init_config;

#[derive(Default)]
pub struct YumanaApp {
    pub dropped_files: Vec<egui::DroppedFile>,
    pub picked_path: Vec<String>,
}

impl eframe::App for YumanaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.heading("📁 KPF COMIC REDUCER");
            ui.add_space(8.0);

            ui::show_open_file(ui, &mut self.picked_path);
            ui.add_space(8.0);
            ui::show_dropped_file(ui, &self.dropped_files);
        });

        ui::show_drop_overlay(ui.ctx());

        // Kumpulkan file yang di-drop
        ui.input(|i| {
            if !i.raw.dropped_files.is_empty() {
                self.dropped_files.clone_from(&i.raw.dropped_files);
            }
        });
    }
}
