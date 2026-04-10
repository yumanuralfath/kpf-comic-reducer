use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;

mod core;
mod pipeline;
mod ui;

use core::Config;
pub use core::init_config;
pub use pipeline::compress_image;
use pipeline::{FileStatus, ProgressEvent, make_channel, run_pipeline};
use ui::file_list::FileEntry;
use ui::{FileListPanel, show_drop_overlay};

pub struct YumanaApp {
    entries: Vec<FileEntry>,
    rx: Option<crossbeam_channel::Receiver<ProgressEvent>>,
    is_running: bool,
    config: Option<Config>,
    config_error: Option<String>,
    quality: u8,
    last_error: Option<String>,

    // Panel log
    log_messages: Vec<String>,
    show_log: bool,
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
            log_messages: Vec::new(),
            show_log: false,
        }
    }
}

impl eframe::App for YumanaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_progress();

        if self.is_running {
            ui.ctx().request_repaint();
        }

        // Drop files
        ui.input(|i| {
            if !i.raw.dropped_files.is_empty() {
                for f in &i.raw.dropped_files {
                    if let Some(path) = &f.path {
                        self.add_file(path.clone());
                    }
                }
            }
        });

        self.render_top_bar(ui);
        self.render_main(ui);

        show_drop_overlay(ui.ctx());
    }
}

impl YumanaApp {
    fn poll_progress(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(event) = rx.try_recv() {
                match event {
                    ProgressEvent::Status { path, status } => {
                        if let Some(entry) = self.entries.iter_mut().find(|e| e.path == path) {
                            entry.status = status;
                        }
                    }
                    ProgressEvent::Log(msg) => {
                        self.log_messages.push(msg);
                        // Batasi jumlah log agar tidak membengkak
                        if self.log_messages.len() > 1000 {
                            self.log_messages.drain(0..500);
                        }
                    }
                }
            }

            if self.entries.iter().all(|e| e.status.is_finished()) {
                self.is_running = false;
            }
        }
    }

    fn add_file(&mut self, path: PathBuf) {
        if self.entries.iter().any(|e| e.path == path) {
            return;
        }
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
        self.log_messages.clear(); // opsional: clear log setiap mulai baru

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

                    // Toggle log
                    let log_btn_text = if self.show_log {
                        "📋 Log (sembunyikan)"
                    } else {
                        "📋 Log"
                    };
                    if ui.button(RichText::new(log_btn_text).size(13.0)).clicked() {
                        self.show_log = !self.show_log;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);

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
        // Panel log (kanan)
        if self.show_log {
            egui::Panel::right("log_panel")
                .default_size(320.0)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgba_premultiplied(18, 18, 30, 255))
                        .inner_margin(egui::Margin::same(8)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading(
                            RichText::new("Log Proses")
                                .size(14.0)
                                .color(Color32::from_gray(220)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("🗑 Bersihkan").clicked() {
                                self.log_messages.clear();
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for msg in &self.log_messages {
                                ui.label(
                                    RichText::new(msg).size(12.0).color(Color32::from_gray(200)),
                                );
                            }
                        });
                });
        }

        // Bottom bar – tombol proses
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

        // Area tengah – daftar file
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(15, 15, 25, 255))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show_inside(ui, |ui| {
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
