//! What FontCraft has to tell: a newer release, and what is new in this one. Each is a quiet row
//! at the foot of the sidebar that opens a small card beside it.
use eframe::egui::{self, FontId, RichText, Stroke};

use crate::app::FontApp;
use crate::notice::Notice;
use crate::sidebar::{Icon, Row};
use crate::theme::{self, color, radius, size, space};
use crate::update;
use crate::widgets;

const WIDTH: f32 = 288.0;

/// How the update is going.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Ready,
    Busy,
    Failed,
    /// Installed, but FontCraft could not start itself again.
    Installed,
}

impl FontApp {
    fn update_stage(&self) -> Stage {
        if self.updated {
            Stage::Installed
        } else if self.installing.is_some() {
            Stage::Busy
        } else if self.update_error.is_some() {
            Stage::Failed
        } else {
            Stage::Ready
        }
    }

    /// How many rows there are now.
    pub(crate) fn news_rows(&self) -> usize {
        usize::from(self.whats_new.is_some()) + usize::from(self.update.is_some())
    }

    /// The rows, from the bottom up.
    pub(crate) fn news(&mut self, ui: &mut egui::Ui, thin: bool) {
        self.finish_update(ui.ctx());
        if let Some(u) = self.update.clone() {
            let stage = self.update_stage();
            let name = format!("Update to {}", u.version);
            let label = match stage {
                Stage::Busy => "Downloading…",
                Stage::Failed => "Update stopped",
                Stage::Installed => "FontCraft is updated",
                Stage::Ready => &name,
            };
            let row = Row { icon: Icon::Download, label, thin, filled: true, busy: stage == Stage::Busy, ..Row::default() };
            let row = ui.push_id("update", |ui| row.show(ui).row).inner;
            card(&row, |ui| self.update_card(ui, &u, stage));
            ui.add_space(space::XS);
        }
        if let Some(notes) = self.whats_new.clone() {
            let version = env!("CARGO_PKG_VERSION");
            let tip = format!("What’s new in {version}");
            let row = Row { icon: Icon::Spark, label: if thin { &tip } else { "What’s new" }, thin, dot: true, ..Row::default() };
            let row = ui.push_id("news", |ui| row.show(ui).row).inner;
            if std::mem::take(&mut self.open_news) {
                egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&row));
            }
            card(&row, |ui| {
                title(ui, &format!("New in {version}"));
                ui.add_space(space::S);
                for note in &notes {
                    say(ui, note);
                    ui.add_space(space::S);
                }
                ui.add_space(space::XS);
                ui.horizontal(|ui| {
                    if widgets::paper_button(ui, "Got it").clicked() {
                        self.whats_new = None;
                        ui.close();
                    }
                    if widgets::link(ui, "All release notes").clicked() {
                        self.notice = update::open(&update::release_page(version)).err();
                        ui.close();
                    }
                });
            });
        }
    }

    /// Takes the result of a finished install, and starts the new version.
    fn finish_update(&mut self, ctx: &egui::Context) {
        let Some(done) = self.installing.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
        self.installing = None;
        match done {
            Err(e) => self.update_error = Some(e),
            Ok(()) => match update::restart() {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => {
                    eprintln!("could not start the new version: {}", e.text);
                    self.updated = true;
                }
            },
        }
    }

    fn update_card(&mut self, ui: &mut egui::Ui, u: &update::Update, stage: Stage) {
        if stage == Stage::Installed {
            title(ui, "FontCraft is updated");
            ui.add_space(space::XS);
            say(ui, "Close it and open it again.");
            return;
        }
        title(ui, &format!("FontCraft {} is ready", u.version));
        ui.add_space(space::XS);
        let in_place = update::installs_in_place();
        let error: Option<Notice> = self.update_error.clone();
        match &error {
            Some(e) => drop(ui.add(egui::Label::new(RichText::new(&e.text).color(color::danger())).wrap())),
            None if stage == Stage::Busy => {}
            None if in_place => say(ui, "It takes a few seconds, then FontCraft restarts."),
            None => say(ui, "Your browser downloads it."),
        }
        ui.add_space(space::M);
        if stage == Stage::Busy {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 28.0;
                ui.add(egui::Spinner::new().size(14.0).color(color::ink()));
                ui.label(RichText::new("Downloading the update…").color(color::ink_dim()));
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(space::S, space::S);
            let go = match (error.is_some(), in_place) {
                (true, _) => "Try again",
                (false, true) => "Update now",
                (false, false) => "Download update",
            };
            if widgets::primary_button(ui, go).clicked() {
                self.update_error = None;
                if in_place {
                    self.installing = Some(update::spawn_install(u.clone(), ui.ctx().clone()));
                } else {
                    // macOS: the signed .app can't swap its own program; the user opens the new .dmg.
                    self.update_error = update::open(&update::download_url(u)).err();
                }
            }
            match error.and_then(|e| e.fix) {
                Some(fix) => {
                    if widgets::paper_button(ui, fix.label()).clicked() {
                        self.mend(ui.ctx(), fix);
                    }
                }
                None => {
                    if widgets::paper_button(ui, "What’s new").clicked() {
                        self.update_error = update::open(&u.url).err();
                    }
                }
            }
        });
    }
}

fn title(ui: &mut egui::Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, text, FontId::new(size::TITLE, theme::medium()), color::ink());
    if widgets::close(ui, ui.scope_id().with("close card"), rect.right_center() - egui::vec2(10.0, 0.0), "Close").clicked() {
        ui.close();
    }
}

fn say(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(color::ink_dim())).wrap());
}

/// The card that opens beside `row` when it is clicked, until a click elsewhere or Escape.
fn card(row: &egui::Response, add: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::NONE
        .fill(color::SIDEBAR)
        .stroke(Stroke::new(1.0, color::POPUP_LINE))
        .corner_radius(radius::CARD)
        .inner_margin(egui::Margin::symmetric(16, 14));
    egui::Popup::from_toggle_button_response(row)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::RIGHT_END)
        .gap(26.0)
        .frame(frame)
        .show(|ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.style_mut().interaction.selectable_labels = false;
            widgets::in_chrome(ui, add);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_update_row_follows_the_install() {
        let mut app = FontApp::for_test(0, Vec::new());
        assert_eq!(app.news_rows(), 0);
        app.update = Some(update::Update { version: "9.0.0".into(), url: update::release_page("9.0.0") });
        app.whats_new = Some(vec!["x".into()]);
        assert_eq!((app.news_rows(), app.update_stage()), (2, Stage::Ready));
        let (tx, rx) = std::sync::mpsc::channel();
        app.installing = Some(rx);
        assert_eq!(app.update_stage(), Stage::Busy);
        tx.send(Err("The download stopped.".into())).unwrap();
        app.finish_update(&egui::Context::default());
        assert_eq!((app.update_stage(), app.update_error.as_deref()), (Stage::Failed, Some("The download stopped.")));
    }
}
