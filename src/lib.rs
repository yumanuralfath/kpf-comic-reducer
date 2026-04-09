use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;

mod core;
mod pipeline;
mod ui;

use core::Config;
pub use core::init_config;
use pipeline::{FileStatus, ProgressEvent, make_channel, run_pipeline};
use ui::file_list::FileEntry;
use ui::{FileListPanel, show_drop_overlay};

// ── App state ─────────────────────────────────────────────────────────────────

pub struct YumanaApp {
    // Daftar file yang dipilih / di-drop
    entries: Vec<FileEntry>,

    // Channel dari pipeline thread
    rx: Option<crossbeam_channel::Receiver<ProgressEvent>>,

    // Apakah pipeline sedang berjalan
    is_running: bool,

    // Config (calibre path)
    config: Option<Config>,
    config_error: Option<String>,

    // Setting kualitas JPEG (50–95)
    quality: u8,

    // Pesan error umum
    last_error: Option<String>,
}

impl Default for YumanaApp {
    fn default() -> Self {
        let (config, config_error) = match init_config() {
            Ok(c) => (Some(c), None),
            Err(e) => (None, Some(e)),
        };

        Self {
            entries: Vec::new(),
            rx: None,
            is_running: false,
            config,
            config_error,
            quality: 75,
            last_error: None,
        }
    }
}

impl eframe::App for YumanaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Terima update dari pipeline thread
        self.poll_progress();

        // Request repaint terus kalau ada yang berjalan
        if self.is_running {
            ui.ctx().request_repaint();
        }

        // Kumpulkan drop events
        ui.input(|i| {
            if !i.raw.dropped_files.is_empty() {
                for f in &i.raw.dropped_files {
                    if let Some(path) = &f.path {
                        self.add_file(path.clone());
                    }
                }
            }
        });

        // Render UI
        self.render_top_bar(ui);
        self.render_main(ui);

        // Overlay drag
        show_drop_overlay(ui.ctx());
    }
}

impl YumanaApp {
    fn poll_progress(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(event) = rx.try_recv() {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.path == event.path) {
                    entry.status = event.status;
                }
            }

            // Cek apakah semua selesai
            if self.entries.iter().all(|e| e.status.is_finished()) {
                self.is_running = false;
            }
        }
    }

    fn add_file(&mut self, path: PathBuf) {
        // Jangan duplikat
        if self.entries.iter().any(|e| e.path == path) {
            return;
        }
        // Hanya terima .kpf
        if path.extension().and_then(|e| e.to_str()) == Some("kpf") {
            self.entries.push(FileEntry::new(path));
        }
    }

    fn start_pipeline(&mut self) {
        if self.is_running {
            return;
        }
        let config = match &self.config {
            Some(c) => c.clone(),
            None => {
                self.last_error = Some("Calibre belum dikonfigurasi.".into());
                return;
            }
        };

        // Reset status queued
        for entry in &mut self.entries {
            if entry.status.is_finished() {
                // biarkan yang sudah selesai
            } else {
                entry.status = FileStatus::Queued;
            }
        }

        let pending: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|e| !matches!(e.status, FileStatus::Done))
            .map(|e| e.path.clone())
            .collect();

        if pending.is_empty() {
            return;
        }

        let (tx, rx) = make_channel();
        self.rx = Some(rx);
        self.is_running = true;
        self.last_error = None;

        run_pipeline(pending, self.quality, tx, config.calibre_path);
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui) {
        let bar_color = Color32::from_rgba_premultiplied(20, 20, 35, 255);

        egui::Panel::top("top_bar")
            .exact_size(52.0)
            .frame(egui::Frame::new().fill(bar_color))
            .show_inside(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);

                    // Logo/title
                    ui.label(
                        RichText::new("KPF")
                            .size(20.0)
                            .color(Color32::from_rgb(80, 140, 255))
                            .strong(),
                    );
                    ui.label(
                        RichText::new(" Comic Reducer")
                            .size(16.0)
                            .color(Color32::from_gray(180)),
                    );

                    ui.add_space(16.0);
                    ui.separator();
                    ui.add_space(16.0);

                    // Tombol open file
                    if ui
                        .add_enabled(
                            !self.is_running,
                            egui::Button::new(RichText::new("+ Pilih File KPF").size(13.0)),
                        )
                        .clicked()
                        && let Some(paths) = rfd::FileDialog::new()
                            .add_filter("KPF files", &["kpf"])
                            .pick_files()
                    {
                        for p in paths {
                            self.add_file(p);
                        }
                    }

                    // Tombol clear
                    if !self.entries.is_empty()
                        && !self.is_running
                        && ui
                            .button(
                                RichText::new("Hapus Semua")
                                    .size(13.0)
                                    .color(Color32::from_gray(160)),
                            )
                            .clicked()
                    {
                        self.entries.clear();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);

                        // Quality slider
                        ui.label(
                            RichText::new(format!("Kualitas: {}%", self.quality))
                                .size(12.0)
                                .color(Color32::from_gray(160)),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.quality, 50..=95)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                    });
                });
            });
    }

    fn render_main(&mut self, ui: &mut egui::Ui) {
        // Bottom bar — tombol proses
        egui::Panel::bottom("bottom_bar")
            .exact_size(56.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(20, 20, 35, 255))
                    .inner_margin(egui::Margin::symmetric(16, 0)),
            )
            .show_inside(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    self.render_bottom_content(ui);
                });
            });

        // Area tengah — daftar file
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(15, 15, 25, 255))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show_inside(ui, |ui| {
                // Warning calibre
                if let Some(err) = &self.config_error.clone() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("⚠ {err}"))
                                .size(12.0)
                                .color(Color32::from_rgb(255, 180, 50)),
                        );
                    });
                    ui.add_space(6.0);
                }

                // Error umum
                if let Some(err) = &self.last_error.clone() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("✗ {err}"))
                                .size(12.0)
                                .color(Color32::from_rgb(240, 80, 80)),
                        );
                        if ui.small_button("✕").clicked() {
                            self.last_error = None;
                        }
                    });
                    ui.add_space(6.0);
                }

                FileListPanel::show(ui, &self.entries);
            });
    }

    fn render_bottom_content(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Statistik
            let total = self.entries.len();
            let done = self
                .entries
                .iter()
                .filter(|e| matches!(e.status, FileStatus::Done))
                .count();
            let errors = self
                .entries
                .iter()
                .filter(|e| matches!(e.status, FileStatus::Error(_)))
                .count();

            if total > 0 {
                ui.label(
                    RichText::new(format!("{done}/{total} selesai"))
                        .size(12.0)
                        .color(Color32::from_gray(150)),
                );
                if errors > 0 {
                    ui.label(
                        RichText::new(format!("  {errors} error"))
                            .size(12.0)
                            .color(Color32::from_rgb(240, 80, 80)),
                    );
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_start =
                    !self.is_running && !self.entries.is_empty() && self.config.is_some();

                let btn_text = if self.is_running {
                    "⟳  Memproses…"
                } else {
                    "▶  Mulai Konversi"
                };

                let btn =
                    egui::Button::new(RichText::new(btn_text).size(14.0).color(if can_start {
                        Color32::WHITE
                    } else {
                        Color32::from_gray(120)
                    }))
                    .fill(if can_start {
                        Color32::from_rgb(50, 110, 230)
                    } else {
                        Color32::from_gray(40)
                    })
                    .min_size(egui::vec2(180.0, 36.0));

                if ui.add_enabled(can_start, btn).clicked() {
                    self.start_pipeline();
                }
            });
        });
    }
}
