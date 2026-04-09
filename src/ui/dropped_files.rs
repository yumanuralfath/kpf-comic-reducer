use eframe::egui;

/// Tampilkan daftar file yang sudah di-drop
pub fn show_dropped_file(ui: &mut egui::Ui, files: &[egui::DroppedFile]) {
    if files.is_empty() {
        ui.label("Drag and drop file ke sini...");
        return;
    }

    ui.group(|ui| {
        ui.label("📦 File yang di-drop:");
        ui.add_space(4.0);

        for file in files {
            let name = file_display_name(file);
            let meta = file_meta(file);

            ui.horizontal(|ui| {
                ui.label("•");
                ui.monospace(&name);
                if !meta.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("({})", meta))
                            .color(egui::Color32::GRAY)
                            .small(),
                    );
                }
            });
        }
    });
}

fn file_display_name(file: &egui::DroppedFile) -> String {
    if let Some(path) = &file.path {
        path.display().to_string()
    } else if file.name.is_empty() {
        "???".to_owned()
    } else {
        file.name.clone()
    }
}

fn file_meta(file: &egui::DroppedFile) -> String {
    let mut parts = vec![];
    if !file.mime.is_empty() {
        parts.push(format!("type: {}", file.mime));
    }
    if let Some(bytes) = &file.bytes {
        parts.push(format!("{} bytes", bytes.len()));
    }
    parts.join(", ")
}
