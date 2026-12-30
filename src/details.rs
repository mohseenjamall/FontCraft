//! The details panel: a family's switch and collections, then its styles, sizes or characters.
//! It stands beside the fonts, or takes their place in a narrow window.
use std::sync::Arc;

use eframe::egui::{self, FontFamily, FontId, Galley, Rect, RichText, Sense, Stroke};

use crate::activate;
use crate::app::{FontApp, Family, all_active};
use crate::cards::{from_right, sample_galley};
use crate::reel::{Stop, weight_name};
use crate::reel_draw::{MEASURE, baseline, lay_out, one_line};
use crate::scan::Face;
use crate::theme::{self, color, radius, size, space};
use crate::toast::Toast;
use crate::widgets;

const WIDTH: f32 = 344.0;
/// Kept for the fonts beside it.
const LEAVE: f32 = 380.0;
const BIG: f32 = 56.0;
const SIZES: [f32; 6] = [12.0, 14.0, 18.0, 24.0, 32.0, 48.0];
/// Room for the size beside its sample.
const SIZE_W: f32 = 44.0;
const STYLE_H: f32 = 38.0;
const STYLE_PX: f32 = 20.0;

/// One tab of the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Styles,
    Sizes,
    Characters,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Styles, Self::Sizes, Self::Characters];
}

/// Which style is chosen: a face, and for a variable font the weight to set.
pub type Style = (usize, Option<u16>);

/// Every style of a family, upright before italic and lightest first. A variable font stands for
/// each hundred of its weight axis.
pub fn styles(fam: &Family) -> Vec<Stop> {
    let mut all: Vec<(bool, Stop)> = Vec::new();
    for (face, f) in fam.faces.iter().enumerate() {
        let (min, max) = f.wght.unwrap_or((1, 0));
        let steps: Vec<u16> = (1..=9).map(|h| h * 100).filter(|w| (min..=max).contains(w)).collect();
        if steps.is_empty() {
            all.push((f.italic, Stop { face, wght: None, weight: f.weight, label: f.style.clone() }));
        }
        for w in steps {
            let label = match (weight_name(w), f.italic) {
                ("Regular", true) => "Italic".to_owned(),
                (name, true) => format!("{name} Italic"),
                (name, false) => name.to_owned(),
            };
            all.push((f.italic, Stop { face, wght: Some(w), weight: w, label }));
        }
    }
    // Widths share a weight: the plain one has the shorter name and comes first.
    all.sort_by(|(a_it, a), (b_it, b)| (a_it, a.weight, a.label.len(), &a.label).cmp(&(b_it, b.weight, b.label.len(), &b.label)));
    all.into_iter().map(|(_, s)| s).collect()
}

/// The row of `styles` that is chosen, or the one closest to Regular.
fn chosen(styles: &[Stop], style: Option<Style>) -> usize {
    let same = |s: &Stop| style.is_some_and(|(face, wght)| s.face == face && (s.wght == wght || wght.is_none()));
    let exact = styles.iter().position(|s| Some((s.face, s.wght)) == style);
    exact.or_else(|| styles.iter().position(same)).unwrap_or_else(|| crate::reel::regular(styles))
}

/// What the collections button says.
fn collections_label(names: &[&str]) -> String {
    match names {
        [] => "Add to collection".into(),
        [one] => (*one).to_owned(),
        more => format!("{} collections", more.len()),
    }
}

/// The chosen style, ready to draw in.
struct Shown {
    face: Face,
    font: FontFamily,
    wght: Option<u16>,
    text: String,
    /// The font has every letter of `text`; otherwise the interface font stands in.
    has_all: bool,
}

impl Shown {
    fn galley(&self, ctx: &egui::Context, px: f32, width: f32) -> Arc<Galley> {
        let (font, wght) = if self.has_all { (&self.font, self.wght) } else { (&FontFamily::Proportional, None) };
        sample_galley(ctx, &self.text, font, wght, px, width, usize::MAX)
    }

    fn ink(&self) -> egui::Color32 {
        if self.has_all { color::ink() } else { color::ink_muted() }
    }

