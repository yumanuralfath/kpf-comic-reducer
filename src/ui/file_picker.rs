use eframe::egui;

/// Show file picker with show path
pub fn show_open_file(ui: &mut egui::Ui, picked_path: &mut Option<String>) {
    ui.horizontal(|ui| {
        if ui.button("📂 Open file…").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_file()
        {
            *picked_path = Some(path.display().to_string());
        }
        if let Some(path) = picked_path.as_deref() {
            ui.label("Picked:");
            ui.monospace(path);
        }
    });
}
