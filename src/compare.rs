//! The kept fonts under each other, saying the same words at the same size, to pick one.
use eframe::egui::{self, FontFamily, Rect, RichText, Stroke};

use crate::app::{FontApp, all_active};
use crate::keep::{Kept, writes};
use crate::reel::stops;
use crate::reel_draw::{MEASURE, lay_out, one_line};
use crate::theme::{self, Palette, color, space};
use crate::toast::{Toast, Undo};
use crate::widgets;

/// Room for the name on the left and the button on the right.
const NAME_W: f32 = 136.0;
const PICK_W: f32 = 112.0;

/// One font ready to compare.
struct Entry {
    kept: Kept,
    weight: String,
    /// `None` while the font loads.
    font: Option<FontFamily>,
    wght: Option<u16>,
    has_all: bool,
    on: bool,
    locked: bool,
}

impl FontApp {
    pub(crate) fn compare_card(&mut self, ui: &mut egui::Ui, card: Rect, stage: Palette) {
        self.compare_keys(ui);
        let picked = color::on(stage, || {
            let hairline = Stroke::new(1.0, color::canvas_line());
            ui.painter().rect(card, theme::radius::CARD, color::card(), hairline, egui::StrokeKind::Inside);
            self.compare_rows(ui, card)
        });
        if let Some(k) = picked {
            self.pick(&k);
        }
    }

    /// Escape and C go back to the reel, unless something else has the keyboard.
    fn compare_keys(&mut self, ui: &egui::Ui) {
        let busy = ui.memory(|m| m.focused()).is_some() || egui::Popup::is_any_open(ui.ctx()) || self.dialog_open();
        if !busy && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) || i.consume_key(egui::Modifiers::NONE, egui::Key::C)) {
            self.reel.comparing = false;
        }
    }

    /// What every row says: the person's text, or a sample all the fonts are made for.
    fn compare_text(&self) -> String {
        let typed = self.text.trim();
        if !typed.is_empty() {
            return typed.replace(['\n', '\r'], " ");
        }
        let mut scripts = self.reel.kept.iter().filter_map(|k| self.families.iter().find(|f| f.name == k.family)).map(|f| f.faces[0].script);
        let first = scripts.next().unwrap_or(0);
        crate::samples::short_sample(if scripts.all(|s| s == first) { first } else { 0 }).to_owned()
    }

    fn compare_entries(&mut self, ctx: &egui::Context, text: &str) -> Vec<Entry> {
        let mut entries = Vec::new();
        for kept in self.reel.kept.clone() {
            let Some(fam) = self.families.iter().find(|f| f.name == kept.family) else { continue };
            let stops = stops(fam);
            let stop = &stops[kept.stop.min(stops.len() - 1)];
            let font = self.loader.family(&fam.faces[stop.face]);
            entries.push(Entry {
                weight: stop.label.clone(),
                has_all: font.as_ref().is_some_and(|f| writes(ctx, f, text)),
                font,
                wght: stop.wght,
                on: all_active(&self.active, &self.disabled, fam),
                locked: Self::lock(fam).is_some(),
                kept,
            });
        }
        entries
    }

    /// Draws the rows. Returns the font whose button was clicked.
    fn compare_rows(&mut self, ui: &mut egui::Ui, card: Rect) -> Option<Kept> {
        let ctx = ui.ctx().clone();
        let text = self.compare_text();
        let entries = self.compare_entries(&ctx, &text);
        let height = card.height() / entries.len().max(1) as f32;
        let room = card.width() - NAME_W - PICK_W - 2.0 * space::L;
        // One size for all: the largest that fits the widest of them.
        let widest = entries
            .iter()
            .filter(|e| e.has_all)
            .filter_map(|e| Some(lay_out(&ctx, &text, e.font.as_ref()?, e.wght, MEASURE)))
            .map(|g| g.size().x.max(g.mesh_bounds.width()))
            .fold(1.0, f32::max);
        let px = self.reel.size.min(height * 0.6).min(room * 0.94 * MEASURE / widest).max(12.0).floor();
        let mut picked = None;
        for (i, e) in entries.iter().enumerate() {
            let row = Rect::from_min_size(egui::pos2(card.left(), card.top() + i as f32 * height), egui::vec2(card.width(), height));
            if i > 0 {
                ui.painter().hline(row.x_range().shrink(1.0), row.top(), Stroke::new(1.0, color::canvas_line()));
            }
            let mid = row.center().y;
            let name = one_line(&ctx, &e.kept.family, theme::size::BODY, NAME_W - space::S);
            let weight = one_line(&ctx, &e.weight, theme::size::SECONDARY, NAME_W - space::S);
            let left = row.left() + space::L;
            ui.painter().galley(egui::pos2(left, mid - name.size().y), name, color::ink());
            ui.painter().galley(egui::pos2(left, mid + 2.0), weight, color::ink_dim());

            let stage = Rect::from_min_size(egui::pos2(left + NAME_W, row.top()), egui::vec2(room, height));
            let painter = ui.painter_at(stage);
            match &e.font {
                Some(font) if e.has_all => {
                    let galley = lay_out(&ctx, &text, font, e.wght, px);
                    painter.galley(stage.center() - galley.size() / 2.0, galley, color::ink());
                }
                Some(_) => {
                    let galley = one_line(&ctx, "Doesn’t have these letters", theme::size::BODY, room);
                    painter.galley(stage.center() - galley.size() / 2.0, galley, color::ink_dim());
                }
                None => {}
            }

            let cell = Rect::from_min_max(egui::pos2(row.right() - space::L - PICK_W, row.top()), egui::pos2(row.right() - space::L, row.bottom()));
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(egui::Layout::right_to_left(egui::Align::Center)));
            if e.locked {
                right.label(RichText::new("Already on").size(theme::size::SECONDARY).color(color::ink_dim()));
            } else if widgets::paper_button(&mut right, if e.on { "Use this one" } else { "Turn on" }).clicked() {
                picked = Some(e.kept.clone());
            }
        }
        picked
    }

    /// Ends the comparison on this font: turned on, alone in the middle of the reel.
    pub(crate) fn pick(&mut self, k: &Kept) {
        let Some(was_on) = self.is_on(&k.family) else { return };
        if !was_on {
            self.toggle(&k.family);
            if self.is_on(&k.family) != Some(true) {
                // The reason shows above; the comparison stays.
                return;
            }
        }
        let visible = self.visible();
        self.go_to(k, &visible);
        let kept = std::mem::take(&mut self.reel.kept);
        let undo = Undo::Pick { family: k.family.clone(), turned_on: !was_on, kept };
        self.toast = Some(Toast::with_undo(format!("{} is on in all your apps", k.family), undo));
    }

    /// Back to the comparison, with the font off again if picking it turned it on.
    pub(crate) fn unpick(&mut self, family: &str, turned_on: bool, kept: Vec<Kept>) {
        if turned_on && self.is_on(family) == Some(true) {
            self.toggle(family);
        }
        self.reel.kept = kept;
        self.reel.comparing = true;
    }

    fn is_on(&self, family: &str) -> Option<bool> {
        let fam = self.families.iter().find(|f| f.name == family)?;
        Some(all_active(&self.active, &self.disabled, fam))
    }
}
