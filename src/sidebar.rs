//! What the sidebar holds: the logo, the add menu, the library rows, own collections, folders,
//! this computer's fonts and the support row. Folded to a strip, each row is an icon or two letters.
use eframe::egui::{self, Color32, FontId, RichText, Stroke};

use crate::app::FontApp;
use crate::collections::Collection;
use crate::groups::{Group, Switch, Tally, initials};
use crate::theme::{self, color, radius, size, space};
use crate::toast::{Toast, Undo};
use crate::widgets;

/// The small line drawings in front of the rows (no icon font ships with the app).
#[derive(Clone, Copy, Default)]
pub(crate) enum Icon {
    #[default]
    All,
    On,
    Set,
    Folder,
    Computer,
    Heart,
    Spark,
    Download,
}

/// Draws `icon` on a 16 unit grid centred on `center`.
fn paint_icon(painter: &egui::Painter, center: egui::Pos2, icon: Icon, tint: Color32) {
    let stroke = Stroke::new(1.3, tint);
    let at = |x: f32, y: f32| center + egui::vec2(x - 8.0, y - 8.0);
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(points.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    match icon {
        Icon::All => {
            for y in [3.5, 8.0, 12.5] {
                line(&[(2.0, y), (14.0, y)]);
            }
        }
        Icon::On => {
            painter.circle_stroke(center, 6.0, stroke);
            line(&[(5.0, 8.0), (7.2, 10.2), (11.0, 6.0)]);
        }
        Icon::Set => line(&[(3.0, 3.0), (13.0, 3.0), (13.0, 13.0), (3.0, 13.0), (3.0, 3.0)]),
        Icon::Folder => line(&[(2.0, 4.0), (6.0, 4.0), (7.5, 5.5), (14.0, 5.5), (14.0, 13.0), (2.0, 13.0), (2.0, 4.0)]),
        Icon::Computer => {
            line(&[(2.0, 3.0), (14.0, 3.0), (14.0, 11.0), (2.0, 11.0), (2.0, 3.0)]);
            line(&[(5.0, 13.8), (11.0, 13.8)]);
        }
        Icon::Spark => line(&[(8.0, 1.8), (9.6, 6.4), (14.2, 8.0), (9.6, 9.6), (8.0, 14.2), (6.4, 9.6), (1.8, 8.0), (6.4, 6.4), (8.0, 1.8)]),
        Icon::Download => {
            line(&[(8.0, 2.5), (8.0, 10.5)]);
            line(&[(4.8, 7.5), (8.0, 10.7), (11.2, 7.5)]);
            line(&[(3.0, 13.5), (13.0, 13.5)]);
        }
        Icon::Heart => line(&[
            (8.0, 13.5), (3.5, 9.5), (2.0, 7.0), (2.2, 4.5), (4.0, 3.0), (6.3, 3.2), (8.0, 5.2),
            (9.7, 3.2), (12.0, 3.0), (13.8, 4.5), (14.0, 7.0), (12.5, 9.5), (8.0, 13.5),
        ]),
    }
}

/// One row, in the full sidebar or in the strip.
#[derive(Default)]
pub(crate) struct Row<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub count: Option<usize>,
    pub selected: bool,
    /// The row's own group: it gets a switch, and letters instead of an icon in the strip.
    pub group: Option<Tally>,
    pub removable: bool,
    pub thin: bool,
    /// In cobalt, for the one row that asks for something.
    pub filled: bool,
    /// A dot for something not seen yet.
    pub dot: bool,
    /// Turns in place of the icon.
    pub busy: bool,
}

/// What was done to a row.
pub(crate) struct Used {
    pub row: egui::Response,
    pub remove: bool,
    pub switch: bool,
}

