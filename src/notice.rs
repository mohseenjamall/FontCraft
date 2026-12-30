//! What went wrong, in plain words, with one thing to do about it.
use std::fmt::Display;
use std::path::Path;

use eframe::egui::{self, RichText, Stroke};

use crate::app::FontApp;
use crate::theme::{self, color, space};
use crate::toast::Toast;
use crate::widgets;

/// What the button on a message does.
#[derive(Clone, Debug, PartialEq)]
pub enum Fix {
    /// Copies what the system said, for asking someone about it.
    Details(String),
    /// Copies an address that did not open.
    Link(String),
    /// Picks a folder to add.
    AddFolder,
    /// Opens the page of the newest release.
    DownloadPage,
}

impl Fix {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Details(_) => "Copy details",
            Self::Link(_) => "Copy link",
            Self::AddFolder => "Add folder",
            Self::DownloadPage => "Open the download page",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub text: String,
    pub fix: Option<Fix>,
}

impl Notice {
    pub fn with(text: impl Into<String>, fix: Fix) -> Self {
        Self { text: text.into(), fix: Some(fix) }
    }

    /// `what` failed for the reason the system gives. `tried` is the whole story, to copy.
    pub fn failed(what: &str, tried: &str, e: &dyn Display) -> Self {
        let e = e.to_string();
        // "Access is denied. (os error 5)": the number is only in the details.
        let reason = e.split(" (os error").next().unwrap_or_default().trim().trim_end_matches('.');
        let text = if reason.is_empty() { format!("{what}.") } else { format!("{what}. {reason}.") };
        Self::with(text, Fix::Details(format!("{tried}: {e}")))
    }

    /// A page that did not open in the browser.
    pub fn no_browser(url: &str) -> Self {
        Self::with("Your browser didn’t open.", Fix::Link(url.to_owned()))
    }

    /// A font file that is not where it was.
    pub fn gone(path: &Path) -> Self {
        format!("{} was moved or deleted. Put it back, or remove its folder from the sidebar.", file_name(path)).into()
    }
}

/// Just the file name, for messages people read.
pub fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl From<String> for Notice {
    fn from(text: String) -> Self {
        Self { text, fix: None }
    }
}

impl From<&str> for Notice {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

/// Reads as its text.
impl std::ops::Deref for Notice {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl FontApp {
    /// Does what a message's button says.
    pub(crate) fn mend(&mut self, ctx: &egui::Context, fix: Fix) {
        match fix {
            Fix::Details(text) => {
                ctx.copy_text(text);
                self.toast = Some(Toast::new("Details copied"));
            }
            Fix::Link(url) => {
                ctx.copy_text(url);
                self.toast = Some(Toast::new("Link copied"));
            }
            Fix::AddFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.notice = None;
                    self.add_folder(dir);
                }
            }
            Fix::DownloadPage => {
                if let Some(e) = self.update.as_ref().and_then(|u| crate::update::open(&u.url).err()) {
                    self.update_error = Some(e);
                }
            }
        }
    }

    /// The message about what went wrong last, until it is closed.
    pub(crate) fn notice_box(&mut self, ui: &mut egui::Ui) {
        let Some(notice) = self.notice.clone() else { return };
        const ICON: f32 = 30.0;
        // Beside the text when there is room, under it in the details.
        let beside = ui.available_width() > 460.0;
        let frame = egui::Frame::NONE
            .fill(color::card())
            .stroke(Stroke::new(1.0, color::canvas_line()))
            .corner_radius(theme::radius::CONTROL)
            .inner_margin(egui::Margin { left: ICON as i8 + 8, right: 40, top: 10, bottom: 10 });
        let mut used = false;
        let mut text_y = 0.0;
        let shown = frame.show(ui, |ui| {
            let full = ui.available_width();
            ui.set_width(full);
            let words = || egui::Label::new(RichText::new(&notice.text).color(color::ink())).wrap();
            let mut button = |ui: &mut egui::Ui| used = notice.fix.as_ref().is_some_and(|f| widgets::paper_button(ui, f.label()).clicked());
            if beside && notice.fix.is_some() {
                // The button's own width is known only once it is drawn; no label is wider than this.
                const BUTTON: f32 = 190.0;
                let galley = ui.painter().layout(notice.text.clone(), egui::TextStyle::Body.resolve(ui.style()), color::ink(), full - BUTTON);
                let (row, _) = ui.allocate_exact_size(egui::vec2(full, galley.size().y.max(28.0)), egui::Sense::hover());
                let text = egui::Rect::from_min_size(egui::pos2(row.left(), row.center().y - galley.size().y / 2.0), egui::vec2(full - BUTTON, galley.size().y));
                ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| ui.add(words()));
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(right), button);
            } else {
                text_y = ui.add(words()).rect.center().y;
                if notice.fix.is_some() {
                    ui.add_space(space::S);
                    button(ui);
                }
            }
        });
        let rect = shown.response.rect;
        warning(ui.painter(), egui::pos2(rect.left() + 22.0, if beside { rect.center().y } else { text_y }));
        if widgets::close(ui, ui.scope_id().with("close notice"), egui::pos2(rect.right() - 20.0, if beside { rect.center().y } else { text_y }), "Close message").clicked() {
            self.notice = None;
        }
        ui.add_space(space::S);
        if used && let Some(fix) = notice.fix {
            self.mend(ui.ctx(), fix);
        }
    }
}

/// A small triangle with an exclamation mark.
fn warning(painter: &egui::Painter, center: egui::Pos2) {
    let stroke = Stroke::new(1.3, color::danger());
    let at = |x: f32, y: f32| center + egui::vec2(x - 8.0, y - 8.0);
    painter.add(egui::Shape::closed_line(vec![at(8.0, 2.0), at(14.5, 13.5), at(1.5, 13.5)], stroke));
    painter.line_segment([at(8.0, 6.5), at(8.0, 9.7)], stroke);
    painter.circle_filled(at(8.0, 11.6), 0.8, color::danger());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_reads_plainly_and_keeps_the_details() {
        let n = Notice::failed("Amiri-Bold.ttf couldn’t be turned on", "can't turn on C:\\Fonts\\Amiri-Bold.ttf", &"Access is denied. (os error 5)");
        assert_eq!(n.text, "Amiri-Bold.ttf couldn’t be turned on. Access is denied.");
        assert_eq!(n.fix, Some(Fix::Details("can't turn on C:\\Fonts\\Amiri-Bold.ttf: Access is denied. (os error 5)".into())));
    }
}
