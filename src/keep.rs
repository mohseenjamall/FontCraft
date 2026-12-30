//! Fonts kept from the reel: the row under it, and the backdrop the reel stands on.
use eframe::egui::{self, Color32, FontFamily, FontId, Rect, Sense, Stroke, emath::TSTransform, epaint};

use crate::app::FontApp;
use crate::reel::stops;
use crate::reel_draw::one_line;
use crate::sound::Sound;
use crate::theme::{self, Palette, color, space};
use crate::toast::Toast;
use crate::widgets;

/// Height of the row.
pub const ROW_H: f32 = 40.0;
/// How many fonts can be compared.
const MOST: usize = 4;
/// Widest and narrowest a kept font's box gets.
const BOX_W: f32 = 190.0;
const BOX_MIN: f32 = 96.0;
const NAME_SIZE: f32 = 18.0;
/// Room for the Compare button and for the three backdrops.
const BUTTON_W: f32 = 112.0;
const BACKDROPS_W: f32 = 3.0 * DOT;
/// Room for the sound button, with and without its label.
const SOUND_W: f32 = 132.0;
const SOUND_NARROW: f32 = 40.0;
/// From this width on the sound button has its label.
const WIDE: f32 = 700.0;
const DOT: f32 = 32.0;
/// How long a kept font's name takes to reach the row.
const FLIGHT_SECS: f64 = 0.32;

/// A font put aside, in the weight it had then (an index into its `stops`).
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub family: String,
    pub stop: usize,
}

/// What the reel stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    Card,
    Ink,
    Cobalt,
}

impl Backdrop {
    const ALL: [Backdrop; 3] = [Backdrop::Card, Backdrop::Ink, Backdrop::Cobalt];

    fn label(self) -> &'static str {
        match self {
            Backdrop::Card => "Card",
            Backdrop::Ink => "Ink",
            Backdrop::Cobalt => "Cobalt",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Backdrop::Card => color::palette(),
            Backdrop::Ink => Palette::INK,
            Backdrop::Cobalt => Palette::COBALT,
        }
    }
}

impl FontApp {
    /// Puts family `i` aside in the weight it shows, or takes it out again.
    pub(crate) fn keep(&mut self, i: usize, now: f64) {
        let fam = &self.families[i];
        let stop = self.reel.stop_of(fam, &stops(fam));
        if let Some(at) = self.reel.kept.iter().position(|k| k.family == fam.name) {
            self.reel.kept.remove(at);
        } else if self.reel.kept.len() >= MOST {
            self.toast = Some(Toast::new(format!("You can compare {MOST} fonts. Remove one first.")));
        } else {
            self.reel.kept.push(Kept { family: fam.name.clone(), stop });
            let from = Rect::from_center_size(self.reel.rows.center(), egui::vec2(0.0, self.reel.middle));
            self.reel.flight = (!crate::platform::less_motion()).then_some((now, from));
        }
    }

    /// Opens or closes the comparison. A message would lie over its last row, so it goes.
    pub(crate) fn compare(&mut self, open: bool) {
        self.reel.comparing = open;
        if open {
            self.toast = None;
        }
    }

    /// Lets go of kept fonts that left FontCraft, once a scan can't bring them back.
    pub(crate) fn forget_missing(&mut self) {
        if !self.scan_done || self.reel.kept.is_empty() {
            return;
        }
        let families = &self.families;
        self.reel.kept.retain(|k| families.iter().any(|f| f.name == k.family));
        self.reel.comparing &= self.reel.kept.len() > 1;
    }