impl Row<'_> {
    pub(crate) fn show(self, ui: &mut egui::Ui) -> Used {
        let switch = self.group.and_then(Tally::switch);
        if self.thin { self.square(ui, switch) } else { self.full(ui, switch) }
    }

    fn back(&self, ui: &egui::Ui, rect: egui::Rect, row: &egui::Response) -> Color32 {
        if self.filled {
            ui.painter().rect_filled(rect, radius::CONTROL, if row.hovered() { color::COBALT_HOVER } else { color::COBALT });
        } else if self.selected {
            ui.painter().rect(rect, radius::CONTROL, color::CHROME_RAISED, Stroke::new(1.0, color::CHROME_LINE), egui::StrokeKind::Inside);
        } else if row.hovered() {
            ui.painter().rect_filled(rect, radius::CONTROL, color::CHROME_HOVER);
        }
        if row.has_focus() {
            ui.painter().rect_stroke(rect, radius::CONTROL, Stroke::new(1.5, color::accent()), egui::StrokeKind::Inside);
        }
        match (self.filled, self.selected || self.dot) {
            (true, _) => Color32::WHITE,
            (_, true) => color::CHROME_TEXT,
            _ => color::CHROME_TEXT_DIM,
        }
    }

    fn picture(&self, ui: &mut egui::Ui, center: egui::Pos2, tint: Color32) {
        if self.busy {
            egui::Spinner::new().color(tint).paint_at(ui, egui::Rect::from_center_size(center, egui::Vec2::splat(14.0)));
        } else {
            paint_icon(ui.painter(), center, self.icon, tint);
        }
    }

    /// "4 of 9 on" for a group, else how many fonts.
    fn more(&self) -> Option<String> {
        match self.group {
            Some(t) if t.can > 0 => Some(format!("{} of {} on", t.on, t.can)),
            _ => self.count.map(|n| n.to_string()),
        }
    }

    fn name_it(&self, row: &egui::Response) {
        let name = self.more().map_or_else(|| self.label.to_owned(), |m| format!("{}, {m}", self.label));
        row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.selected, &name));
    }

    fn square(self, ui: &mut egui::Ui, switch: Option<Switch>) -> Used {
        let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 39.0), egui::Sense::hover());
        let rect = egui::Rect::from_min_size(egui::pos2(all.center().x - 18.0, all.top()), egui::vec2(36.0, 36.0));
        let row = ui.interact(rect, ui.scope_id().with(("row", self.label, self.icon as u8)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        self.name_it(&row);
        let tint = self.back(ui, rect, &row);
        if self.group.is_some() {
            let font = FontId::new(size::SECONDARY, theme::medium());
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initials(self.label), font, tint);
        } else {
            self.picture(ui, rect.center(), tint);
        }
        if self.dot {
            ui.painter().circle_filled(egui::pos2(rect.right() - 7.0, rect.top() + 7.0), 3.5, color::ACCENT_ON_DARK);
        }
        let dot = rect.max - egui::vec2(6.0, 6.0);
        match switch {
            Some(Switch::On) => drop(ui.painter().circle_filled(dot, 3.0, color::accent())),
            Some(Switch::Some) => drop(ui.painter().circle_stroke(dot, 2.5, Stroke::new(1.5, color::accent()))),
            _ => {}
        }
        beside(&row, self.label, self.more().as_deref());
        Used { row, remove: false, switch: false }
    }

    fn full(self, ui: &mut egui::Ui, switch: Option<Switch>) -> Used {
        let (rect, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW_HEIGHT), egui::Sense::click());
        let row = row.on_hover_cursor(egui::CursorIcon::PointingHand);
        self.name_it(&row);
        let tint = self.back(ui, rect, &row);
        let middle = rect.center().y;
        self.picture(ui, egui::pos2(rect.left() + space::S + 8.0, middle), tint);
        if self.dot {
            ui.painter().circle_filled(egui::pos2(rect.right() - space::S - 4.0, middle), 3.5, color::ACCENT_ON_DARK);
        }
        let left = rect.left() + 2.0 * space::S + 16.0;
        // The numbers of all groups stand in one line, whether or not they have a switch.
        let end = rect.right() - if self.group.is_some() { 50.0 } else { space::S };
        // A long name ends in "…" before the count, so its start stays readable in either direction.
        let mut job = egui::text::LayoutJob::simple_singleline(self.label.to_owned(), FontId::proportional(size::BODY), tint);
        job.wrap = egui::text::TextWrapping::truncate_at_width(end - left - if self.count.is_some() { 32.0 } else { 0.0 });
        let galley = ui.painter().layout_job(job);
        let elided = galley.elided;
        ui.painter().galley(egui::pos2(left, middle - galley.size().y / 2.0), galley, tint);
        let mut remove = self.removable && row.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Delete));
        if self.removable && ui.rect_contains_pointer(rect) {
            let id = row.id.with("remove");
            remove |= widgets::close(ui, id, egui::pos2(end - 8.0, middle), "Remove folder from the list").on_hover_text("Remove folder from the list").clicked();
        } else if let Some(n) = self.count {
            ui.painter().text(egui::pos2(end, middle), egui::Align2::RIGHT_CENTER, n.to_string(), FontId::new(size::META, theme::mono()), color::CHROME_TEXT_MUTED);
        }
        let mut flip = false;
        if let Some(state) = switch {
            let hint = if state == Switch::On { "Turn off the whole group" } else { "Turn on the whole group" };
            flip = widgets::group_switch(ui, row.id.with("switch"), egui::pos2(rect.right() - space::S, middle), state, self.label).on_hover_text(hint).clicked();
        }
        let row = if elided { row.on_hover_text(self.label) } else { row };
        Used { row, remove, switch: flip }
    }
}

