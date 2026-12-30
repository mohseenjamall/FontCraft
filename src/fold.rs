//! The sidebar's frame: full width or a thin strip, how it slides between the two, and the edge
//! that can be dragged. In a narrow window it is always a strip, and opens over the fonts.
use std::path::PathBuf;

use eframe::egui::{self, Color32, Rect, Sense};

use crate::app::FontApp;
use crate::theme::{color, space};
use crate::widgets;

pub const WIDE: f32 = 220.0;
pub const THIN: f32 = 56.0;
/// Windows up to this wide keep the strip.
const NARROW: f32 = 1000.0;
/// How far the draggable edge reaches past the sidebar.
const EDGE: f32 = 5.0;
/// Pointer travel that turns a press on the edge into a drag.
const DRAG: f32 = 4.0;

struct Drag {
    from: f32,
    moved: f32,
    width: f32,
}

pub struct Fold {
    /// Folded by the person; remembered.
    slim: bool,
    store: PathBuf,
    /// The window is too narrow for the full sidebar.
    narrow: bool,
    /// Open over the fonts in a narrow window.
    peek: bool,
    drag: Option<Drag>,
    /// Sliding: the width it came from, and when it started.
    glide: Option<(f32, f64)>,
}

/// Where the choice is saved; empty when there is no settings folder.
fn file() -> PathBuf {
    crate::platform::app_data_dir().map(|d| d.join("sidebar.txt")).unwrap_or_default()
}

impl Fold {
    pub fn load() -> Self {
        let store = file();
        let slim = std::fs::read_to_string(&store).is_ok_and(|s| s.trim() == "strip");
        Self { slim, store, ..Self::unsaved() }
    }

    /// Open, and saved nowhere.
    pub fn unsaved() -> Self {
        Self { slim: false, store: PathBuf::new(), narrow: false, peek: false, drag: None, glide: None }
    }

    /// Whether the strip shows.
    pub fn thin(&self) -> bool {
        if self.narrow { !self.peek } else { self.slim }
    }

    pub fn narrow(&self) -> bool {
        self.narrow
    }

    /// Open over the fonts, not beside them.
    pub fn over(&self) -> bool {
        self.narrow && self.peek
    }

    /// The room it takes from the fonts.
    fn room(&self) -> f32 {
        if self.narrow || self.slim { THIN } else { WIDE }
    }

    fn target(&self) -> f32 {
        if self.thin() { THIN } else { WIDE }
    }

    fn fit(&mut self, window: f32) {
        let narrow = window <= NARROW;
        if narrow != self.narrow {
            *self = Self { narrow, slim: self.slim, store: std::mem::take(&mut self.store), ..Self::unsaved() };
        }
    }

    /// Folds or opens it, sliding from `from` (where it is now, if not given).
    pub fn set(&mut self, thin: bool, from: Option<f32>, now: f64) {
        let from = from.unwrap_or_else(|| self.width(now));
        if self.narrow {
            self.peek = !thin;
        } else if self.slim != thin {
            self.slim = thin;
            if !self.store.as_os_str().is_empty() {
                let text = if thin { "strip" } else { "full" };
                let saved = self.store.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&self.store, text));
                if let Err(e) = saved {
                    eprintln!("could not remember the sidebar in {}: {e}", self.store.display());
                }
            }
        }
        self.glide = (!crate::platform::less_motion() && from != self.target()).then_some((from, now));
    }

    fn width(&self, now: f64) -> f32 {
        const TIME: f64 = 0.24;
        if let Some(d) = self.drag.as_ref().filter(|d| d.moved >= DRAG) {
            return d.width;
        }
        match self.glide {
            Some((from, since)) if now < since + TIME => {
                let left = 1.0 - ((now - since) / TIME).clamp(0.0, 1.0) as f32;
                egui::lerp(self.target()..=from, left.powi(3))
            }
            _ => self.target(),
        }
    }

    /// The edge at `x` while pressed; `None` once it is let go, which settles on the nearer
    /// width. A press without a drag switches.
    fn pull(&mut self, x: Option<f32>, now: f64) {
        match (x, &mut self.drag) {
            (Some(x), Some(d)) => {
                d.moved = d.moved.max((x - d.from).abs());
                let base = if self.thin() { THIN } else { WIDE };
                if let Some(d) = &mut self.drag {
                    d.width = (base + x - d.from).clamp(THIN, WIDE);
                }
            }
            (Some(x), None) => self.drag = Some(Drag { from: x, moved: 0.0, width: self.target() }),
            (None, Some(_)) => {
                let Some(d) = self.drag.take() else { return };
                let thin = self.thin();
                if d.moved < DRAG {
                    self.set(!thin, None, now);
                } else {
                    // A little travel is enough to change it.
                    let middle = (WIDE + THIN) / 2.0 + if thin { -30.0 } else { 30.0 };
                    self.set(d.width < middle, Some(d.width), now);
                }
            }
            (None, None) => {}
        }
    }
}

