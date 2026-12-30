//! The word "Thank you" that keeps changing fonts in the support window, and the maker's
//! signature under it.
use eframe::egui::{self, Color32, Rect, Stroke};

use crate::theme::color;

/// Eight pictures of the word, one under another: shades of white, twice the size they show at.
/// Pictures, because the fonts may not be on this computer.
const WORDS: &[u8] = include_bytes!("../assets/thanks.png");
const COUNT: usize = 8;
/// One word as it shows, and where in it the letters stand and their capitals end.
const CELL: egui::Vec2 = egui::vec2(360.0, 140.0);
const BASE: f32 = 98.0;
const CAP: f32 = 40.0;
/// Seconds a word stays, and how long the next one takes to slide in.
const STAY: f64 = 1.5;
const SLIDE: f64 = 0.24;

/// Mohsen's own signature, white on nothing.
const SIGNATURE: &[u8] = include_bytes!("../assets/mohsen-logo.png");
const SIGNATURE_SHAPE: f32 = 177.0 / 699.0;

pub struct Thanks {
    words: image::GrayImage,
    /// The word in the texture now.
    at: usize,
    word: egui::TextureHandle,
    signature: egui::TextureHandle,
    /// When this one opened, in egui's time.
    since: Option<f64>,
}

/// Which word shows after `t` seconds, and how far in it is (0 to 1).
fn moment(t: f64) -> (usize, f32) {
    let turn = (t.max(0.0) / STAY).floor();
    // The first word is simply there.
    let come = if turn == 0.0 { 1.0 } else { ((t - turn * STAY) / SLIDE).min(1.0) };
    (turn as usize % COUNT, come as f32)
}

/// Eases out, a touch too far and back.
fn settle(t: f32) -> f32 {
    let (back, u) = (1.4, t - 1.0);
    1.0 + (back + 1.0) * u * u * u + back * u * u
}

impl Thanks {
    pub fn new(ctx: &egui::Context) -> Self {
        let words = image::load_from_memory_with_format(WORDS, image::ImageFormat::Png).expect("thanks.png is a valid PNG").to_luma8();
        let word = ctx.load_texture("thanks", picture(&words, 0), egui::TextureOptions::LINEAR);
        let signature = image::load_from_memory_with_format(SIGNATURE, image::ImageFormat::Png).expect("mohsen-logo.png is a valid PNG").to_rgba8();
        // Small enough to stay sharp at the size it shows.
        let wide = (124.0 * ctx.pixels_per_point()).round().clamp(124.0, 699.0) as u32;
        let signature = image::imageops::resize(&signature, wide, (wide as f32 * SIGNATURE_SHAPE).round() as u32, image::imageops::FilterType::Lanczos3);
        let signature = egui::ColorImage::from_rgba_unmultiplied([signature.width() as usize, signature.height() as usize], signature.as_raw());
        let signature = ctx.load_texture("signature", signature, egui::TextureOptions::LINEAR);
        Self { words, at: 0, word, signature, since: None }
    }

    /// Starts over, for the next window.
    pub fn restart(&mut self) {
        self.since = None;
    }

    fn elapsed(&mut self, ctx: &egui::Context) -> f64 {
        let now = ctx.input(|i| i.time);
        now - *self.since.get_or_insert(now)
    }

    /// The word in the middle of `rect`, between the two lines of a type specimen.
    pub fn show(&mut self, ui: &egui::Ui, rect: Rect) {
        let calm = crate::platform::less_motion();
        let (at, come) = if calm { (0, 1.0) } else { moment(self.elapsed(ui.ctx())) };
        if at != self.at {
            self.at = at;
            self.word.set(picture(&self.words, at), egui::TextureOptions::LINEAR);
        }
        let cell = Rect::from_center_size(rect.center(), CELL);
        for y in [cell.top() + CAP, cell.top() + BASE] {
            ui.painter().hline(rect.x_range(), y.round(), Stroke::new(1.0, color::accent().gamma_multiply(0.55)));
        }
        let down = 46.0 * (1.0 - settle(come));
        let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        // It comes from under the words below, not over them.
        let room = cell.with_max_y(rect.bottom() + 8.0);
        ui.painter().with_clip_rect(room.intersect(ui.clip_rect())).image(self.word.id(), cell.translate(egui::vec2(0.0, down)), uv, color::ink().gamma_multiply(come));
        if !calm {
            if come < 1.0 {
                ui.ctx().request_repaint();
            } else {
                let left = STAY - self.elapsed(ui.ctx()) % STAY;
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.01)));
            }
        }
    }

    /// The signature `width` wide from `min`, written from right to left just after the window opens.
    pub fn sign(&mut self, ui: &egui::Ui, min: egui::Pos2, width: f32) {
        let done = if crate::platform::less_motion() { 1.0 } else { ((self.elapsed(ui.ctx()) - 0.25) / 0.9).clamp(0.0, 1.0) as f32 };
        // Slow at both ends.
        let done = done * done * (3.0 - 2.0 * done);
        let rect = Rect::from_min_size(min, egui::vec2(width, width * SIGNATURE_SHAPE));
        let written = rect.with_min_x(rect.right() - rect.width() * done);
        let uv = Rect::from_min_max(egui::pos2(1.0 - done, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(self.signature.id(), written, uv, Color32::WHITE);
        if done < 1.0 {
            ui.ctx().request_repaint();
        }
    }
}

/// How tall the signature is at `width`.
pub fn signature_height(width: f32) -> f32 {
    width * SIGNATURE_SHAPE
}

fn picture(words: &image::GrayImage, at: usize) -> egui::ColorImage {
    let (w, h) = (words.width() as usize, words.height() as usize / COUNT);
    let pixels = words.as_raw()[at * w * h..(at + 1) * w * h].iter().map(|&v| Color32::from_white_alpha(v)).collect();
    egui::ColorImage::new([w, h], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_changes_and_comes_around() {
        assert_eq!(moment(0.0), (0, 1.0));
        assert_eq!(moment(STAY + 0.01).0, 1);
        assert!(moment(STAY + 0.01).1 < 0.1);
        assert_eq!(moment(STAY + 1.0), (1, 1.0));
        assert_eq!(moment(STAY * COUNT as f64 + 1.0).0, 0);
        assert!((settle(1.0) - 1.0).abs() < 1e-6 && settle(0.0).abs() < 1e-6);
    }

    #[test]
    fn every_word_has_a_picture() {
        let words = image::load_from_memory_with_format(WORDS, image::ImageFormat::Png).unwrap().to_luma8();
        assert_eq!((words.width(), words.height()), (720, 2240));
        for at in 0..COUNT {
            assert!(picture(&words, at).pixels.iter().any(|p| p.a() > 200), "{at}");
        }
    }
}