/// A name beside a button of the strip, with something dim after it.
fn beside(response: &egui::Response, name: &str, more: Option<&str>) {
    let mut tip = egui::Tooltip::for_enabled(response);
    let frame = egui::Frame::NONE
        .fill(color::HEADER)
        .stroke(Stroke::new(1.0, color::CHROME_LINE))
        .corner_radius(radius::CONTROL)
        .inner_margin(egui::Margin::symmetric(10, 6));
    tip.popup = tip.popup.align(egui::RectAlign::RIGHT).gap(10.0).frame(frame);
    tip.show(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).size(size::SECONDARY).color(color::CHROME_TEXT));
            if let Some(more) = more {
                ui.label(RichText::new(more).font(FontId::new(size::META, theme::mono())).color(color::CHROME_TEXT_DIM));
            }
        });
    });
}

/// A small square button with a plus.
fn plus(ui: &mut egui::Ui, hint: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    let lit = response.hovered() || response.has_focus();
    let fill = if lit { color::CHROME_HOVER } else { Color32::TRANSPARENT };
    ui.painter().rect(rect, 6.0, fill, Stroke::new(1.0, color::CHROME_LINE), egui::StrokeKind::Inside);
    paint_plus(ui.painter(), rect.center(), 5.0, if lit { color::CHROME_TEXT } else { color::CHROME_TEXT_DIM });
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(hint).clicked()
}

fn paint_plus(painter: &egui::Painter, center: egui::Pos2, arm: f32, tint: Color32) {
    let stroke = Stroke::new(1.5, tint);
    painter.hline(center.x - arm..=center.x + arm, center.y, stroke);
    painter.vline(center.x, center.y - arm..=center.y + arm, stroke);
}

/// The heading of a group of rows, or the line that stands for it in the strip. True when its
/// "+" was used.
fn heading(ui: &mut egui::Ui, title: &str, add: Option<&str>, thin: bool) -> bool {
    if thin {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
        ui.painter().hline(egui::Rangef::point(rect.center().x).expand(12.0), rect.top() + 7.0, Stroke::new(1.0, color::CHROME_LINE));
        return false;
    }
    ui.add_space(space::M);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, title, FontId::new(size::BODY, theme::medium()), color::CHROME_TEXT_DIM);
    let mut used = false;
    if let Some(hint) = add {
        let end = egui::Rect::from_min_max(egui::pos2(rect.right() - 24.0, rect.top()), rect.max);
        used = ui.scope_builder(egui::UiBuilder::new().max_rect(end), |ui| plus(ui, hint)).inner;
    }
    ui.add_space(space::XS);
    used
}