    /// The kept fonts, each in its own letters, then Compare and the backdrops.
    pub(crate) fn kept_row(&mut self, ui: &mut egui::Ui, row: Rect, visible: &[usize]) {
        let kept = self.reel.kept.clone();
        let boxes = kept.len() as f32;
        let button_w = if kept.len() > 1 { BUTTON_W } else { 0.0 };
        let sound_w = match crate::sound::PLAYS {
            true if row.width() >= WIDE => SOUND_W,
            true => SOUND_NARROW,
            false => 0.0,
        };
        let tools_w = BACKDROPS_W + sound_w;
        // In a narrow window the kept fonts need the room more.
        let tools = !self.reel.comparing && row.width() >= boxes * (BOX_MIN + space::S) + button_w + tools_w;
        let room = row.width() - button_w - if tools { tools_w } else { 0.0 };
        let most = (room / boxes.max(1.0) - space::S).min(BOX_W);
        let (mut x, mut go, mut remove) = (row.left(), None, None);
        for (at, k) in kept.iter().enumerate() {
            let last = at + 1 == kept.len();
            let (rect, clicked, closed) = self.kept_box(ui, egui::pos2(x, row.top()), most, k, last);
            x = rect.right() + space::S;
            if clicked {
                go = Some(k.clone());
            }
            if closed {
                remove = Some(at);
            }
        }
        if kept.len() > 1 {
            let label = if self.reel.comparing { "Back to reel".to_owned() } else { format!("Compare {}", kept.len()) };
            let cell = Rect::from_min_max(egui::pos2(x, row.top()), row.max);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(egui::Layout::left_to_right(egui::Align::Center)));
            if widgets::primary_button(&mut ui, &label).clicked() {
                self.compare(!self.reel.comparing);
            }
        } else {
            let room = row.right() - tools_w - space::S - x;
            let hint = match kept.is_empty() {
                true if room >= 300.0 => "Scroll to spin through fonts. Press Space to keep one.",
                true => "Press Space to keep a font.",
                false => "Keep one more to compare them.",
            };
            let galley = one_line(ui.ctx(), hint, theme::size::SECONDARY, room);
            ui.painter().galley(egui::pos2(x, row.center().y - galley.size().y / 2.0), galley, color::ink_dim());
        }
        if tools {
            self.backdrops(ui, Rect::from_min_max(row.min, egui::pos2(row.right() - sound_w, row.bottom())));
            if sound_w > 0.0 {
                let cell = Rect::from_min_max(egui::pos2(row.right() - sound_w + space::S, row.top()), row.max);
                self.sound_button(ui, cell);
            }
        }
        if let Some(at) = remove {
            self.reel.kept.remove(at);
            self.reel.comparing &= self.reel.kept.len() > 1;
        } else if let Some(k) = go {
            self.go_to(&k, visible);
        }
    }

    /// One kept font. Returns its box, whether its name was clicked, and whether its × was.
    fn kept_box(&mut self, ui: &mut egui::Ui, at: egui::Pos2, most: f32, k: &Kept, last: bool) -> (Rect, bool, bool) {
        const CLOSE_W: f32 = 26.0;
        let ctx = ui.ctx().clone();
        let id = ui.scope_id().with(("kept", &k.family));
        let mut format = egui::TextFormat::simple(FontId::proportional(NAME_SIZE), Color32::PLACEHOLDER);
        if let Some(fam) = self.families.iter().find(|f| f.name == k.family) {
            let stops = stops(fam);
            let stop = &stops[k.stop.min(stops.len() - 1)];
            // Asking every frame also keeps the font in memory while it is kept.
            if let Some(own) = self.loader.family(&fam.faces[stop.face]) {
                // Many symbol and Arabic fonts can't write their own name.
                if writes(&ctx, &own, &k.family) {
                    format.font_id = FontId::new(NAME_SIZE, own);
                    if let Some(w) = stop.wght {
                        format.coords.push(b"wght", w as f32);
                    }
                }
            }
        }
        let mut job = egui::text::LayoutJob::single_section(k.family.clone(), format);
        job.wrap = egui::text::TextWrapping::truncate_at_width((most - CLOSE_W - space::M - 2.0 * space::XS).max(0.0));
        let galley = ctx.fonts_mut(|f| f.layout_job(job));
        let rect = Rect::from_min_size(at, egui::vec2(galley.size().x + CLOSE_W + space::M + 2.0 * space::XS, ROW_H));
        let close = Rect::from_center_size(egui::pos2(rect.right() - space::XS - CLOSE_W / 2.0, rect.center().y), egui::vec2(CLOSE_W, CLOSE_W));
        let name = Rect::from_min_max(rect.min, egui::pos2(close.left(), rect.bottom()));

        let cut = galley.elided;
        let resp = ui.interact(name, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &k.family));
        let fill = if resp.hovered() { color::canvas_hover() } else { color::card() };
        let line = if resp.has_focus() { color::accent() } else { color::canvas_line() };
        ui.painter().rect(rect, theme::radius::CONTROL, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let clip = ui.painter_at(name.shrink2(egui::vec2(0.0, 1.0)));
        // Fonts leave different room above and below their letters, so the names line up on one baseline.
        let base = galley.rows.first().and_then(|r| Some(r.pos.y + r.glyphs.first()?.pos.y)).unwrap_or(NAME_SIZE);
        let spot = egui::pos2(rect.left() + space::M, (rect.center().y + NAME_SIZE * 0.34 - base).round());
        self.draw_name(&ctx, &clip, galley, spot, last);

        let x = ui.interact(close, id.with("remove"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Remove {}", k.family)));
        if x.hovered() || x.has_focus() {
            ui.painter().rect_filled(close, 6.0, color::canvas_hover());
        }
        let (c, r) = (close.center(), 3.5);
        let cross = Stroke::new(1.3, color::ink_dim());
        ui.painter().line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], cross);
        ui.painter().line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], cross);
        let clicked = resp.clicked();
        if cut {
            resp.on_hover_text(&k.family);
        }
        (rect, clicked, x.clicked())
    }

    /// The name in its box, or on its way there from the middle of the reel for the `last` one kept.
    fn draw_name(&mut self, ctx: &egui::Context, clip: &egui::Painter, galley: std::sync::Arc<egui::Galley>, spot: egui::Pos2, last: bool) {
        let done = self.reel.flight.map_or(1.0, |(since, _)| ((ctx.input(|i| i.time) - since) / FLIGHT_SECS) as f32);
        if done >= 1.0 {
            self.reel.flight = None;
        }
        let Some((_, from)) = self.reel.flight.filter(|_| last) else {
            clip.galley(spot, galley, color::ink());
            return;
        };
        ctx.request_repaint();
        let left = (1.0 - done.max(0.0)).powi(3);
        let z = 1.0 + (from.height() / NAME_SIZE - 1.0) * left;
        let start = from.center() - galley.size() * (from.height() / NAME_SIZE) / 2.0;
        let at = spot + (start - spot) * left;
        let mut shape = epaint::TextShape::new(egui::Pos2::ZERO, galley, color::ink().gamma_multiply(1.0 - 0.8 * left));
        shape.transform(TSTransform::new(at.to_vec2(), z));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("kept flight"))).add(shape);
    }

    fn backdrops(&mut self, ui: &mut egui::Ui, row: Rect) {
        for (i, b) in Backdrop::ALL.into_iter().enumerate() {
            let at = egui::pos2(row.right() - BACKDROPS_W + (i as f32 + 0.5) * DOT, row.center().y);
            let id = ui.scope_id().with(("backdrop", i));
            let resp = ui.interact(Rect::from_center_size(at, egui::vec2(DOT, DOT)), id, Sense::click());
            let (label, chosen) = (format!("{} background", b.label()), b == self.reel.backdrop);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, &label));
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(b.label());
            ui.painter().circle(at, 10.0, b.palette().card, Stroke::new(1.0, color::ink_muted()));
            if chosen || resp.has_focus() {
                ui.painter().circle_stroke(at, 13.5, Stroke::new(if chosen { 2.0 } else { 1.0 }, color::accent()));
            }
            if resp.clicked() {
                self.reel.backdrop = b;
            }
        }
    }

    /// Goes round ratchet, soft and off, and lets the new one be heard.
    fn sound_button(&mut self, ui: &mut egui::Ui, cell: Rect) {
        let sound = self.reel.sound;
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let label = format!("Sound: {}", sound.as_str());
        let resp = if cell.width() > SOUND_NARROW { widgets::paper_button(&mut ui, &label) } else { widgets::speaker(&mut ui, sound != Sound::Off).on_hover_text(&label) };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if resp.clicked() {
            self.reel.sound = sound.next();
            if let Err(e) = self.reel.sound.write(&self.reel.sound_store) {
                eprintln!("could not remember the sound: {e}");
            }
            let now = ui.input(|i| i.time);
            self.reel.player.tick(self.reel.sound, 6.0, false, now);
        }
    }

    /// Puts the reel on a kept font, in the weight it was kept in. When a filter hides it, the
    /// filter goes.
    pub(crate) fn go_to(&mut self, k: &Kept, visible: &[usize]) {
        self.reel.weights.insert(k.family.clone(), k.stop);
        match visible.iter().position(|&i| self.families[i].name == k.family) {
            Some(at) if !self.reel.comparing => self.reel.spin(at, visible.len()),
            Some(_) => self.reel.open_at(Some(&k.family)),
            None => {
                self.search.clear();
                self.chip = None;
                self.set_collection(None);
                self.set_source(None);
                self.set_my(None);
                self.reel.open_at(Some(&k.family));
                if !self.visible().iter().any(|&i| self.families[i].name == k.family) {
                    self.text.clear();
                }
            }
        }
        self.reel.comparing = false;
    }
}

