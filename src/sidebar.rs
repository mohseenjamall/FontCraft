//! The left sidebar: the add menu, the library rows, filter chips, own collections, folders,
//! this computer's fonts and the support row.
use eframe::egui::{self, Color32, FontId, RichText, Stroke};

use crate::app::FontApp;
use crate::collections::Collection;
use crate::theme::{self, color};
use crate::widgets;

/// The small line drawings in front of the rows (no icon font ships with the app).
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    All,
    On,
    Star,
    Folder,
    Computer,
    Heart,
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
        Icon::Star => line(&[
            (8.0, 1.8), (9.8, 5.8), (14.2, 6.3), (11.0, 9.3), (11.8, 13.7), (8.0, 11.4),
            (4.2, 13.7), (5.0, 9.3), (1.8, 6.3), (6.2, 5.8), (8.0, 1.8),
        ]),
        Icon::Folder => line(&[(2.0, 4.0), (6.0, 4.0), (7.5, 5.5), (14.0, 5.5), (14.0, 13.0), (2.0, 13.0), (2.0, 4.0)]),
        Icon::Computer => {
            line(&[(2.0, 3.0), (14.0, 3.0), (14.0, 11.0), (2.0, 11.0), (2.0, 3.0)]);
            line(&[(5.0, 13.8), (11.0, 13.8)]);
        }
        Icon::Heart => line(&[
            (8.0, 13.5), (3.5, 9.5), (2.0, 7.0), (2.2, 4.5), (4.0, 3.0), (6.3, 3.2), (8.0, 5.2),
            (9.7, 3.2), (12.0, 3.0), (13.8, 4.5), (14.0, 7.0), (12.5, 9.5), (8.0, 13.5),
        ]),
    }
}

/// A sidebar row; when `removable`, hovering it swaps the count for a remove control.
/// Returns the row's response and whether the remove control was used (click, or Delete while focused).
pub(crate) fn sidebar_row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    count: usize,
    selected: bool,
    removable: bool,
) -> (egui::Response, bool) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW_HEIGHT), egui::Sense::click());
    let over = removable && ui.rect_contains_pointer(rect);
    let painter = ui.painter();
    if selected {
        painter.rect(
            rect,
            theme::radius::CONTROL,
            color::CHROME_RAISED,
            Stroke::new(1.0, color::CHROME_LINE),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, theme::radius::CONTROL, color::CHROME_HOVER);
    }
    let text_color = if selected { color::CHROME_TEXT } else { color::CHROME_TEXT_DIM };
    paint_icon(painter, egui::pos2(rect.left() + theme::space::S + 8.0, rect.center().y), icon, text_color);
    let text_left = rect.left() + 2.0 * theme::space::S + 16.0;
    // A long name ends in "…" before the count, so its start stays readable in either direction.
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(theme::size::BODY), text_color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - text_left - 40.0);
    let galley = painter.layout_job(job);
    let elided = galley.elided;
    painter.galley(egui::pos2(text_left, rect.center().y - galley.size().y / 2.0), galley, text_color);
    let mut removed = removable && response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Delete));
    if over {
        let target = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(24.0, 24.0));
        let button = ui.interact(target, response.id.with("remove"), egui::Sense::click());
        let tint = if button.hovered() { color::CHROME_TEXT } else { color::CHROME_TEXT_MUTED };
        ui.painter().text(target.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(theme::size::TITLE), tint);
        removed |= button.on_hover_text("Remove folder").clicked();
    } else if count > 0 || !matches!(icon, Icon::Heart) {
        ui.painter().text(
            egui::pos2(rect.right() - theme::space::S, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::new(theme::size::META, theme::mono()),
            color::CHROME_TEXT_MUTED,
        );
    }
    let response = if elided { response.on_hover_text(label) } else { response };
    (response.on_hover_cursor(egui::CursorIcon::PointingHand), removed)
}

/// A section heading with a "+" at its far end. Returns true when the "+" was used.
pub(crate) fn header_with_add(ui: &mut egui::Ui, title: &str, hint: &str) -> bool {
    let clicked = ui
        .horizontal(|ui| {
            widgets::section_label(ui, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::ghost_button(ui, "+").on_hover_text(hint).clicked()
            })
            .inner
        })
        .inner;
    ui.add_space(theme::space::XS);
    clicked
}

/// A small pill that toggles a filter; cobalt while chosen.
fn chip(ui: &mut egui::Ui, label: &str, chosen: bool) -> egui::Response {
    let text = if chosen { Color32::WHITE } else { color::CHROME_TEXT_DIM };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme::size::SECONDARY), text);
    let (rect, response) = ui.allocate_exact_size(galley.size() + egui::vec2(20.0, 8.0), egui::Sense::click());
    let fill = match (chosen, response.hovered()) {
        (true, _) => color::COBALT,
        (false, true) => color::CHROME_HOVER,
        (false, false) => Color32::TRANSPARENT,
    };
    ui.painter().rect(rect, rect.height() / 2.0, fill, Stroke::new(1.0, color::CHROME_LINE), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The heading above a group of rows, with the space around it.
fn heading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(theme::space::M);
    widgets::section_label(ui, title);
    ui.add_space(theme::space::XS);
}

