use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;

use crate::pipeline::FileStatus;

pub struct FileEntry {
    pub path: PathBuf,
    pub status: FileStatus,
}

impl FileEntry {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            status: FileStatus::Queued,
        }
    }

    pub fn filename(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

pub struct FileListPanel;

impl FileListPanel {
    pub fn show(ui: &mut egui::Ui, entries: &[FileEntry]) {
        if entries.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Pilih file KPF atau seret ke sini")
                        .color(Color32::from_gray(100))
                        .size(15.0),
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for entry in entries {
                    Self::show_entry(ui, entry);
                }
            });
    }

    fn show_entry(ui: &mut egui::Ui, entry: &FileEntry) {
        let (status_color, bg_color) = status_colors(&entry.status);

        let frame = egui::Frame::new()
            .fill(bg_color)
            .inner_margin(egui::Margin::symmetric(12, 10))
            .corner_radius(6);

        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Baris atas: nama file + status label
            ui.horizontal(|ui| {
                let icon = status_icon(&entry.status);
                ui.label(RichText::new(icon).size(14.0).color(status_color));

                ui.label(
                    RichText::new(entry.filename())
                        .size(13.0)
                        .color(Color32::from_gray(220)),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(entry.status.label())
                            .size(11.0)
                            .color(status_color),
                    );
                });
            });

            let progress = entry.status.progress();
            if progress > 0.0 && !matches!(entry.status, FileStatus::Error(_)) {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    // Progress bar
                    let bar_rect = ui.available_rect_before_wrap();
                    let bar_height = 3.0;
                    let bar_rect = egui::Rect::from_min_size(
                        bar_rect.min,
                        egui::vec2(bar_rect.width() - 50.0, bar_height), // sisakan ruang untuk label
                    );

                    // Background track
                    ui.painter().rect_filled(
                        bar_rect,
                        1.5,
                        Color32::from_rgba_premultiplied(255, 255, 255, 20),
                    );

                    // Fill
                    let fill_rect = egui::Rect::from_min_size(
                        bar_rect.min,
                        egui::vec2(bar_rect.width() * progress, bar_height),
                    );
                    let fill_color = if matches!(entry.status, FileStatus::Done) {
                        Color32::from_rgb(80, 200, 120)
                    } else {
                        Color32::from_rgb(80, 140, 255)
                    };
                    ui.painter().rect_filled(fill_rect, 1.5, fill_color);

                    ui.advance_cursor_after_rect(bar_rect);

                    // Label persentase
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.0}%", progress * 100.0))
                                .size(11.0)
                                .color(Color32::from_gray(180)),
                        );
                    });
                });
            }
        });
    }
}

fn status_colors(status: &FileStatus) -> (Color32, Color32) {
    match status {
        FileStatus::Queued => (
            Color32::from_gray(130),
            Color32::from_rgba_premultiplied(255, 255, 255, 8),
        ),
        FileStatus::Done => (
            Color32::from_rgb(80, 200, 120),
            Color32::from_rgba_premultiplied(80, 200, 120, 18),
        ),
        FileStatus::Error(_) => (
            Color32::from_rgb(240, 80, 80),
            Color32::from_rgba_premultiplied(240, 80, 80, 18),
        ),
        _ => (
            Color32::from_rgb(80, 150, 255),
            Color32::from_rgba_premultiplied(80, 140, 255, 14),
        ),
    }
}

fn status_icon(status: &FileStatus) -> &'static str {
    match status {
        FileStatus::Queued => "○",
        FileStatus::Extracting => "⬇",
        FileStatus::CompressingImages { .. } => "⟳",
        FileStatus::Repacking => "⬆",
        FileStatus::Converting => "⚙",
        FileStatus::Done => "✓",
        FileStatus::Error(_) => "✗",
    }
}
