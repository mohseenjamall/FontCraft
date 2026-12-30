//! The view switch and the pin beside it: any view can be the one FontCraft opens in.
use eframe::egui;

use crate::app::FontApp;
use crate::grid::View;
use crate::theme::{self, color, space};
use crate::widgets;

/// How long the message stays.
const TOAST_SECS: f64 = 6.0;

/// A message at the bottom of the window; `undo` is the default view to go back to.
pub struct Toast {
    text: String,
    undo: Option<View>,
    /// Set the first time it is drawn.
    until: Option<f64>,
}

impl FontApp {
    /// Grid, List and Reel, then the pin. Switching a view only lasts until the app closes.
    pub(crate) fn view_switch(&mut self, ui: &mut egui::Ui, pin_label: bool) {
        let at = |v: View| View::ALL.iter().position(|x| *x == v).unwrap_or(0);
        if let Some(i) = widgets::segmented(ui, &View::ALL.map(View::label), at(self.view), Some(at(self.home))) {
            self.set_view(View::ALL[i]);
        }
        let pinned = self.view == self.home;
        let hint = if pinned {
            format!("FontCraft opens in {}", self.home.label())
        } else {
            format!("Open FontCraft in {} every time", self.view.label())
        };
        if widgets::pin(ui, pinned, pin_label).on_hover_text(hint).clicked() && !pinned {
            self.pin_view(self.view);
        }
    }

    /// Makes `v` the view FontCraft opens in and says so, with a way back.
    fn pin_view(&mut self, v: View) {
        let old = self.home;
        self.toast = Some(match self.save_home(v) {
            Ok(()) => Toast { text: format!("FontCraft will open in {}", v.label()), undo: Some(old), until: None },
            Err(e) => Toast { text: format!("Couldn't save the default view: {e}"), undo: None, until: None },
        });
    }

    fn save_home(&mut self, v: View) -> std::io::Result<()> {
        crate::store::write_view(&self.view_store, v)?;
        self.home = v;
        Ok(())
    }

    /// Draws the message, and takes the pin back when Undo is clicked.
    pub(crate) fn view_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(toast) = &mut self.toast else { return };
        let until = *toast.until.get_or_insert(now + TOAST_SECS);
        if now >= until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        let (text, undo) = (toast.text.clone(), toast.undo);
        let mut clicked = false;
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -space::XL))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(color::HEADER)
                    .stroke(egui::Stroke::new(1.0, color::CHROME_LINE))
                    .corner_radius(theme::radius::CONTROL)
                    .inner_margin(egui::Margin::symmetric(space::L as i8, space::S as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(text).color(color::CHROME_TEXT));
                            if undo.is_some() {
                                clicked = widgets::ghost_button(ui, "Undo").clicked();
                            }
                        });
                    });
            });
        if clicked && let Some(old) = undo {
            self.toast = self.save_home(old).err().map(|e| Toast {
                text: format!("Couldn't save the default view: {e}"),
                undo: None,
                until: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinning_saves_and_undo_goes_back() {
        let dir = std::env::temp_dir().join(format!("fontcraft_pin_{}", std::process::id()));
        let mut app = FontApp::for_test(1, vec![]);
        app.view_store = dir.join("view.txt");
        app.set_view(View::Reel);
        assert_eq!(app.home, View::Grid, "switching alone pins nothing");
        assert!(!app.view_store.exists());
        app.pin_view(View::Reel);
        assert_eq!((app.home, crate::store::read_view(&app.view_store)), (View::Reel, View::Reel));
        assert_eq!(app.toast.as_ref().unwrap().undo, Some(View::Grid));
        app.save_home(View::Grid).unwrap();
        assert_eq!(crate::store::read_view(&app.view_store), View::Grid);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_save_keeps_the_old_default_and_says_so() {
        let mut app = FontApp::for_test(1, vec![]);
        // A folder where the file should be: writing fails on every system.
        app.view_store = std::env::temp_dir();
        app.pin_view(View::Reel);
        assert_eq!(app.home, View::Grid);
        let toast = app.toast.unwrap();
        assert!(toast.text.starts_with("Couldn't save"));
        assert_eq!(toast.undo, None);
    }
}