impl FontApp {
    pub(crate) fn sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("sources")
            .exact_size(if ui.available_width() < 800.0 { 200.0 } else { 220.0 })
            .frame(egui::Frame::NONE.fill(color::SIDEBAR).inner_margin(egui::Margin::same(16)))
            .show(ui, |ui| {
                *ui.visuals_mut() = theme::chrome_visuals();
                self.add_menu(ui);
                ui.add_space(theme::space::S);
                // The rows scroll; the add button above and the footer below stay in view.
                let mut footer = 40.0;
                footer += if self.scan_done { 0.0 } else { 20.0 };
                footer += if self.notice_in_sidebar() && self.notice.is_some() { 36.0 } else { 0.0 };
                egui::ScrollArea::vertical()
                    .id_salt("sidebar_groups")
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - footer).max(60.0))
                    .show(ui, |ui| self.sidebar_groups(ui));
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    // First in a bottom-up layout = lowest on screen.
                    if sidebar_row(ui, Icon::Heart, "Support FontCraft", 0, false, false).0.clicked() {
                        self.open_support(ui.ctx());
                    }
                    if !self.scan_done {
                        let status = format!("Scanning… {} families", self.families.len());
                        ui.label(RichText::new(status).font(FontId::new(theme::size::META, theme::mono())).color(color::CHROME_TEXT_MUTED));
                    }
                    if self.notice_in_sidebar() && let Some(note) = self.notice.clone() {
                        let label = egui::Label::new(RichText::new(note).size(theme::size::SECONDARY).color(color::danger()))
                            .sense(egui::Sense::click());
                        if ui.add(label).on_hover_text("Click to dismiss").clicked() {
                            self.notice = None;
                        }
                    }
                });
            });
    }

    /// The one button for bringing fonts in, whatever they come from.
    fn add_menu(&mut self, ui: &mut egui::Ui) {
        let button = ui
            .vertical_centered_justified(|ui| widgets::primary_button(ui, "+ Add fonts"))
            .inner;
        egui::Popup::menu(&button).show(|ui| {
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

    fn sidebar_groups(&mut self, ui: &mut egui::Ui) {
        let counts = self.collection_counts();
        ui.spacing_mut().item_spacing.y = 2.0;
        let all = self.source.is_none() && self.collection.is_none() && self.my.is_none();
        if sidebar_row(ui, Icon::All, "All fonts", self.families.len(), all, false).0.clicked() {
            self.set_source(None);
            self.set_collection(None);
        }
        let on = Collection::TurnedOn;
        let chosen = self.collection == Some(on);
        let row = sidebar_row(ui, Icon::On, on.label(), counts[on.index()], chosen, false).0;
        if row.on_hover_text(on.hint()).clicked() {
            self.set_collection(if chosen { None } else { Some(on) });
        }

        heading(ui, "Filter");
        self.filter_chips(ui, counts);

        ui.add_space(theme::space::M);
        self.my_collections_sidebar(ui);

        // Added folders first, then the files added one by one.
        let mut folders: Vec<usize> = (self.fixed_sources..self.sources.len()).collect();
        if !self.added_files.is_empty() {
            folders.push(self.added_source);
        }
        let unreadable = self.unreadable_added();
        if !folders.is_empty() || !unreadable.is_empty() {
            heading(ui, "Folders");
        }
        let mut remove = None;
        for i in folders {
            // Added folders can be removed once the scan is over (the scan indexes folders by position).
            let removable = i >= self.fixed_sources && self.scan_done;
            if self.source_row(ui, Icon::Folder, i, removable) {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            self.remove_folder(i);
        }
        if !unreadable.is_empty() {
            let n = unreadable.len();
            let text = format!("{n} added file{} can't be read", if n == 1 { "" } else { "s" });
            let paths: Vec<String> = unreadable.iter().map(|p| p.display().to_string()).collect();
            ui.label(RichText::new(text).size(theme::size::SECONDARY).color(color::CHROME_TEXT_DIM))
                .on_hover_text(paths.join("\n"));
            if widgets::ghost_button(ui, "Remove from list").clicked() {
                self.forget_unreadable_added();
            }
        }

        heading(ui, "This computer");
        for i in 0..self.added_source {
            self.source_row(ui, Icon::Computer, i, false);
        }
    }

    /// The row of one font source. Returns true when its remove control was used.
    fn source_row(&mut self, ui: &mut egui::Ui, icon: Icon, i: usize, removable: bool) -> bool {
        let count = self.families.iter().filter(|f| f.sources.contains(&i)).count();
        let (row, removed) = sidebar_row(ui, icon, &self.sources[i].0, count, self.source == Some(i), removable);
        if !removed && row.clicked() {
            self.set_source(Some(i));
        }
        removed
    }

    /// The built-in collections as chips; clicking the chosen one clears it.
    fn filter_chips(&mut self, ui: &mut egui::Ui, counts: [usize; 5]) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for c in &Collection::ALL[1..] {
                let chosen = self.collection == Some(*c);
                let hint = format!("{} ({} families)", c.hint(), counts[c.index()]);
                if chip(ui, c.label(), chosen).on_hover_text(hint).clicked() {
                    self.set_collection(if chosen { None } else { Some(*c) });
                }
            }
        });
    }
}
