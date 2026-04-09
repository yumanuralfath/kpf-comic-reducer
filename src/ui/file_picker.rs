use eframe::egui;

/// Show file picker — support multiple files
pub fn show_open_file(ui: &mut egui::Ui, picked_paths: &mut Vec<String>) {
    ui.horizontal(|ui| {
        if ui.button("📂 Open file…").clicked()
            && let Some(paths) = rfd::FileDialog::new().pick_files()
        {
            *picked_paths = paths.iter().map(|p| p.display().to_string()).collect();
        }
    });

    if !picked_paths.is_empty() {
        ui.group(|ui| {
            ui.label("Picked files:");
            for path in picked_paths.iter() {
                ui.monospace(path);
            }
        });
    }
}

