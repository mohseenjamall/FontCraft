//! When FontCraft asks for support by itself: after 20 fonts were turned on, at most once a
//! year, and never again once told so. A small card beside the sidebar, never a window.
use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::app::FontApp;
use crate::theme::{color, space};
use crate::toast::Toast;
use crate::widgets;

/// How many different fonts have to be turned on first.
const ENOUGH: usize = 20;
const YEAR: u64 = 365 * 24 * 60 * 60;

#[derive(Default)]
pub struct Asking {
    store: PathBuf,
    /// The fonts turned on since it last asked.
    names: BTreeSet<String>,
    /// When it last asked, in seconds since 1970.
    asked: Option<u64>,
    never: bool,
    /// The card shows, with this many fonts.
    open: Option<usize>,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Asking {
    pub fn load() -> Self {
        let store = crate::platform::app_data_dir().map(|d| d.join("support.txt")).unwrap_or_default();
        let text = std::fs::read_to_string(&store).unwrap_or_default();
        Self { store, ..Self::parse(&text) }
    }

    fn parse(text: &str) -> Self {
        let mut asking = Self::default();
        for line in text.lines() {
            match line.split_once('\t') {
                Some(("on", name)) => drop(asking.names.insert(name.to_owned())),
                Some(("asked", at)) => asking.asked = at.trim().parse().ok(),
                _ if line.trim() == "never" => asking.never = true,
                _ => {}
            }
        }
        asking
    }

    fn text(&self) -> String {
        let mut text = String::new();
        if self.never {
            text.push_str("never\n");
        }
        if let Some(at) = self.asked {
            text.push_str(&format!("asked\t{at}\n"));
        }
        for name in &self.names {
            text.push_str(&format!("on\t{name}\n"));
        }
        text
    }

    fn save(&self) {
        // No folder to remember it in, as in tests.
        if self.store.as_os_str().is_empty() {
            return;
        }
        let saved = self.store.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&self.store, self.text()));
        if let Err(e) = saved {
            eprintln!("could not remember when to ask for support: {e}");
        }
    }

    /// Fonts that were just turned on. Opens the card once there are enough.
    fn count(&mut self, names: &[String], now: u64) {
        let lately = self.asked.is_some_and(|at| now.saturating_sub(at) < YEAR);
        if self.never || lately || names.is_empty() {
            return;
        }
        self.names.extend(names.iter().cloned());
        if self.names.len() >= ENOUGH {
            self.open = Some(self.names.len());
            self.rest(now);
        } else {
            self.save();
        }
    }

    /// Leaves the person alone for a year.
    fn rest(&mut self, now: u64) {
        self.names.clear();
        self.asked = Some(now);
        self.save();
    }

    /// They went for the tip themselves, so there is nothing to ask for this year.
    pub fn supported(&mut self) {
        self.open = None;
        self.rest(now());
    }

    fn stop(&mut self) {
        self.open = None;
        self.never = true;
        self.names.clear();
        self.save();
    }
}

impl FontApp {
    /// Remembers that these fonts were turned on by hand.
    pub(crate) fn count_turned_on(&mut self, names: &[String]) {
        self.asking.count(names, now());
    }

    /// The card, at the foot of the fonts beside the sidebar, until it is answered.
    pub(crate) fn ask_card(&mut self, ctx: &egui::Context) {
        let Some(n) = self.asking.open else { return };
        if self.dialog_open() {
            return;
        }
        let at = self.stage.left_bottom() + egui::vec2(10.0, -space::M);
        let (mut tip, mut later, mut never) = (false, false, false);
        egui::Area::new(egui::Id::unique("ask")).order(egui::Order::Foreground).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(at).show(ctx, |ui| {
            widgets::card_frame().show(ui, |ui| {
                ui.set_width(widgets::CARD_WIDTH);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.style_mut().interaction.selectable_labels = false;
                widgets::in_chrome(ui, |ui| {
                    later |= widgets::card_title(ui, &format!("You’ve turned on {n} fonts"));
                    ui.add_space(space::XS);
                    ui.add(egui::Label::new(RichText::new("FontCraft is free. If it saves you time, you can leave me a tip.").color(color::ink_dim())).wrap());
                    ui.add_space(space::M);
                    ui.horizontal(|ui| {
                        tip = widgets::primary_button(ui, "Leave a tip").clicked();
                        later |= widgets::paper_button(ui, "Not now").clicked();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            never = widgets::link(ui, "Don’t ask again").clicked();
                        });
                    });
                });
            });
        });
        if tip {
            self.asking.open = None;
            self.open_support(ctx);
        } else if never {
            self.asking.stop();
            self.toast = Some(Toast::new("FontCraft won’t ask again. Support FontCraft stays in the sidebar."));
        } else if later {
            self.asking.open = None;
            self.toast = Some(Toast::new("Maybe later. FontCraft asks once a year at most."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(from: usize, to: usize) -> Vec<String> {
        (from..to).map(|i| format!("Font {i}")).collect()
    }

    #[test]
    fn asks_after_twenty_different_fonts_and_then_rests_a_year() {
        let mut a = Asking::default();
        a.count(&names(0, 19), 1000);
        a.count(&names(0, 19), 1000);
        assert_eq!(a.open, None, "the same fonts again don't count");
        a.count(&names(19, 20), 1000);
        assert_eq!(a.open.take(), Some(20));
        a.count(&names(0, 90), 1000 + YEAR - 1);
        assert_eq!((a.open, a.names.len()), (None, 0));
        a.count(&names(0, 25), 1000 + YEAR);
        assert_eq!(a.open, Some(25));
    }

    #[test]
    fn never_means_never() {
        let mut a = Asking::default();
        a.count(&names(0, 30), 5);
        a.stop();
        let mut later = Asking::parse(&a.text());
        later.count(&names(0, 90), 9 * YEAR);
        assert_eq!((later.open, later.never), (None, true));
    }

    #[test]
    fn what_was_counted_survives_a_restart() {
        let mut a = Asking::default();
        a.count(&["خط".to_owned(), "Amiri".to_owned()], 5);
        let b = Asking::parse(&a.text());
        assert_eq!((b.names, b.asked, b.never), (a.names, None, false));
        assert_eq!(Asking::parse("asked\t77\njunk\non\n").asked, Some(77));
    }
}