/// Whether `family` has every letter of `text`.
pub(crate) fn writes(ctx: &egui::Context, family: &FontFamily, text: &str) -> bool {
    ctx.fonts_mut(|f| f.has_glyphs(&FontId::new(NAME_SIZE, family.clone()), text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::View;
    use crate::reel::tests::{Bench, face, key};
    use crate::scan::Face;
    use crate::toast::Undo;
    use eframe::egui::Key;

    /// Families A to F with a Regular and a Bold, on the reel.
    fn bench() -> Bench {
        let faces = ["A", "B", "C", "D", "E", "F"]
            .iter()
            .flat_map(|n| [("Regular", 400), ("Bold", 700)].map(|(s, w)| Face { family: (*n).into(), path: format!("{n}{s}.ttf").into(), ..face(s, w, false, None) }))
            .collect();
        let mut b = Bench::new(faces);
        b.app.view = View::Reel;
        b.run(vec![]);
        b
    }

    fn kept(b: &Bench) -> Vec<(&str, usize)> {
        b.app.reel.kept.iter().map(|k| (k.family.as_str(), k.stop)).collect()
    }

    #[test]
    fn space_keeps_in_the_weight_shown_and_takes_out_again() {
        let mut b = bench();
        b.run(vec![key(Key::ArrowRight), key(Key::Space)]);
        b.run(vec![key(Key::ArrowDown)]);
        b.run(vec![key(Key::Space)]);
        assert_eq!(kept(&b), [("A", 1), ("B", 0)]);
        b.run(vec![key(Key::Space)]);
        assert_eq!(kept(&b), [("A", 1)]);
    }

    #[test]
    fn four_is_the_most_and_it_says_so() {
        let mut b = bench();
        for _ in 0..5 {
            b.run(vec![key(Key::Space)]);
            b.run(vec![key(Key::ArrowDown)]);
        }
        assert_eq!(kept(&b).len(), 4);
        assert_eq!(b.app.toast.as_ref().unwrap().text, "You can compare 4 fonts. Remove one first.");
    }

    #[test]
    fn comparing_needs_two_and_ends_with_escape_or_when_one_is_left() {
        let mut b = bench();
        b.run(vec![key(Key::Space)]);
        b.run(vec![key(Key::C)]);
        assert!(!b.app.reel.comparing, "nothing to compare it with");
        b.run(vec![key(Key::ArrowDown)]);
        b.run(vec![key(Key::Space), key(Key::C)]);
        assert!(b.app.reel.comparing);
        b.run(vec![key(Key::ArrowDown)]);
        assert_eq!(b.app.reel.index, 1, "the reel stands still behind it");
        b.run(vec![key(Key::Escape)]);
        assert!(!b.app.reel.comparing);
        b.run(vec![key(Key::C)]);
        b.app.families.retain(|f| f.name != "B");
        b.run(vec![]);
        assert_eq!((kept(&b), b.app.reel.comparing), (vec![("A", 0)], false));
    }

    #[test]
    fn a_kept_font_a_filter_hides_can_still_be_reached() {
        let mut b = bench();
        b.app.search = "C".into();
        b.run(vec![]);
        b.app.go_to(&Kept { family: "E".into(), stop: 1 }, &[2]);
        b.run(vec![]);
        assert_eq!((b.app.search.as_str(), b.app.reel.index), ("", 4));
        assert_eq!(b.app.reel.weights.get("E"), Some(&1));
    }

    #[test]
    fn picking_stands_on_the_font_and_undo_brings_the_comparison_back() {
        let mut b = bench();
        // Already on, so nothing on this computer is changed.
        b.app.active.extend(["DRegular.ttf", "DBold.ttf"].map(|p| crate::activate::norm(p.as_ref())));
        let all = vec![Kept { family: "A".into(), stop: 0 }, Kept { family: "D".into(), stop: 1 }];
        b.app.reel.kept = all.clone();
        b.app.reel.comparing = true;
        b.run(vec![]);
        b.app.pick(&all[1]);
        b.run(vec![]);
        assert_eq!((kept(&b), b.app.reel.comparing, b.app.reel.index), (vec![], false, 3));
        let Some(Undo::Pick { family, turned_on, kept }) = b.app.toast.take().unwrap().undo else { panic!("no undo") };
        assert!(!turned_on);
        b.app.unpick(&family, turned_on, kept);
        assert_eq!((b.app.reel.kept.clone(), b.app.reel.comparing), (all, true));
    }

    #[test]
    fn the_backdrop_fades_in_and_ends_on_its_own_colours() {
        let mut b = bench();
        b.app.reel.backdrop = Backdrop::Cobalt;
        for _ in 0..120 {
            b.run(vec![]);
        }
        assert_eq!(b.app.reel.stage, Some(Palette::COBALT));
    }

    #[test]
    fn it_draws_at_the_smallest_window_with_four_kept() {
        let mut b = bench();
        b.size = egui::vec2(480.0, 380.0);
        b.app.reel.kept = ["A", "B", "C", "D"].map(|n| Kept { family: n.into(), stop: 0 }).to_vec();
        b.run(vec![]);
        b.app.reel.comparing = true;
        b.run(vec![]);
    }
}