impl FontApp {
    pub(crate) fn sidebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.fold.fit(ctx.content_rect().width());
        let busy = egui::Popup::is_any_open(&ctx) || self.dialog_open();
        if !self.dialog_open() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::B)) {
            self.fold_sidebar(!self.fold.thin(), now);
        }
        if self.fold.over() && !busy && !self.naming() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.fold_sidebar(true, now);
        }
        // The fonts get their final room at once; only the sidebar slides, above them.
        let place = egui::Panel::left("sources").exact_size(self.fold.room()).resizable(false).show_separator_line(false).frame(egui::Frame::NONE.fill(color::paper()));
        let rect = place.show(ui, |_| {}).response.rect;
        let width = self.fold.width(now);
        if width != self.fold.target() || self.fold.drag.is_some() {
            ctx.request_repaint();
        }
        let area = egui::Area::new(egui::Id::unique("sidebar")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).fade_in(false);
        let shown = area.show(&ctx, |ui| {
            // One layer for both, so the shade is always above the fonts and below the sidebar.
            if self.fold.over() {
                self.shade(ui, Rect::from_min_max(rect.min, ctx.content_rect().max), now);
            }
            let all = Rect::from_min_size(rect.min, egui::vec2(width + EDGE, rect.height()));
            ui.allocate_rect(all, Sense::click());
            let body = Rect::from_min_size(rect.min, egui::vec2(width, rect.height()));
            ui.painter().rect_filled(body, 0.0, color::SIDEBAR);
            let pad = if self.fold.thin() { egui::vec2(space::S, 14.0) } else { egui::vec2(space::L, space::L) };
            let inside = Rect::from_min_size(body.min, egui::vec2(self.fold.target(), body.height())).shrink2(pad);
            let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("body").max_rect(inside));
            inner.set_clip_rect(body.intersect(ui.clip_rect()));
            widgets::in_chrome(&mut inner, |ui| self.sidebar_body(ui));
            self.edge(ui, body, all.right(), now);
        });
        if self.fold.thin() && self.naming() {
            self.name_beside(&ctx, rect.left_top() + egui::vec2(THIN + 6.0, 120.0));
        }
        if self.fold.over() {
            ctx.move_to_top(shown.response.layer_id);
        }
    }

    pub(crate) fn fold_sidebar(&mut self, thin: bool, now: f64) {
        self.stop_naming();
        self.fold.set(thin, None, now);
    }

    /// Darkens the fonts behind the open sidebar; a click there closes it.
    fn shade(&mut self, ui: &mut egui::Ui, rect: Rect, now: f64) {
        let resp = ui.allocate_rect(rect, Sense::click());
        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(90));
        if resp.clicked() {
            self.fold_sidebar(true, now);
        }
    }

    fn edge(&mut self, ui: &egui::Ui, body: Rect, right: f32, now: f64) {
        let grip = Rect::from_min_max(egui::pos2(body.right() - EDGE, body.top()), egui::pos2(right, body.bottom()));
        let resp = ui.interact(grip, ui.scope_id().with("edge"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let near = ui.rect_contains_pointer(body);
        let pressed = resp.is_pointer_button_down_on();
        let lit = resp.hovered() || pressed;
        if lit {
            let line = Rect::from_center_size(egui::pos2(body.right(), body.center().y), egui::vec2(2.0, body.height()));
            ui.painter().rect_filled(line, 0.0, color::on(crate::theme::Palette::CHROME, color::accent));
        }
        if near || lit {
            let tint = if lit { color::on(crate::theme::Palette::CHROME, color::accent) } else { color::CHROME_TEXT_MUTED };
            ui.painter().rect_filled(Rect::from_center_size(egui::pos2(body.right(), body.center().y), egui::vec2(4.0, 36.0)), 2.0, tint);
        }
        let x = pressed.then(|| ui.input(|i| i.pointer.latest_pos())).flatten().map(|p| p.x);
        if x.is_some() || self.fold.drag.is_some() {
            if x.is_none() {
                self.stop_naming();
            }
            self.fold.pull(x, now);
        } else if resp.clicked() {
            // Pressed and let go within one frame.
            self.fold_sidebar(!self.fold.thin(), now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_window_keeps_the_strip_and_opens_over_the_fonts() {
        let mut f = Fold::unsaved();
        f.fit(1280.0);
        assert_eq!((f.thin(), f.room()), (false, WIDE));
        f.fit(800.0);
        assert_eq!((f.thin(), f.over(), f.room()), (true, false, THIN));
        f.set(false, None, 0.0);
        assert_eq!((f.thin(), f.over(), f.room()), (false, true, THIN), "the fonts do not move");
        f.fit(1280.0);
        assert_eq!((f.thin(), f.over(), f.room()), (false, false, WIDE), "the person's own choice comes back");
    }

    #[test]
    fn the_edge_drags_and_clicks() {
        let mut f = Fold::unsaved();
        f.fit(1280.0);
        f.pull(Some(220.0), 0.0);
        f.pull(Some(150.0), 0.0);
        assert_eq!(f.width(0.0), 150.0);
        f.pull(None, 0.0);
        assert!(f.thin(), "past the middle it folds");
        assert_eq!(f.width(10.0), THIN);
        f.pull(Some(56.0), 10.0);
        f.pull(Some(80.0), 10.0);
        f.pull(None, 10.0);
        assert!(f.thin(), "a short pull springs back");
        f.pull(Some(56.0), 20.0);
        f.pull(None, 20.0);
        assert!(!f.thin(), "a click switches");
    }

    #[test]
    fn the_choice_is_saved() {
        let dir = std::env::temp_dir().join(format!("fontcraft_fold_{}", std::process::id()));
        let store = dir.join("sidebar.txt");
        let mut f = Fold { store: store.clone(), ..Fold::unsaved() };
        f.set(true, None, 0.0);
        let folded = std::fs::read_to_string(&store).unwrap();
        f.set(false, None, 0.0);
        let open = std::fs::read_to_string(&store).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((folded.as_str(), open.as_str()), ("strip", "full"));
    }
}
