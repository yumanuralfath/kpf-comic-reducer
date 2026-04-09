use eframe::egui::{self, Align2, Color32, Id, LayerId, Order, TextStyle};
use std::fmt::Write;

/// Tampilkan overlay gelap saat user hover file di atas window
pub fn show_drop_overlay(ctx: &egui::Context) {
    let is_hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if !is_hovering {
        return;
    }

    let text = ctx.input(|i| {
        let mut text = "Drop file di sini:\n".to_owned();
        for file in &i.raw.hovered_files {
            let label = if let Some(path) = &file.path {
                path.display().to_string()
            } else if file.mime.is_empty() {
                "???".to_owned()
            } else {
                file.mime.clone()
            };
            write!(text, "\n{label}").ok();
        }
        text
    });

    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop_overlay")));
    let rect = ctx.content_rect();

    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(180));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        TextStyle::Heading.resolve(&ctx.global_style()),
        Color32::WHITE,
    );
}
