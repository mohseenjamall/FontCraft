//! The support window (InstaPay and Buy Me a Coffee) and the app picture (window icon).
use std::process::Command;

use eframe::egui::{self, FontId, RichText, Stroke};

use crate::notice::{Fix, Notice};
use crate::thanks::{self, Thanks};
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

/// The QR is 41 modules wide with its margin: 5 points each keeps every module the same size.
const QR_SIDE: f32 = 205.0;
/// The two halves of the window: what it says, and how to pay.
const SAY: f32 = 360.0;
const GAP: f32 = 28.0;
const PAY: f32 = QR_SIDE + 25.0;
const HEIGHT: f32 = 360.0;

/// The support window while it is open.
pub struct Support {
    qr: egui::TextureHandle,
    thanks: Thanks,
    egypt: bool,
    copied: bool,
    /// The browser did not open.
    stopped: Option<Notice>,
    /// Buy Me a Coffee is open in the browser.
    done: bool,
}

/// What happened in the window this frame.
#[derive(Default)]
pub struct Used {
    pub close: bool,
    /// The person went for a way to pay.
    pub went: bool,
    pub link: Option<Fix>,
}

impl Support {
    pub fn new(ctx: &egui::Context) -> Self {
        // Sharp edges, so a phone can read it at any size.
        let qr = ctx.load_texture("instapay-qr", qr_image(), egui::TextureOptions::NEAREST);
        Self { qr, thanks: Thanks::new(ctx), egypt: crate::platform::in_egypt(), copied: false, stopped: None, done: false }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Used {
        if self.done { self.thank(ctx) } else { self.offer(ctx) }
    }

    /// Why to leave a tip, and how.
    fn offer(&mut self, ctx: &egui::Context) -> Used {
        let mut used = Used::default();
        let outside = widgets::window(ctx, "support", SAY + GAP + PAY, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(SAY + GAP + PAY, HEIGHT), egui::Sense::hover());
            let say = rect.with_max_x(rect.left() + SAY);
            let pay = rect.with_min_x(rect.right() - PAY);
            ui.painter().vline(pay.left(), rect.y_range(), Stroke::new(1.0, color::canvas_line()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(say), |ui| self.say(ui));
            let pay = egui::Rect::from_min_max(pay.min + egui::vec2(25.0, 28.0), pay.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pay), |ui| self.pay(ui, &mut used));
            used.close = widgets::close(ui, ui.scope_id().with("close support"), rect.right_top() + egui::vec2(-6.0, 4.0), "Close").clicked();
        });
        used.close |= outside;
        used
    }

    fn say(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        self.thanks.show(ui, rect.with_max_y(rect.top() + 112.0));
        ui.add_space(112.0 + 14.0);
        ui.label(RichText::new("If FontCraft helps\nyour work, say thanks").font(FontId::new(24.0, theme::medium())).color(color::ink()));
        ui.add_space(theme::space::M);
        let text = "It’s free. If you’d like to leave a tip, any amount helps me keep working on it.";
        ui.add(egui::Label::new(RichText::new(text).color(color::ink_dim())).wrap());
        const WIDE: f32 = 124.0;
        let top = rect.bottom() - thanks::signature_height(WIDE);
        let small = FontId::proportional(theme::size::SECONDARY);
        ui.painter().text(egui::pos2(rect.left(), top - 6.0), egui::Align2::LEFT_BOTTOM, "Made by", small, color::ink_dim());
        self.sign(ui, egui::pos2(rect.left(), top), WIDE);
    }

    fn sign(&mut self, ui: &mut egui::Ui, min: egui::Pos2, width: f32) {
        let rect = egui::Rect::from_min_size(min, egui::vec2(width, thanks::signature_height(width)));
        let named = ui.interact(rect, ui.scope_id().with("signature"), egui::Sense::hover());
        named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Mohsen"));
        self.thanks.sign(ui, min, width);
    }

    fn pay(&mut self, ui: &mut egui::Ui, used: &mut Used) {
        let labels = ["In Egypt".to_owned(), "Elsewhere".to_owned()];
        if let Some(i) = widgets::tabs_across(ui, &labels, usize::from(!self.egypt), QR_SIDE) {
            self.egypt = i == 0;
            self.stopped = None;
        }
        ui.add_space(10.0);
        let wide = egui::vec2(QR_SIDE, 28.0);
        let across = egui::Layout::top_down_justified(egui::Align::Center);
        if self.egypt {
            ui.add(egui::Image::new((self.qr.id(), egui::Vec2::splat(QR_SIDE))).corner_radius(theme::radius::CONTROL).alt_text("InstaPay QR code"));
            ui.add_space(10.0);
            ui.add(egui::Label::new(RichText::new("Scan with your phone to pay with InstaPay.").size(theme::size::SECONDARY).color(color::ink_dim())).wrap());
            ui.add_space(10.0);
            ui.allocate_ui_with_layout(wide, across, |ui| {
                if widgets::paper_button(ui, if self.copied { "Link copied" } else { "Copy InstaPay link" }).clicked() {
                    ui.ctx().copy_text(INSTAPAY_URL.to_owned());
                    self.copied = true;
                    used.went = true;
                }
            });
            return;
        }
        let (card, _) = ui.allocate_exact_size(egui::Vec2::splat(QR_SIDE), egui::Sense::hover());
        ui.painter().rect_stroke(card, theme::radius::CONTROL, Stroke::new(1.0, color::canvas_line()), egui::StrokeKind::Inside);
        let (text, tint) = match &self.stopped {
            Some(stopped) => (stopped.text.as_str(), color::danger()),
            None => ("Buy Me a Coffee opens in your browser. You choose the amount there.", color::ink_dim()),
        };
        let galley = ui.painter().layout(text.to_owned(), FontId::proportional(theme::size::BODY), tint, QR_SIDE - 32.0);
        let words = egui::Rect::from_center_size(card.center(), egui::vec2(QR_SIDE - 32.0, galley.size().y));
        let label = egui::Label::new(RichText::new(text).color(tint)).wrap().halign(egui::Align::Center);
        // On its own, so the button still goes under the card.
        ui.new_child(egui::UiBuilder::new().max_rect(words).layout(egui::Layout::top_down(egui::Align::Center))).add(label);
        ui.add_space(10.0);
        ui.allocate_ui_with_layout(wide, across, |ui| {
            if widgets::primary_button(ui, "Buy Me a Coffee").clicked() {
                used.went = true;
                self.stopped = open(COFFEE_URL).err();
                self.done = self.stopped.is_none();
                self.thanks.restart();
            }
            if let Some(fix) = self.stopped.as_ref().and_then(|s| s.fix.clone()) {
                ui.add_space(theme::space::S);
                if widgets::paper_button(ui, fix.label()).clicked() {
                    used.link = Some(fix);
                }
            }
        });
    }

    /// Thanks, while the browser is open.
    fn thank(&mut self, ctx: &egui::Context) -> Used {
        const WIDTH: f32 = 436.0;
        const WIDE: f32 = 100.0;
        let mut used = Used::default();
        let outside = widgets::window(ctx, "support done", WIDTH, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (word, _) = ui.allocate_exact_size(egui::vec2(WIDTH, 112.0), egui::Sense::hover());
            self.thanks.show(ui, word);
            ui.vertical_centered(|ui| {
                ui.add_space(theme::space::XL);
                ui.label(RichText::new("Your browser is open").font(FontId::new(theme::size::DETAIL, theme::medium())).color(color::ink()));
                ui.add_space(6.0);
                ui.label(RichText::new("If you leave a tip there, thank you.").color(color::ink_dim()));
                ui.add_space(20.0);
                let (at, _) = ui.allocate_exact_size(egui::vec2(WIDE, thanks::signature_height(WIDE)), egui::Sense::hover());
                self.sign(ui, at.min, WIDE);
                ui.add_space(20.0);
                used.close = widgets::primary_button(ui, "Done").clicked();
            });
        });
        used.close |= outside;
        used
    }
}

/// Opens one of the two support addresses in the default browser.
fn open(url: &'static str) -> Result<(), Notice> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener).arg(url).spawn().map(drop).map_err(|_| Notice::no_browser(url))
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
