//! The reel: one sentence fills the canvas and the fonts turn past it like a wheel. The movement
//! itself lives in `reel_motion.rs` and the drawing in `reel_draw.rs`; this is which font is in the
//! middle, in which weight, and what the hand and keys do.
use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{self, Key, Pos2, Rect, RichText, Sense, Stroke};

use crate::app::{Family, FontApp};
use crate::keep::{Backdrop, Kept};
use crate::reel_motion::Motion;
use crate::sound::{Player, Sound};
use crate::theme::{self, Palette, color, space};

pub const SIZE_MIN: f32 = 40.0;
pub const SIZE_MAX: f32 = 200.0;
pub const SIZE_DEFAULT: f32 = 150.0;

/// One font on the name ruler.
pub(crate) const TICK: f32 = 24.0;
/// Side bar with the names, the same bar without them, and the bar along the bottom.
const RULER_W: f32 = 148.0;
const RULER_NARROW: f32 = 34.0;
pub(crate) const BAR_H: f32 = 58.0;
/// Below this width the names and the guide labels give their room to the sentence.
const WIDE: f32 = 720.0;
/// Pointer travel that turns a press into a drag.
const DRAG: f32 = 4.0;

/// One weight a family can be shown in: a face, and for a variable font the weight to set.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub face: usize,
    pub wght: Option<u16>,
    pub weight: u16,
    pub label: String,
}

/// The usual name of a weight.
fn weight_name(w: u16) -> &'static str {
    match (w + 50) / 100 {
        0 | 1 => "Thin",
        2 => "ExtraLight",
        3 => "Light",
        4 => "Regular",
        5 => "Medium",
        6 => "SemiBold",
        7 => "Bold",
        8 => "ExtraBold",
        _ => "Black",
    }
}

/// The weights to offer for a family, lightest first: upright faces only when there are any, and
/// a variable font stands for every hundred its weight axis covers.
pub fn stops(fam: &Family) -> Vec<Stop> {
    let upright = fam.faces.iter().any(|f| !f.italic);
    let faces = || fam.faces.iter().enumerate().filter(move |(_, f)| f.italic != upright);
    if let Some((face, (min, max))) = faces().find_map(|(i, f)| Some((i, f.wght?))) {
        let mut all: Vec<Stop> = (1..=9)
            .map(|h| h * 100)
            .filter(|w| (min..=max).contains(w))
            .map(|w| Stop { face, wght: Some(w), weight: w, label: weight_name(w).into() })
            .collect();
        if all.is_empty() {
            all.push(Stop { face, wght: None, weight: fam.faces[face].weight, label: fam.faces[face].style.clone() });
        }
        return all;
    }
    let mut all: Vec<Stop> = Vec::new();
    for (face, f) in faces() {
        let stop = Stop { face, wght: None, weight: f.weight, label: f.style.clone() };
        match all.iter_mut().find(|s| s.weight == f.weight) {
            // Widths share a weight ("Bold", "Condensed Bold"): the plain one has the short name.
            Some(same) if stop.label.len() < same.label.len() => *same = stop,
            Some(_) => {}
            None => all.push(stop),
        }
    }
    all.sort_by_key(|s| s.weight);
    all
}

/// The stop closest to Regular.
fn regular(stops: &[Stop]) -> usize {
    (0..stops.len()).min_by_key(|&i| stops[i].weight.abs_diff(400)).unwrap_or(0)
}

/// A press on the reel, until it is let go.
struct Grab {
    from: Pos2,
    pos: f32,
    /// Points of travel for one font.
    unit: f32,
    on_ruler: bool,
    was_moving: bool,
    moved: f32,
    /// Recent (time, position) pairs, for the speed at release.
    trail: Vec<(f64, f32)>,
}