impl FontApp {
    pub(crate) fn sidebar_body(&mut self, ui: &mut egui::Ui) {
        let thin = self.fold.thin();
        ui.spacing_mut().item_spacing.y = 0.0;
        self.brand(ui, thin);
        self.add_menu(ui, thin);
        ui.add_space(if thin { space::S } else { space::M });
        // The rows scroll; what is above and the footer below stay in view.
        let footer = if thin { 40.0 } else { 36.0 } + self.news_rows() as f32 * 43.0;
        egui::ScrollArea::vertical()
            .id_salt("sidebar_groups")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - footer).max(60.0))
            .scroll_bar_visibility(if thin { egui::scroll_area::ScrollBarVisibility::AlwaysHidden } else { Default::default() })
            .show(ui, |ui| self.sidebar_groups(ui, thin));
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            let row = Row { icon: Icon::Heart, label: "Support FontCraft", thin, ..Row::default() };
            if row.show(ui).row.clicked() {
                self.open_support(ui.ctx());
            }
            ui.add_space(space::XS);
            self.news(ui, thin);
        });
    }

    /// The logo, the name and the button that folds the sidebar.
    fn brand(&mut self, ui: &mut egui::Ui, thin: bool) {
        const LOGO: f32 = 28.0;
        let logo = self.logo.get_or_insert_with(|| crate::support::logo(ui.ctx())).id();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), if thin { 68.0 } else { 32.0 }), egui::Sense::hover());
        let at = if thin { egui::pos2(rect.center().x, rect.top() + LOGO / 2.0) } else { egui::pos2(rect.left() + LOGO / 2.0, rect.center().y) };
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        ui.painter().image(logo, egui::Rect::from_center_size(at, egui::Vec2::splat(LOGO)), uv, Color32::WHITE);
        let fold = if thin {
            egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom() - 16.0), egui::vec2(36.0, 32.0))
        } else {
            let font = FontId::new(size::TITLE, theme::medium());
            ui.painter().text(at + egui::vec2(LOGO / 2.0 + space::S, 0.0), egui::Align2::LEFT_CENTER, "FontCraft", font, color::CHROME_TEXT);
            egui::Rect::from_center_size(egui::pos2(rect.right() - 10.0, rect.center().y), egui::vec2(32.0, 32.0))
        };
        let label = if thin { "Expand sidebar" } else { "Collapse sidebar" };
        let resp = ui.interact(fold, ui.scope_id().with("fold"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let lit = resp.hovered() || resp.has_focus();
        if lit {
            ui.painter().rect_filled(fold, radius::CONTROL, color::CHROME_RAISED);
        }
        let stroke = Stroke::new(1.5, if lit { color::CHROME_TEXT } else { color::CHROME_TEXT_DIM });
        let at = |x: f32, y: f32| fold.center() + egui::vec2(x - 9.0, y - 9.0);
        ui.painter().rect_stroke(egui::Rect::from_min_max(at(2.5, 3.0), at(15.5, 15.0)), 2.5, stroke, egui::StrokeKind::Middle);
        ui.painter().line_segment([at(7.0, 3.0), at(7.0, 15.0)], stroke);
        // The arrow points where the sidebar will go.
        let arrow = [(12.2, 6.8), (10.0, 9.0), (12.2, 11.2)].map(|(x, y)| at(if thin { 22.2 - x } else { x }, y));
        ui.painter().line(arrow.to_vec(), stroke);
        beside(&resp, label, Some(if cfg!(target_os = "macos") { "Cmd B" } else { "Ctrl B" }));
        if resp.clicked() {
            self.fold_sidebar(!thin, ui.input(|i| i.time));
        }
        ui.add_space(if thin { space::S } else { 14.0 });
    }

    /// The one button for bringing fonts in, whatever they come from.
    fn add_menu(&mut self, ui: &mut egui::Ui, thin: bool) {
        let button = if thin {
            let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::hover());
            let rect = egui::Rect::from_center_size(all.center(), egui::vec2(36.0, 36.0));
            let button = ui.interact(rect, ui.scope_id().with("add"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add fonts"));
            let fill = if button.hovered() { color::COBALT_HOVER } else { color::COBALT };
            ui.painter().rect_filled(rect, radius::CONTROL, fill);
            if button.has_focus() {
                ui.painter().rect_stroke(rect.expand(2.0), radius::CONTROL + 2.0, Stroke::new(1.5, color::accent()), egui::StrokeKind::Inside);
            }
            paint_plus(ui.painter(), rect.center(), 6.0, Color32::WHITE);
            beside(&button, "Add fonts", None);
            button
        } else {
            ui.vertical_centered_justified(|ui| widgets::primary_button(ui, "+  Add fonts")).inner
        };
        widgets::menu(egui::Popup::menu(&button), |ui| {
            ui.set_width(180.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            // A custom row does not close its menu by itself, so each choice does.
            if widgets::menu_row(ui, "Add folder…", None, color::ink()).clicked() {
                ui.close();
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.add_folder(dir);
                }
            }
            if widgets::menu_row(ui, "Add files…", None, color::ink()).clicked() {
                ui.close();
                let dialog = rfd::FileDialog::new()
                    .add_filter("Fonts and archives", &["ttf", "otf", "ttc", "otc", "zip", "rar", "7z"]);
                if let Some(files) = dialog.pick_files() {
                    self.add_files(files);
                }
            }
            if let Some(data) = &self.fontbase_data
                && widgets::menu_row(ui, "Import from FontBase…", None, color::ink()).clicked()
            {
                ui.close();
                self.fontbase_offer = Some(crate::fontbase_import::read(data));
            }
        });
    }

    fn sidebar_groups(&mut self, ui: &mut egui::Ui, thin: bool) {
        let mut went = false;
        ui.spacing_mut().item_spacing.y = if thin { 0.0 } else { 2.0 };
        let plain = |icon, label, count, selected| Row { icon, label, count: Some(count), selected, thin, ..Row::default() };
        let all = self.source.is_none() && self.collection.is_none() && self.my.is_none();
        if plain(Icon::All, "All fonts", self.families.len(), all).show(ui).row.clicked() {
            self.set_source(None);
            self.set_collection(None);
            self.set_my(None);
            went = true;
        }
        let on = Collection::TurnedOn;
        let chosen = self.collection == Some(on);
        if plain(Icon::On, on.label(), self.collection_counts()[on.index()], chosen).show(ui).row.clicked() {
            self.set_collection(if chosen { None } else { Some(on) });
            went = true;
        }

        if !(thin && self.mine.groups.is_empty()) && heading(ui, "My collections", Some("New collection"), thin) {
            self.name_new(None);
        }
        for i in 0..self.mine.groups.len() {
            if self.renaming(i) && !thin {
                self.name_field(ui);
            } else {
                went |= self.group_row(ui, Group::Mine(i), thin);
            }
        }
        if self.mine.groups.is_empty() && !self.naming() && !thin {
            ui.add(egui::Label::new(RichText::new("Group fonts by project. Press + to start one.").size(size::SECONDARY).color(color::CHROME_TEXT_DIM)).wrap());
        }
        if self.naming_new() && !thin {
            self.name_field(ui);
        }

        // Added folders first, then the files added one by one.
        let mut folders: Vec<usize> = (self.fixed_sources..self.sources.len()).collect();
        if !self.added_files.is_empty() {
            folders.push(self.added_source);
        }
        let unreadable = self.unreadable_added();
        if !folders.is_empty() || !unreadable.is_empty() {
            heading(ui, "Folders", None, thin);
        }
        for i in folders {
            // Removing a folder moves the ones after it up, so the rest waits for the next frame.
            if i < self.sources.len() {
                went |= self.group_row(ui, Group::Folder(i), thin);
            }
        }
        if !unreadable.is_empty() && !thin {
            let n = unreadable.len();
            let text = format!("{n} added file{} couldn’t be opened", if n == 1 { "" } else { "s" });
            let paths: Vec<String> = unreadable.iter().map(|p| p.display().to_string()).collect();
            ui.label(RichText::new(text).size(size::SECONDARY).color(color::CHROME_TEXT_DIM)).on_hover_text(paths.join("\n"));
            if widgets::ghost_button(ui, "Remove from list").clicked() {
                self.forget_unreadable_added();
            }
        }

        heading(ui, "This computer", None, thin);
        for i in 0..self.added_source.min(self.sources.len()) {
            let label = self.sources[i].0.clone();
            let count = self.source_tally.get(i).map_or(0, |t| t.fonts);
            let row = Row { icon: Icon::Computer, label: &label, count: Some(count), selected: self.source == Some(i), group: None, thin, ..Row::default() };
            // Two of them can have the same name.
            if ui.push_id(i, |ui| row.show(ui)).inner.row.clicked() {
                self.set_source(Some(i));
                went = true;
            }
        }
        if went && self.fold.narrow() {
            // The fonts that were asked for are behind these.
            self.selected = None;
            if self.fold.over() {
                self.fold_sidebar(true, ui.input(|i| i.time));
            }
        }
    }

    /// The row of an own collection or an added folder. True when it was chosen.
    fn group_row(&mut self, ui: &mut egui::Ui, group: Group, thin: bool) -> bool {
        let (label, tally) = (self.group_label(group), self.tally(group));
        let (icon, selected, removable) = match group {
            Group::Mine(i) => (Icon::Set, self.my == Some(i), false),
            // Folders can be removed once the scan is over (the scan knows folders by position).
            Group::Folder(i) => (Icon::Folder, self.source == Some(i), i >= self.fixed_sources && self.scan_done),
        };
        let used = ui.push_id(format!("{group:?}"), |ui| Row { icon, label: &label, count: Some(tally.fonts), selected, group: Some(tally), removable, thin, ..Row::default() }.show(ui)).inner;
        // F2 and Delete do what the menu does, for keyboard users.
        let key = |k| used.row.has_focus() && ui.input(|i| i.key_pressed(k));
        let mine = matches!(group, Group::Mine(_));
        let mut rename = mine && key(egui::Key::F2);
        let mut remove = used.remove || (mine && key(egui::Key::Delete));
        let mut switch = used.switch;
        widgets::menu(egui::Popup::context_menu(&used.row), |ui| {
            ui.set_width(180.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&label).size(size::SECONDARY).color(color::ink_dim())).truncate());
            });
            // A custom row does not close its menu by itself.
            let entry = |ui: &mut egui::Ui, text: &str| {
                let clicked = widgets::menu_row(ui, text, None, color::ink()).clicked();
                if clicked {
                    ui.close();
                }
                clicked
            };
            if let Some(state) = tally.switch() {
                switch |= entry(ui, if state == Switch::On { "Turn off all" } else { "Turn on all" });
            }
            if mine {
                rename |= entry(ui, "Rename");
                remove |= entry(ui, "Delete collection");
            } else if removable {
                remove |= entry(ui, "Remove from the list");
            }
        });
        if switch {
            self.switch_group(group);
        } else if remove {
            self.remove_group(group);
        } else if rename && let Group::Mine(i) = group {
            self.name_again(i);
        } else if used.row.clicked() {
            match group {
                Group::Mine(i) => self.set_my(if selected { None } else { Some(i) }),
                Group::Folder(i) => self.set_source(if selected { None } else { Some(i) }),
            }
            return true;
        }
        false
    }

    /// Takes a group out of the sidebar, with a way back. No font file is touched.
    fn remove_group(&mut self, group: Group) {
        let label = self.group_label(group);
        match group {
            Group::Mine(i) => {
                let shown = self.my == Some(i);
                if let Some(gone) = self.delete_collection(i) {
                    self.toast = Some(Toast::with_undo(format!("{label} deleted. Your fonts stay."), Undo::Collection { at: i, group: gone, shown }));
                }
            }
            Group::Folder(i) => {
                let shown = self.source == Some(i);
                let dir = self.sources[i].1.clone();
                self.remove_folder(i);
                self.toast = Some(Toast::with_undo(format!("{label} removed. The files stay on your disk."), Undo::Folder { dir, shown }));
            }
        }
    }

    pub(crate) fn undo_folder(&mut self, dir: std::path::PathBuf, shown: bool) {
        let before = (self.source, self.collection, self.my);
        self.add_folder(dir);
        if !shown {
            (self.source, self.collection, self.my) = before;
        }
    }
}