    /// Where the sample starts, so its letters touch the side they are read from.
    fn left(&self, galley: &Galley, room: egui::Rangef) -> f32 {
        let ink = galley.mesh_bounds;
        if from_right(&self.text) { room.max - ink.right() } else { room.min - ink.left() }
    }
}

impl FontApp {
    /// True when the panel took the place of the fonts.
    pub(crate) fn details(&mut self, ui: &mut egui::Ui) -> bool {
        let ctx = ui.ctx().clone();
        let found = self.selected.as_ref().and_then(|name| self.families.iter().position(|f| &f.name == name));
        let time = if crate::platform::less_motion() { 0.0 } else { 0.24 };
        let open = ctx.animate_bool_with_time_and_easing(egui::Id::unique("details open"), found.is_some(), time, egui::emath::easing::cubic_out);
        let Some(i) = found else { return false };
        let busy = egui::Popup::is_any_open(&ctx) || self.dialog_open() || self.fold.over() || self.naming() || ctx.text_edit_focused();
        if !busy && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.selected = None;
            return false;
        }
        let instead = self.fold.narrow();
        let frame = egui::Frame::NONE.fill(color::paper());
        if instead {
            self.stage = egui::CentralPanel::default().frame(frame).show(ui, |ui| self.details_body(ui, i, true, 0.0)).response.rect;
        } else {
            let most = (ui.available_width() - LEAVE).max(WIDTH);
            egui::Panel::right("details")
                .default_size(WIDTH)
                .min_size(300.0)
                .max_size(most)
                .resizable(true)
                .frame(frame)
                .show(ui, |ui| self.details_body(ui, i, false, 1.0 - open));
        }
        instead
    }

    /// The panel itself, `away` (0 to 1) of its width still off the side.
    fn details_body(&mut self, ui: &mut egui::Ui, i: usize, instead: bool, away: f32) {
        let room = ui.max_rect();
        ui.allocate_rect(room, Sense::hover());
        let rect = room.translate(egui::vec2(away * room.width(), 0.0));
        ui.painter().rect_filled(rect.intersect(room), 0.0, color::card());
        if !instead {
            ui.painter().vline(rect.left() + 0.5, rect.y_range(), Stroke::new(1.0, color::canvas_line()));
        }
        let inside = Rect::from_min_max(rect.min + egui::vec2(space::L, space::L), rect.max - egui::vec2(space::L, 0.0));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(inside));
        inner.set_clip_rect(room.intersect(ui.clip_rect()));
        let ui = &mut inner;
        ui.visuals_mut().override_text_color = Some(color::ink());
        ui.visuals_mut().selection.bg_fill = color::selected();
        ui.visuals_mut().selection.stroke.color = color::ink();
        ui.spacing_mut().item_spacing.y = 0.0;

        let name = self.families[i].name.clone();
        let mut close = false;
        if instead {
            close = widgets::paper_button(ui, "Back to fonts").clicked();
            ui.add_space(space::S);
        }
        let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), Sense::hover());
        let title = one_line(ui.ctx(), &name, size::DETAIL, head.width() - if instead { 0.0 } else { 36.0 });
        let elided = title.elided;
        let title_rect = Rect::from_min_size(egui::pos2(head.left(), head.center().y - title.size().y / 2.0), title.size());
        ui.painter().galley(title_rect.min, title, color::ink());
        if elided {
            ui.interact(title_rect, ui.scope_id().with("title"), Sense::hover()).on_hover_text(&name);
        }
        if !instead {
            close = widgets::close(ui, ui.scope_id().with("close"), head.right_center() - egui::vec2(12.0, 0.0), "Close details").clicked();
        }
        self.status(ui, i, &name);
        self.notes(ui, i, &name);
        self.notice_box(ui);
        let labels = Tab::ALL.map(|t| format!("{t:?}"));
        let at = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0);
        if let Some(t) = widgets::tabs(ui, &labels, at) {
            self.tab = Tab::ALL[t];
        }
        self.tab_body(ui, i, &name);
        if close {
            self.selected = None;
        }
    }

    /// The switch, what it means, and the collections the font is in.
    fn status(&mut self, ui: &mut egui::Ui, i: usize, name: &str) {
        const LINE: f32 = 36.0;
        ui.add_space(6.0);
        let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), LINE), Sense::hover());
        ui.add_space(10.0);
        let fam = &self.families[i];
        let (on, lock) = (all_active(&self.active, &self.disabled, fam), Self::lock(fam));
        let mut left = line.left();
        if lock.is_none() {
            let resp = widgets::switch(ui, ui.scope_id().with("switch"), egui::pos2(left + 37.0, line.center().y), on);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
            if resp.on_hover_text(if on { "Turn off" } else { "Turn on" }).clicked() {
                self.toggle(name);
            }
            left += 50.0;
        }
        let names: Vec<&str> = self.mine.groups.iter().enumerate().filter(|(g, _)| self.mine.contains(*g, name)).map(|(_, g)| g.name.as_str()).collect();
        let label = collections_label(&names);
        let spot = Rect::from_min_max(egui::pos2(line.center().x, line.top()), line.max);
        // A long collection name is cut, not the status.
        let label = cut(ui, &label, spot.width() - 2.0 * space::M);
        let button = ui.scope_builder(egui::UiBuilder::new().max_rect(spot).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| widgets::paper_button(ui, &label)).inner;
        let popup = egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        widgets::menu(popup, |ui| self.collection_menu(ui, name));
        let text = match (lock.is_some(), on) {
            (true, _) => "On, needs admin",
            (false, true) => "On in all your apps",
            (false, false) => "Off in all your apps",
        };
        let text = one_line(ui.ctx(), text, size::BODY, button.rect.left() - left - space::S);
        ui.painter().galley(egui::pos2(left, line.center().y - text.size().y / 2.0), text, color::ink_dim());
    }

    /// What else there is to know about switching this font.
    fn notes(&self, ui: &mut egui::Ui, i: usize, name: &str) {
        let fam = &self.families[i];
        let files = fam.files();
        let mut notes = Vec::new();
        if let Some(reason) = Self::lock(fam) {
            notes.push(if cfg!(windows) { "Windows owns this font. Changing it needs admin.".to_owned() } else { format!("{reason}.") });
        } else {
            if files.iter().any(|f| self.fontbase_files.contains(&activate::norm(f))) {
                notes.push("FontBase may still show this font as on until you open it there.".to_owned());
            }
            let others: Vec<&str> = self.families.iter().filter(|f| f.name != name && f.faces.iter().any(|x| files.contains(&x.path))).map(|f| f.name.as_str()).collect();
            if !others.is_empty() {
                notes.push(format!("Also in this file: {}. They turn on and off together.", others.join(", ")));
            }
        }
        for note in notes {
            ui.add(egui::Label::new(RichText::new(note).size(size::SECONDARY).color(color::ink_dim())).wrap());
            ui.add_space(10.0);
        }
    }

    fn tab_body(&mut self, ui: &mut egui::Ui, i: usize, name: &str) {
        let styles = styles(&self.families[i]);
        let k = chosen(&styles, self.style);
        let shown = self.shown(ui.ctx(), i, &styles[k]);
        // Each tab and font starts at its own top.
        let area = egui::ScrollArea::vertical().id_salt((name, self.tab as u8)).auto_shrink(false);
        match (self.tab, shown) {
            (Tab::Characters, None) => loading(ui, "Loading characters…"),
            (Tab::Characters, Some(s)) => {
                let first = self.families[i].script();
                if let Some(c) = self.charmap.show(ui, area, &s.face, first, &s.font, s.wght) {
                    self.toast = Some(Toast::new(format!("Copied {c}, U+{:04X}", c as u32)));
                }
            }
            (Tab::Sizes, shown) => {
                area.show(ui, |ui| {
                    ui.add_space(10.0);
                    if let Some(s) = shown {
                        sizes(ui, &s);
                    }
                });
            }
            (Tab::Styles, shown) => {
                area.show(ui, |ui| {
                    ui.add_space(space::M);
                    match &shown {
                        Some(s) => hero(ui, s),
                        // Keeps the list in place while the font loads.
                        None => ui.add_space(BIG * 1.3),
                    }
                    ui.add_space(space::S);
                    for (n, s) in styles.iter().enumerate() {
                        if self.style_row(ui, i, s, n == k) {
                            self.style = Some((s.face, s.wght));
                        }
                    }
                    self.file(ui, i, styles[k].face, name);
                });
            }
        }
    }

    /// The chosen style with what to write in it, or `None` while its font loads.
    fn shown(&mut self, ctx: &egui::Context, i: usize, stop: &Stop) -> Option<Shown> {
        let face = self.families[i].faces[stop.face].clone();
        let font = self.loader.family(&face)?;
        let typed = self.text.trim();
        let text = if typed.is_empty() { crate::samples::short_sample(self.families[i].script()).to_owned() } else { typed.replace(['\n', '\r'], " ") };
        let has_all = ctx.fonts_mut(|f| f.has_glyphs(&FontId::new(MEASURE, font.clone()), &text));
        Some(Shown { face, font, wght: stop.wght, text, has_all })
    }

    /// One style, its name written in it. True when it was chosen.
    fn style_row(&mut self, ui: &mut egui::Ui, i: usize, stop: &Stop, chosen: bool) -> bool {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width() - space::S, STYLE_H), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return false;
        }
        let resp = ui.interact(rect, ui.scope_id().with(("style", stop.face, stop.wght)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, &stop.label));
        if chosen || resp.hovered() {
            ui.painter().rect_filled(rect, radius::CONTROL, if chosen { color::selected() } else { color::canvas_hover() });
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(rect, radius::CONTROL, Stroke::new(1.0, color::accent()), egui::StrokeKind::Inside);
        }
        let inner = rect.shrink2(egui::vec2(10.0, 0.0));
        let number = ui.painter().layout_no_wrap(stop.weight.to_string(), FontId::new(size::META, theme::mono()), color::ink_dim());
        let end = inner.right() - number.size().x;
        ui.painter().galley(egui::pos2(end, rect.center().y - number.size().y / 2.0), number, color::ink_dim());
        let own = self.loader.family(&self.families[i].faces[stop.face]);
        // An Arabic font can be without Latin letters, and its name would be a row of boxes.
        let has = |f: &FontFamily| ui.ctx().fonts_mut(|x| x.has_glyphs(&FontId::new(STYLE_PX, f.clone()), &stop.label));
        let label = match &own {
            Some(f) if has(f) => lay_out(ui.ctx(), &stop.label, f, stop.wght, STYLE_PX),
            _ => lay_out(ui.ctx(), &stop.label, &FontFamily::Proportional, None, size::TITLE),
        };
        let tint = if own.is_some() { color::ink() } else { color::ink_muted() };
        let clip = Rect::from_min_max(egui::pos2(inner.left(), rect.top()), egui::pos2(end - space::M, rect.bottom()));
        // Centred by the letters: fonts leave very different room around them.
        let y = rect.center().y - label.mesh_bounds.center().y;
        ui.painter_at(clip.intersect(ui.clip_rect())).galley(egui::pos2(inner.left(), y), label, tint);
        resp.clicked()
    }

    /// Where the font lives, and a way off the list for one added by itself.
    fn file(&mut self, ui: &mut egui::Ui, i: usize, face: usize, name: &str) {
        ui.add_space(22.0);
        widgets::paper_section_label(ui, "File");
        ui.add_space(space::S);
        let path = self.families[i].faces[face].path.display().to_string();
        ui.add(egui::Label::new(RichText::new(path).font(FontId::new(size::META, theme::mono())).color(color::ink_dim())).wrap());
        if self.can_remove_added(&self.families[i]) {
            ui.add_space(10.0);
            if widgets::paper_button(ui, "Remove from list").on_hover_text("The font file stays on your disk").clicked() {
                self.remove_added_family(name);
            }
        }
        ui.add_space(18.0);
    }
}