pub struct Reel {
    pub(crate) motion: Motion,
    /// Preview size here; the list keeps its own.
    pub size: f32,
    /// The family in the middle, by name, so it stays there when the list changes around it.
    current: Option<String>,
    /// Where `current` was in the list last frame.
    pub(crate) index: usize,
    /// Moved by the person. Until then the reel stays on the first font while the scan fills the list.
    touched: bool,
    /// Chosen weight per family (index into its `stops`).
    pub(crate) weights: HashMap<String, usize>,
    /// Sentence width at `MEASURE`, per face and weight, for the text it was measured with.
    pub(crate) widths: HashMap<(String, Option<u16>), f32>,
    pub(crate) measured: String,
    /// Size the sentence in the middle was last drawn at.
    pub(crate) middle: f32,
    /// Where the sentences stood last frame.
    pub(crate) rows: Rect,
    grab: Option<Grab>,
    /// Fonts put aside to compare, in the order they were kept.
    pub(crate) kept: Vec<Kept>,
    /// The kept fonts show under each other instead of the reel.
    pub(crate) comparing: bool,
    /// When a font was kept and where its sentence stood: its name flies from there to the row.
    pub(crate) flight: Option<(f64, Rect)>,
    pub(crate) backdrop: Backdrop,
    /// The colours shown now, on their way to the backdrop's.
    pub(crate) stage: Option<Palette>,
    pub(crate) sound: Sound,
    /// Where the choice of sound is saved (empty in tests).
    pub(crate) sound_store: PathBuf,
    pub(crate) player: Player,
    /// Past either end last frame, so hitting it sounds once.
    past_end: bool,
}

impl Reel {
    pub fn new() -> Self {
        Self {
            motion: Motion::new(),
            size: SIZE_DEFAULT,
            current: None,
            index: 0,
            touched: false,
            weights: HashMap::new(),
            widths: HashMap::new(),
            measured: String::new(),
            middle: SIZE_DEFAULT,
            rows: Rect::ZERO,
            grab: None,
            kept: Vec::new(),
            comparing: false,
            flight: None,
            backdrop: Backdrop::Card,
            stage: None,
            sound: Sound::Ratchet,
            sound_store: PathBuf::new(),
            player: Player::default(),
            past_end: false,
        }
    }

    /// A reel that sounds as saved at `store`.
    pub fn with_sound(store: PathBuf) -> Self {
        Self { sound: Sound::read(&store), sound_store: store, ..Self::new() }
    }

    /// Stands on `family` when the reel opens (the one whose details are open), else where it was.
    pub fn open_at(&mut self, family: Option<&str>) {
        self.grab = None;
        if let Some(name) = family {
            self.current = Some(name.to_owned());
            self.touched = true;
        }
        self.motion.place(self.index);
    }

    /// Turns to the font at `index` in the list.
    pub(crate) fn spin(&mut self, index: usize, len: usize) {
        self.grab = None;
        self.touched = true;
        self.motion.spin_to(index as i64, len);
    }

    /// Follows the list as it changes: the same family stays in the middle; when it is gone, the
    /// one that took its place does.
    fn follow(&mut self, names: &[&str]) {
        if names.is_empty() {
            return;
        }
        let here = self.motion.nearest(names.len());
        if !self.touched {
            self.motion.place(0);
        } else if let Some(current) = self.current.as_deref()
            && names.get(self.index) != Some(&current)
        {
            match names.iter().position(|n| *n == current) {
                Some(at) => {
                    self.motion.shift(self.index, at);
                    if let Some(g) = &mut self.grab {
                        g.pos += at as f32 - self.index as f32;
                        g.trail.clear();
                    }
                }
                None => self.motion.place(here),
            }
        }
        self.settle_on(names);
    }

    /// Notes which family is in the middle now.
    fn settle_on(&mut self, names: &[&str]) {
        self.index = self.motion.nearest(names.len());
        if self.current.as_deref() != names.get(self.index).copied() {
            self.current = names.get(self.index).map(|n| (*n).to_owned());
        }
    }

    pub(crate) fn stop_of(&self, fam: &Family, stops: &[Stop]) -> usize {
        self.weights.get(&fam.name).copied().filter(|&i| i < stops.len()).unwrap_or_else(|| regular(stops))
    }
}

