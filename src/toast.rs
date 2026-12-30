//! The message at the bottom of the window that says what just happened, with a way back.
use std::path::PathBuf;

use eframe::egui;

use crate::app::FontApp;
use crate::grid::View;
use crate::keep::Kept;
use crate::theme::{self, color, space};
use crate::widgets;

/// How long the message stays.
const TOAST_SECS: f64 = 6.0;

/// What the Undo button takes back.
#[derive(Clone, Debug, PartialEq)]
pub enum Undo {
    /// The view FontCraft opened in before.
    Home(View),
    /// Files a whole group's button turned on (or off).
    Bulk { files: Vec<PathBuf>, on: bool },
    /// A deleted collection: where it was, and whether it was on screen.
    Collection { at: usize, group: crate::my_collections::Group, shown: bool },
    /// A folder taken off the list.
    Folder { dir: PathBuf, shown: bool },
    /// A font picked from a comparison: whether that turned it on, and what was kept.
    Pick { family: String, turned_on: bool, kept: Vec<Kept> },
}

pub struct Toast {
    pub text: String,
    pub undo: Option<Undo>,
    /// Set the first time it is drawn.
    until: Option<f64>,
}

impl Toast {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), undo: None, until: None }
    }

    pub fn with_undo(text: impl Into<String>, undo: Undo) -> Self {
        Self { undo: Some(undo), ..Self::new(text) }
    }
}

impl FontApp {
    /// Draws the message, and takes the change back when Undo is clicked.
    pub(crate) fn show_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // Over the floating bar; on the reel also over the kept fonts, which it may be about.
        let up = crate::bar::ROOM + if self.view == View::Reel { crate::reel::BAR_H + crate::keep::ROW_H + 2.0 * space::M } else { space::XS };
        let at = self.stage.center_bottom() - egui::vec2(0.0, up);
        let Some(toast) = &mut self.toast else { return };
        let until = *toast.until.get_or_insert(now + TOAST_SECS);
        if now >= until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        let mut clicked = false;
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(color::HEADER)
                    .stroke(egui::Stroke::new(1.0, color::CHROME_LINE))
                    .corner_radius(theme::radius::CONTROL)
                    .inner_margin(egui::Margin::symmetric(space::L as i8, space::S as i8))
                    .show(ui, |ui| {
                        // As tall as the button, so the text lines up with it.
                        ui.spacing_mut().interact_size.y = 28.0;
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&toast.text).color(color::CHROME_TEXT));
                            if toast.undo.is_some() {
                                clicked = widgets::ghost_button(ui, "Undo").clicked();
                            }
                        });
                    });
            });
        if clicked && let Some(undo) = self.toast.take().and_then(|t| t.undo) {
            match undo {
                Undo::Home(old) => self.unpin_view(old),
                Undo::Collection { at, group, shown } => self.undo_delete(at, group, shown),
                Undo::Folder { dir, shown } => self.undo_folder(dir, shown),
                Undo::Bulk { files, on } => self.undo_bulk(&files, on),
                Undo::Pick { family, turned_on, kept } => self.unpick(&family, turned_on, kept),
            }
        }
    }
}