fn loading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(space::M);
    ui.label(RichText::new(text).color(color::ink_muted()));
}

/// `text` cut with "…" to fit a button.
fn cut(ui: &egui::Ui, text: &str, width: f32) -> String {
    let wide = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), FontId::new(size::BODY, theme::medium()), color::ink()).size().x;
    if wide(text) <= width {
        return text.to_owned();
    }
    let mut short = text.to_owned();
    while short.pop().is_some() {
        let t = format!("{}…", short.trim_end());
        if wide(&t) <= width {
            return t;
        }
    }
    "…".into()
}

/// The sample at the top of the styles.
fn hero(ui: &mut egui::Ui, s: &Shown) {
    let width = ui.available_width() - space::S;
    let galley = s.galley(ui.ctx(), BIG, width);
    let ink = galley.mesh_bounds;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, ink.height().max(BIG) + space::L), Sense::hover());
    let x = s.left(&galley, rect.x_range());
    ui.painter().galley(egui::pos2(x, rect.center().y - ink.center().y), galley, s.ink());
    if !s.has_all {
        ui.label(RichText::new("Doesn’t have these letters").size(size::SECONDARY).color(color::ink_dim()));
    }
}

/// The sample at reading and heading sizes, each beside its number on one baseline.
fn sizes(ui: &mut egui::Ui, s: &Shown) {
    for px in SIZES {
        let width = ui.available_width() - space::S;
        let galley = s.galley(ui.ctx(), px, width - SIZE_W);
        let number = ui.painter().layout_no_wrap(format!("{px}"), FontId::new(size::META, theme::mono()), color::ink_dim());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, galley.size().y.max(px * 1.35) + 10.0), Sense::hover());
        let top = rect.top() + 5.0;
        let x = s.left(&galley, egui::Rangef::new(rect.left() + SIZE_W, rect.right()));
        ui.painter().galley(egui::pos2(rect.left(), top + baseline(&galley) - baseline(&number)), number, color::ink_dim());
        ui.painter().galley(egui::pos2(x, top), galley, s.ink());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::sourced;

    fn face(style: &str, weight: u16, italic: bool, wght: Option<(u16, u16)>) -> Face {
        Face { style: style.into(), weight, italic, wght, ..sourced(format!("{style}.ttf").as_ref(), "F", 0) }
    }

    fn labels(faces: Vec<Face>) -> Vec<String> {
        let app = FontApp::for_test(0, faces);
        styles(&app.families[0]).into_iter().map(|s| s.label).collect()
    }

    #[test]
    fn every_style_is_listed_upright_first() {
        let faces = vec![face("Bold", 700, false, None), face("Italic", 400, true, None), face("Condensed Bold", 700, false, None), face("Regular", 400, false, None)];
        assert_eq!(labels(faces), ["Regular", "Bold", "Condensed Bold", "Italic"]);
    }

    #[test]
    fn a_variable_font_lists_its_weights() {
        let faces = vec![face("Regular", 400, false, Some((300, 500))), face("Italic", 400, true, Some((400, 500)))];
        assert_eq!(labels(faces), ["Light", "Regular", "Medium", "Italic", "Medium Italic"]);
        assert_eq!(labels(vec![face("Odd", 450, false, Some((410, 480)))]), ["Odd"], "no hundred in its range");
    }

    #[test]
    fn the_chosen_style_is_found_again() {
        let app = FontApp::for_test(0, vec![face("Regular", 400, false, Some((300, 700)))]);
        let all = styles(&app.families[0]);
        assert_eq!(all[chosen(&all, None)].weight, 400);
        assert_eq!(all[chosen(&all, Some((0, Some(700))))].weight, 700);
        assert_eq!(all[chosen(&all, Some((9, None)))].weight, 400, "gone: back to Regular");
    }

    #[test]
    fn the_collections_button_names_what_it_can() {
        assert_eq!([&[][..], &["Posters"], &["A", "B"]].map(collections_label), ["Add to collection", "Posters", "2 collections"]);
    }
}
