//! Above the fonts: which group is shown, search and filters, then how many fonts and what can
//! be done to all of them.
use eframe::egui::{self, FontId, RichText};

use crate::app::FontApp;
use crate::bulk::{Pending, fonts};
use crate::collections::Collection;
use crate::theme::{self, color, space};
use crate::widgets::{self, Field, FieldIcon};

/// Below this width the title goes (the sidebar says it too) and the filters get their own line.
const WIDE: f32 = 720.0;
const TITLE_W: f32 = 230.0;
/// The gap between parts of a row.
const GAP: f32 = 10.0;
const CHIP_GAP: f32 = 6.0;

impl FontApp {
    /// The group chosen in the sidebar.
    pub(crate) fn group_name(&self) -> String {
        if let Some(group) = self.my.and_then(|i| self.mine.groups.get(i)) {
            group.name.clone()
        } else if let Some((label, _)) = self.source.and_then(|i| self.sources.get(i)) {
            label.clone()
        } else {
            self.collection.map_or("All fonts", Collection::label).to_owned()
        }
    }

    pub(crate) fn header(&mut self, ui: &mut egui::Ui, shown: &[usize]) {
        self.drop_stale_bulk(shown);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(GAP, space::S);
            let wide = ui.available_width() >= WIDE;
            ui.horizontal(|ui| {
                if wide {
                    let name = self.group_name();
                    let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), FontId::new(theme::size::DETAIL, theme::medium()), color::ink());
                    job.wrap = egui::text::TextWrapping::truncate_at_width(TITLE_W);
                    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(galley.size().x, 32.0), egui::Sense::hover());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
                    ui.painter().galley(rect.left_center() - egui::vec2(0.0, galley.size().y / 2.0), galley, color::ink());
                }
                let chips: f32 = Collection::CHIPS.iter().map(|c| widgets::chip_width(ui, c.label()) + CHIP_GAP).sum();
                self.search_field(ui, ui.available_width() - if wide { chips + GAP } else { 0.0 }, wide);
                if wide {
                    self.chips(ui);
                }
            });
            if !wide {
                ui.horizontal_wrapped(|ui| self.chips(ui));
            }
            self.count_row(ui, shown);
        });
        self.notice_row(ui);
    }

    fn search_field(&mut self, ui: &mut egui::Ui, width: f32, wide: bool) {
        let id = egui::Id::unique("find");
        let ctx = ui.ctx().clone();
        let free = ctx.memory(|m| m.focused()).is_none() && !egui::Popup::is_any_open(&ctx) && !self.dialog_open();
        if free && ctx.input(|i| i.events.iter().any(is_slash)) {
            // The key itself must not end up in the field.
            ctx.input_mut(|i| i.events.retain(|e| !is_slash(e)));
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let key = wide.then_some("/");
        Field { id, width, icon: FieldIcon::Search, hint: "Search fonts", name: "Search fonts", quiet: false, clearable: true, key }.show(ui, &mut self.search);
    }

    /// The four filters; one at a time, on top of the chosen group.
    fn chips(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.x = CHIP_GAP;
        for c in Collection::CHIPS {
            let chosen = self.chip == Some(c);
            if widgets::chip(ui, c.label(), chosen).on_hover_text(c.hint()).clicked() {
                self.chip = if chosen { None } else { Some(c) };
            }
        }
    }

    /// "38 fonts, 11 on", what narrows the list, and the buttons for the whole group.
    fn count_row(&mut self, ui: &mut egui::Ui, shown: &[usize]) {
        let [to_on, to_off, locked] = self.bulk_counts(shown);
        let need = self.text_need();
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 44.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_min_height(44.0);
            self.group_menu(ui, shown.len(), [to_on, to_off, locked], shown);
            // In a collection or an added folder, switching all of it is the point.
            let own = self.my.is_some() || self.source.is_some_and(|s| s >= self.added_source);
            if own && to_on + to_off > 0 {
                let on = to_on > 0;
                let n = if on { to_on } else { to_off };
                let all = if n > 1 && n == shown.len() { "all " } else { "" };
                if widgets::paper_button(ui, &format!("Turn {} {all}{n}", if on { "on" } else { "off" })).clicked() {
                    self.bulk(Pending { on, shown: shown.to_vec(), group: None });
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let filtered = self.chip.is_some() || !self.search.is_empty();
                let reset = match (filtered, need != 0) {
                    (true, _) => Some("Show all fonts"),
                    (false, true) => Some("Clear preview text"),
                    (false, false) => None,
                };
                let mut text = if !self.scan_done {
                    format!("Finding your fonts… {} so far", self.families.len())
                } else if shown.is_empty() {
                    String::new()
                } else {
                    format!("{}, {} on", fonts(shown.len()), shown.len() - to_on - locked)
                };
                if need != 0 && !shown.is_empty() {
                    text.push_str(&format!(". Showing only fonts with {} letters.", crate::samples::script_names(need)));
                }
                let room = ui.available_width() - if reset.is_some() { 120.0 } else { 0.0 };
                if !text.is_empty() {
                    let mut job = egui::text::LayoutJob::simple_singleline(text, FontId::proportional(theme::size::SECONDARY), color::ink_dim());
                    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                    // Cut text shows whole when pointed at.
                    ui.label(job);
                }
                if let Some(reset) = reset
                    && widgets::link(ui, reset).clicked()
                {
                    self.chip = None;
                    self.search.clear();
                    self.text.clear();
                }
            });
        });
    }

    /// The "…" menu: turn all the fonts shown on or off.
    fn group_menu(&mut self, ui: &mut egui::Ui, count: usize, [to_on, to_off, locked]: [usize; 3], shown: &[usize]) {
        let id = egui::Id::unique("group menu");
        let open = egui::Popup::is_id_open(ui.ctx(), id);
        let button = widgets::more_button(ui, open, "Turn this group on or off");
        let button = if open { button } else { button.on_hover_text("Turn this group on or off") };
        let title = format!("{}: {} shown", self.group_name(), fonts(count));
        let mut run = None;
        widgets::menu(egui::Popup::menu(&button).id(id).align(egui::RectAlign::BOTTOM_END), |ui| {
            ui.set_width(230.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            let note = |ui: &mut egui::Ui, text: String| {
                egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.label(RichText::new(text).size(theme::size::SECONDARY).color(color::ink_dim()));
                });
            };
            note(ui, title);
            for (label, on, n) in [("Turn on", true, to_on), ("Turn off", false, to_off)] {
                ui.add_enabled_ui(n > 0, |ui| {
                    if widgets::count_row(ui, label, n).clicked() {
                        ui.close();
                        run = Some(on);
                    }
                });
            }
            if locked > 0 {
                note(ui, format!("{locked} need admin and stay as they are"));
            }
        });
        if let Some(on) = run {
            self.bulk(Pending { on, shown: shown.to_vec(), group: None });
        }
    }

    /// What went wrong, until it is closed. The details panel shows it itself.
    fn notice_row(&mut self, ui: &mut egui::Ui) {
        let in_details = self.selected.as_ref().is_some_and(|name| self.families.iter().any(|f| &f.name == name));
        if !in_details {
            self.notice_box(ui);
        }
    }

    /// What went wrong last, until it is closed.
    pub(crate) fn notice_box(&mut self, ui: &mut egui::Ui) {
        let Some(text) = self.notice.clone() else { return };
        let frame = egui::Frame::NONE
            .fill(color::card())
            .stroke(egui::Stroke::new(1.0, color::canvas_line()))
            .corner_radius(theme::radius::CONTROL)
            .inner_margin(egui::Margin { left: 14, right: 40, top: 12, bottom: 12 });
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).color(color::danger())).wrap());
        });
        let rect = shown.response.rect;
        if widgets::close(ui, ui.scope_id().with("close notice"), egui::pos2(rect.right() - 20.0, rect.center().y), "Close message").clicked() {
            self.notice = None;
        }
        ui.add_space(space::S);
    }
}

fn is_slash(e: &egui::Event) -> bool {
    match e {
        egui::Event::Text(t) => t == "/",
        egui::Event::Key { key: egui::Key::Slash, pressed: true, modifiers, .. } => modifiers.is_none(),
        _ => false,
    }
}
