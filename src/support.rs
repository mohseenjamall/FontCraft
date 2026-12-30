//! The support window (InstaPay and Buy Me a Coffee) and the app picture (window icon).
use std::process::Command;

use eframe::egui::{self, RichText};

use crate::theme::{self, color};
use crate::widgets;

/// The only two addresses this window opens or copies.
pub const INSTAPAY_URL: &str = "https://ipn.eg/S/mohseenjamall/instapay/7NNkYX";
pub const COFFEE_URL: &str = "https://buymeacoffee.com/mohseenjamalll";
const QR: &[u8] = include_bytes!("../assets/instapay-qr.png");
const ART: &[u8] = include_bytes!("../assets/app-art.png");

/// The picture decoded to RGBA (256x256).
fn art() -> image::RgbaImage {
    image::load_from_memory_with_format(ART, image::ImageFormat::Png).expect("app-art.png is a valid PNG").to_rgba8()
}

pub fn app_icon() -> egui::IconData {
    let img = art();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

/// The picture for the top of the sidebar, small enough to stay sharp there.
pub fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let side = (28.0 * ctx.pixels_per_point()).round().max(28.0) as u32;
    let img = image::imageops::resize(&art(), side, side, image::imageops::FilterType::Lanczos3);
    let img = egui::ColorImage::from_rgba_unmultiplied([side as usize, side as usize], img.as_raw());
    ctx.load_texture("logo", img, egui::TextureOptions::LINEAR)
}

fn qr_image() -> egui::ColorImage {
    let img = image::load_from_memory_with_format(QR, image::ImageFormat::Png).expect("instapay-qr.png is a valid PNG");
    let img = img.to_rgba8();
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// Sharp edges, so a phone can read it at any size.
pub fn load_qr(ctx: &egui::Context) -> egui::TextureHandle {
    ctx.load_texture("instapay-qr", qr_image(), egui::TextureOptions::NEAREST)
}

/// The QR is 41 modules wide with its margin: 5 points each keeps every module the same size.
const QR_SIDE: f32 = 205.0;
const WIDTH: f32 = 300.0;

/// The window itself. Returns true when it should close; a failed link lands in `error`.
pub fn dialog(ctx: &egui::Context, qr: &egui::TextureHandle, error: &mut Option<String>) -> bool {
    let mut close = false;
    let copied_id = egui::Id::unique("support-copied");
    let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(20.0);
    let shown = egui::Modal::new(egui::Id::unique("support")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.horizontal(|ui| {
            ui.heading("Support FontCraft");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = widgets::paper_button(ui, "×").on_hover_text("Close").clicked();
            });
        });
        ui.label(RichText::new("FontCraft is free. If it helps your work, you can support it.").color(color::ink_dim()));
        ui.add_space(theme::space::M);

        widgets::paper_section_label(ui, "In Egypt: InstaPay");
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new((qr.id(), egui::vec2(QR_SIDE, QR_SIDE))).corner_radius(theme::radius::CARD));
            ui.label(RichText::new("Scan with your phone").size(theme::size::SECONDARY).color(color::ink_dim()));
        });
        ui.add_space(theme::space::S);
        let copied = ui.data(|d| d.get_temp::<bool>(copied_id)).unwrap_or(false);
        ui.columns(2, |columns| {
            columns[0].vertical_centered_justified(|ui| {
                if widgets::paper_button(ui, if copied { "Link copied" } else { "Copy link" }).clicked() {
                    ui.ctx().copy_text(INSTAPAY_URL.to_owned());
                    ui.data_mut(|d| d.insert_temp(copied_id, true));
                }
            });
            columns[1].vertical_centered_justified(|ui| {
                if widgets::paper_button(ui, "Open InstaPay").clicked() {
                    *error = open(INSTAPAY_URL).err();
                }
            });
        });
        ui.add_space(theme::space::M);
        ui.separator();
        ui.add_space(theme::space::S);

        widgets::paper_section_label(ui, "Anywhere else");
        ui.vertical_centered_justified(|ui| {
            if widgets::primary_button(ui, "Buy Me a Coffee").clicked() {
                *error = open(COFFEE_URL).err();
            }
        });
        if let Some(error) = error {
            ui.label(RichText::new(error.as_str()).color(color::danger()));
        }
    });
    close |= shown.should_close();
    if close {
        ctx.data_mut(|d| d.remove::<bool>(copied_id));
    }
    close
}

/// Opens one of the two support addresses in the default browser.
fn open(url: &'static str) -> Result<(), String> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener).arg(url).spawn().map(drop).map_err(|e| format!("couldn't open the page: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_addresses_are_the_owners() {
        assert_eq!(INSTAPAY_URL, concat!("https://ipn.eg/S/", "mohseenjamall/instapay/7NNkYX"));
        assert_eq!(COFFEE_URL, concat!("https://buymeacoffee.com/", "mohseenjamalll"));
        assert_eq!(qr_image().size, [328, 328]);
    }

    #[test]
    fn app_icon_is_256_square_rgba() {
        let icon = app_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }
}
