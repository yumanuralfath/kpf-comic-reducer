use eframe::egui::{self, Align2, Color32, Id, LayerId, Order, TextStyle};
use egui::StrokeKind;
use std::fmt::Write;

pub fn show_drop_overlay(ctx: &egui::Context) {
    let is_hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if !is_hovering {
        return;
    }

    let text = ctx.input(|i| {
        let mut text = "Lepas file KPF di sini\n".to_owned();
        for file in &i.raw.hovered_files {
            let label = if let Some(path) = &file.path {
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string())
            } else if file.mime.is_empty() {
                "???".to_owned()
            } else {
                file.mime.clone()
            };
            write!(text, "\n  {label}").ok();
        }
        text
    });

    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop_overlay")));
    let rect = ctx.content_rect();

    painter.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(10, 10, 20, 210));
    painter.rect_stroke(
        rect.shrink(12.0),
        8.0,
        egui::Stroke::new(2.0, Color32::from_rgb(100, 160, 255)),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        TextStyle::Heading.resolve(&ctx.global_style()),
        Color32::from_rgb(180, 210, 255),
    );
}