impl FontApp {
    pub(crate) fn reel(&mut self, ui: &mut egui::Ui) {
        let visible = self.visible();
        let need = self.text_need();
        let margin = egui::Margin { left: space::XL as i8, right: space::XL as i8, top: 8, bottom: space::M as i8 };
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(color::paper()).inner_margin(margin)).show(ui, |ui| {
            if need != 0 {
                self.filter_notice(ui, need);
            }
            self.forget_missing();
            if !visible.is_empty() {
                self.bulk_bar(ui, &visible);
                ui.add_space(space::XS);
            }
            let room = ui.available_size();
            let (all, _) = ui.allocate_exact_size(room, Sense::hover());
            let row = Rect::from_min_max(egui::pos2(all.left(), all.bottom() - crate::keep::ROW_H), all.max);
            let card = Rect::from_min_max(all.min, egui::pos2(all.right(), row.top() - space::M));
            let stage = self.stage_colors(ui.ctx());
            if self.reel.comparing {
                self.compare_card(ui, card, stage);
            } else if visible.is_empty() {
                let text = self.empty_text();
                let label = egui::Label::new(RichText::new(text).size(theme::size::BODY).color(color::ink_muted()));
                ui.put(card, label);
            } else {
                self.reel_card(ui, card, stage, &visible);
            }
            // A click on a kept font can change the list, so the row goes last.
            if !visible.is_empty() || !self.reel.kept.is_empty() {
                self.kept_row(ui, row, &visible);
            }
        });
    }

    /// The colours of the reel this frame: it fades from one backdrop to the next.
    fn stage_colors(&mut self, ctx: &egui::Context) -> Palette {
        let to = self.reel.backdrop.palette();
        let from = self.reel.stage.unwrap_or(to);
        let left = if from == to || crate::platform::less_motion() { 0.0 } else { (-14.0 * ctx.input(|i| i.stable_dt)).exp() };
        let mut now = from.toward(&to, 1.0 - left);
        // Rounding would stop the last few steps short.
        if left == 0.0 || now == from {
            now = to;
        } else {
            ctx.request_repaint();
        }
        self.reel.stage = Some(now);
        now
    }

    fn reel_card(&mut self, ui: &mut egui::Ui, card: Rect, stage_colors: Palette, visible: &[usize]) {
        let hairline = Stroke::new(1.0, stage_colors.canvas_line);
        ui.painter().rect(card, theme::radius::CARD, stage_colors.card, hairline, egui::StrokeKind::Inside);
        let wide = card.width() >= WIDE;
        let ruler_w = if wide { RULER_W } else { RULER_NARROW };
        let bar = Rect::from_min_max(egui::pos2(card.left(), card.bottom() - BAR_H), card.max);
        let stage = Rect::from_min_max(card.min, egui::pos2(card.right(), bar.top())).shrink(1.0);
        let rows = Rect::from_min_max(egui::pos2(stage.left() + space::L, stage.top()), egui::pos2(stage.right() - ruler_w, stage.bottom()));
        let ruler = Rect::from_min_max(egui::pos2(rows.right(), stage.top()), stage.max);

        let names: Vec<&str> = visible.iter().map(|&i| self.families[i].name.as_str()).collect();
        self.reel.follow(&names);
        let resp = ui.interact(stage, ui.scope_id().with("reel"), Sense::click_and_drag());
        let was = self.reel.index;
        let act = self.reel_input(ui, &resp, rows, ruler, visible);
        let now = ui.input(|i| i.time);
        let dt = ui.input(|i| i.stable_dt);
        self.reel.player.wake(self.reel.sound);
        self.reel.motion.calm = crate::platform::less_motion();
        let moving = self.reel.motion.advance(dt, now, visible.len());
        let names: Vec<&str> = visible.iter().map(|&i| self.families[i].name.as_str()).collect();
        self.reel.settle_on(&names);
        if self.reel.index != was {
            self.reel.touched = true;
            self.reel.player.tick(self.reel.sound, self.reel.motion.speed(), false, now);
        }
        let past_end = self.reel.motion.past_end(visible.len());
        if past_end && !self.reel.past_end && self.reel.motion.speed() > 1.5 {
            self.reel.player.tick(self.reel.sound, self.reel.motion.speed(), true, now);
        }
        self.reel.past_end = past_end;
        if moving {
            self.loader.moving = true;
            ui.ctx().request_repaint();
        }

        self.reel.rows = rows;
        color::on(stage_colors, || {
            self.reel_sentences(ui, rows, wide, visible);
            self.reel_names(ui, ruler, wide, resp.hovered(), visible);
            if resp.has_focus() {
                ui.painter().rect_stroke(card, theme::radius::CARD, Stroke::new(2.0, color::accent()), egui::StrokeKind::Inside);
            }
            self.reel_bar(ui, bar, wide, visible[self.reel.index]);
        });

        let fam = &self.families[visible[self.reel.index]];
        let (name, count, at) = (fam.name.clone(), visible.len(), self.reel.index + 1);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Font reel: {name}, {at} of {count}")));
        self.collection_menu_on(&resp, &name);
        if act {
            self.open_reel_details(visible[self.reel.index]);
        } else if self.reel.motion.at_rest() && self.selected.as_ref().is_some_and(|s| *s != name) {
            // The details panel stays with the reel, once it stops.
            self.open_reel_details(visible[self.reel.index]);
        }
    }

    /// Shows the details of family `i` on the weight the reel shows it in.
    pub(crate) fn open_reel_details(&mut self, i: usize) {
        let fam = &self.families[i];
        let stops = stops(fam);
        self.selected_face = stops.get(self.reel.stop_of(fam, &stops)).map_or(0, |s| s.face);
        self.selected = Some(fam.name.clone());
    }

    /// Wheel, touchpad, hand and keys. True when the details should open.
    fn reel_input(&mut self, ui: &mut egui::Ui, resp: &egui::Response, rows: Rect, ruler: Rect, visible: &[usize]) -> bool {
        let len = visible.len();
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        // A hand on the reel wins over the wheel.
        if self.reel.grab.is_none() && ui.rect_contains_pointer(resp.rect) {
            let turns: Vec<(egui::MouseWheelUnit, f32)> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { unit, delta, modifiers, .. } if !modifiers.command && delta.y != 0.0 => Some((*unit, -delta.y)),
                        _ => None,
                    })
                    .collect()
            });
            for (unit, by) in turns {
                self.reel.touched = true;
                match unit {
                    egui::MouseWheelUnit::Point => self.reel.motion.touch(by, now, len),
                    // Windows reports a touchpad as small parts of a wheel notch.
                    egui::MouseWheelUnit::Line if by.abs() < 0.5 => self.reel.motion.touch(by * 100.0, now, len),
                    egui::MouseWheelUnit::Line => self.reel.motion.wheel(by, now, len),
                    egui::MouseWheelUnit::Page => self.reel.motion.step_by(10 * by.signum() as i64, len),
                }
            }
        }
        let clicked = self.reel_hand(ui, resp, rows, ruler, len, now);
        self.reel_hover_weight(ui, resp, rows, visible);
        let keyed = self.reel_keys(ui, resp, visible);
        clicked || keyed
    }

    /// Dragging turns the reel, a flick keeps it turning, and a click goes to what was clicked.
    /// True when the sentence in the middle was clicked.
    fn reel_hand(&mut self, ui: &egui::Ui, resp: &egui::Response, rows: Rect, ruler: Rect, len: usize, now: f64) -> bool {
        let (pressed, down, pointer) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.latest_pos()));
        let half = self.middle_half();
        let reel = &mut self.reel;
        if reel.grab.is_none()
            && pressed
            // A quick tap can press and let go within one frame.
            && (resp.is_pointer_button_down_on() || resp.clicked())
            && let Some(at) = pointer
        {
            let on_ruler = ruler.contains(at);
            reel.touched = true;
            reel.grab = Some(Grab {
                from: at,
                pos: reel.motion.pos,
                unit: if on_ruler { TICK } else { rows.height() * 0.27 },
                on_ruler,
                was_moving: !reel.motion.at_rest(),
                moved: 0.0,
                trail: vec![(now, reel.motion.pos)],
            });
            reel.motion.grab();
        }
        if reel.grab.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let Some(g) = &mut reel.grab else { return false };
        if let Some(at) = pointer {
            let y = at.y - g.from.y;
            g.moved = g.moved.max(y.abs());
            if g.moved > DRAG && down {
                reel.motion.drag_to(g.pos - y / g.unit, len);
                if g.trail.last().is_none_or(|t| t.1 != reel.motion.pos) {
                    g.trail.push((now, reel.motion.pos));
                }
                while g.trail.len() > 2 && now - g.trail[0].0 > 0.09 {
                    g.trail.remove(0);
                }
            }
        }
        if down {
            return false;
        }
        let g = reel.grab.take().expect("checked above");
        if g.moved > DRAG {
            // Held still before letting go: no flick.
            let vel = match (g.trail.first(), g.trail.last()) {
                (Some(a), Some(b)) if now - b.0 < 0.08 => (b.1 - a.1) / ((b.0 - a.0) as f32).max(0.008),
                _ => 0.0,
            };
            reel.motion.release(vel);
            return false;
        }
        let d = g.from.y - rows.center().y;
        if g.was_moving {
            reel.motion.release(0.0);
        } else if g.on_ruler {
            reel.motion.spin_to((reel.motion.pos + d / TICK).round() as i64, len);
        } else if d.abs() > half {
            reel.motion.step_by(d.signum() as i64, len);
        } else {
            let here = reel.motion.nearest(len);
            reel.motion.place(here);
            return true;
        }
        false
    }

    /// Half the height of the sentence in the middle, as last drawn.
    fn middle_half(&self) -> f32 {
        self.reel.middle * 0.5
    }

    /// Moving the pointer across the sentence runs through its weights.
    fn reel_hover_weight(&mut self, ui: &egui::Ui, resp: &egui::Response, rows: Rect, visible: &[usize]) {
        if !self.reel.motion.at_rest() || !resp.hovered() || self.reel.grab.is_some() {
            return;
        }
        let (at, by) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.delta()));
        let Some(at) = at.filter(|p| by.x != 0.0 && rows.contains(*p) && (p.y - rows.center().y).abs() < self.middle_half()) else { return };
        let fam = &self.families[visible[self.reel.index]];
        let n = stops(fam).len();
        if n > 1 {
            let k = (((at.x - rows.left()) / rows.width() * n as f32) as usize).min(n - 1);
            self.reel.weights.insert(fam.name.clone(), k);
        }
    }

    /// Keys work whenever nothing else has the keyboard. True when Enter asked for the details.
    fn reel_keys(&mut self, ui: &egui::Ui, resp: &egui::Response, visible: &[usize]) -> bool {
        let ctx = ui.ctx();
        if resp.has_focus() {
            let filter = egui::EventFilter { vertical_arrows: true, horizontal_arrows: true, ..Default::default() };
            ctx.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        }
        let elsewhere = ctx.memory(|m| m.focused()).is_some_and(|id| id != resp.id);
        if elsewhere || egui::Popup::is_any_open(ctx) || self.dialog_open() {
            return false;
        }
        let keys: Vec<Key> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => Some(*key),
                    _ => None,
                })
                .collect()
        });
        let len = visible.len();
        let mut open = false;
        for key in keys {
            let motion = &mut self.reel.motion;
            match key {
                Key::ArrowDown => motion.step_by(1, len),
                Key::ArrowUp => motion.step_by(-1, len),
                Key::PageDown => motion.step_by(10, len),
                Key::PageUp => motion.step_by(-10, len),
                Key::Home => motion.spin_to(0, len),
                Key::End => motion.spin_to(len as i64 - 1, len),
                Key::ArrowRight => self.reel_weight(visible[self.reel.index], 1),
                Key::ArrowLeft => self.reel_weight(visible[self.reel.index], -1),
                Key::Enter => open = true,
                Key::Space => self.keep(visible[self.reel.index], ctx.input(|i| i.time)),
                Key::C if self.reel.kept.len() > 1 => self.compare(true),
                Key::Escape => self.selected = None,
                _ => continue,
            }
            self.reel.touched = true;
        }
        open
    }

    /// One weight heavier or lighter for family `i`.
    fn reel_weight(&mut self, i: usize, by: isize) {
        let fam = &self.families[i];
        let stops = stops(fam);
        let k = self.reel.stop_of(fam, &stops).saturating_add_signed(by).min(stops.len().saturating_sub(1));
        self.reel.weights.insert(fam.name.clone(), k);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scan::Face;

    pub(crate) fn face(style: &str, weight: u16, italic: bool, wght: Option<(u16, u16)>) -> Face {
        Face {
            path: format!("{style}.ttf").into(),
            index: 0,
            family: "F".into(),
            style: style.into(),
            weight,
            italic,
            script: 0,
            scripts: 1,
            variable: wght.is_some(),
            wght,
            source: 0,
        }
    }

    fn labels(faces: Vec<Face>) -> Vec<String> {
        stops(&Family::new("F".into(), faces)).into_iter().map(|s| s.label).collect()
    }

    #[test]
    fn weights_are_upright_and_plain_widths() {
        let faces = vec![
            face("Regular", 400, false, None),
            face("Italic", 400, true, None),
            face("Condensed Bold", 700, false, None),
            face("Bold", 700, false, None),
        ];
        assert_eq!(labels(faces), ["Regular", "Bold"]);
        assert_eq!(labels(vec![face("Italic", 400, true, None)]), ["Italic"], "an italic-only family still shows");
    }

    #[test]
    fn a_variable_font_offers_the_weights_its_axis_covers() {
        assert_eq!(labels(vec![face("Regular", 400, false, Some((300, 700)))]), ["Light", "Regular", "Medium", "SemiBold", "Bold"]);
        assert_eq!(labels(vec![face("Odd", 410, false, Some((410, 420)))]), ["Odd"], "an axis between hundreds keeps its own face");
        let fam = Family::new("F".into(), vec![face("Regular", 400, false, Some((100, 900)))]);
        assert_eq!(regular(&stops(&fam)), 3);
    }

    #[test]
    fn the_same_family_stays_in_the_middle_as_the_list_changes() {
        let mut r = Reel::new();
        r.follow(&["B", "D"]);
        r.follow(&["A", "B", "D"]);
        assert_eq!(r.current.as_deref(), Some("A"), "untouched, it stays at the start while fonts arrive");
        r.touched = true;
        r.motion.place(2);
        r.settle_on(&["A", "B", "D"]);
        r.follow(&["A", "B", "C", "D", "E"]);
        assert_eq!((r.current.as_deref(), r.index), (Some("D"), 3));
        r.follow(&["A", "B"]);
        assert_eq!((r.current.as_deref(), r.index), (Some("B"), 1), "gone: the nearest one left");
        r.follow(&[]);
        r.follow(&["A", "B", "C"]);
        assert_eq!(r.current.as_deref(), Some("B"));
    }

    #[test]
    fn opens_on_the_family_whose_details_are_open() {
        let mut r = Reel::new();
        r.open_at(Some("C"));
        r.follow(&["A", "B", "C"]);
        assert_eq!((r.current.as_deref(), r.motion.pos), (Some("C"), 2.0));
    }

    /// The real view in a window that is not there.
    pub(crate) struct Bench {
        pub app: FontApp,
        pub ctx: egui::Context,
        pub clock: f64,
        pub size: egui::Vec2,
    }

    impl Bench {
        pub fn new(faces: Vec<Face>) -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            Self { app: FontApp::for_test(1, faces), ctx, clock: 0.0, size: egui::vec2(1000.0, 700.0) }
        }

        pub fn frame(&mut self, events: Vec<egui::Event>) {
            self.clock += 1.0 / 60.0;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
            let input = egui::RawInput { screen_rect, time: Some(self.clock), events, ..Default::default() };
            self.ctx.run_ui(input, |ui| self.app.reel(ui)).textures_delta.clear();
        }

        /// Frames with these events in the first one, until the reel stands still.
        pub fn run(&mut self, events: Vec<egui::Event>) {
            self.frame(events);
            for _ in 0..400 {
                if self.app.reel.motion.at_rest() || self.app.reel.grab.is_some() {
                    return;
                }
                self.frame(vec![]);
            }
            panic!("the reel never stopped");
        }
    }

    pub(crate) fn key(key: Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
    }

    fn wheel(lines: f32) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, lines),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        }
    }

    fn button(at: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    #[test]
    fn keys_wheel_and_clicks_reach_the_reel() {
        let faces = ["A", "B", "C", "D", "E", "F"]
            .iter()
            .flat_map(|n| [("Regular", 400), ("Bold", 700)].map(|(s, w)| Face { family: (*n).into(), ..face(s, w, false, None) }))
            .collect();
        let mut b = Bench::new(faces);
        let now = |app: &FontApp| app.reel.current.clone().unwrap();
        b.run(vec![]);
        assert_eq!(now(&b.app), "A");
        b.run(vec![key(Key::ArrowDown), key(Key::ArrowDown)]);
        assert_eq!(now(&b.app), "C");
        b.run(vec![key(Key::ArrowRight)]);
        assert_eq!(b.app.reel.weights.get("C"), Some(&1));

        let middle = egui::pos2(400.0, 340.0);
        b.run(vec![egui::Event::PointerMoved(middle)]);
        b.run(vec![wheel(-1.0)]);
        assert_eq!(now(&b.app), "D", "scrolling down goes down the list");
        assert_eq!(b.app.selected, None);

        b.run(vec![button(middle, true)]);
        b.run(vec![button(middle, false)]);
        assert_eq!(b.app.selected.as_deref(), Some("D"), "a click on the sentence opens its details");
        b.run(vec![key(Key::ArrowUp)]);
        b.run(vec![]);
        assert_eq!(b.app.selected.as_deref(), Some("C"), "the details follow the reel");
        assert_eq!(b.app.selected_face, 1, "in the weight chosen for C");
        b.run(vec![key(Key::Escape)]);
        assert_eq!(b.app.selected, None);
        b.run(vec![button(middle, true), button(middle, false)]);
        assert_eq!(b.app.selected.as_deref(), Some("C"), "a tap within one frame counts");
    }

    #[test]
    fn dragging_turns_the_reel_without_opening_anything() {
        let faces = (0..30).map(|i| Face { family: format!("F{i:02}"), ..face("Regular", 400, false, None) }).collect();
        let mut b = Bench::new(faces);
        b.run(vec![egui::Event::PointerMoved(egui::pos2(400.0, 340.0))]);
        b.frame(vec![button(egui::pos2(400.0, 340.0), true)]);
        for i in 1..=10 {
            b.frame(vec![egui::Event::PointerMoved(egui::pos2(400.0, 340.0 - 30.0 * i as f32))]);
        }
        b.frame(vec![button(egui::pos2(400.0, 40.0), false)]);
        b.run(vec![]);
        assert!(b.app.reel.index >= 2, "300 points up is past two fonts, got {}", b.app.reel.index);
        assert_eq!(b.app.selected, None);
    }

    #[test]
    fn typing_in_a_field_leaves_the_reel_alone() {
        let faces = ["A", "B"].map(|n| Face { family: n.into(), ..face("Regular", 400, false, None) }).to_vec();
        let mut app = FontApp::for_test(1, faces);
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut text = String::new();
        for i in 0..3 {
            let events = if i == 2 { vec![key(Key::ArrowDown), key(Key::Enter)] } else { vec![] };
            let input = egui::RawInput { events, time: Some(i as f64 / 60.0), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::Panel::top("t").show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut text)).request_focus());
                app.reel(ui);
            });
            out.textures_delta.clear();
        }
        assert_eq!((app.reel.index, app.selected.clone()), (0, None));
    }
}
