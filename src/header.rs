//! The header row: search, preview text, size slider and the List/Grid switch.
use eframe::egui::{self, RichText};

use crate::app::{FontApp, SIZE_MAX, SIZE_MIN, SIZE_STEP};
use crate::grid;
use crate::theme::{self, color};
use crate::widgets;

impl FontApp {
    pub(crate) fn header(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("header")
            .exact_size(theme::HEADER_HEIGHT)
            .frame(egui::Frame::NONE.fill(color::HEADER).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    *ui.visuals_mut() = theme::chrome_visuals();
                    let in_list = self.view == grid::View::List;
                    // Narrow windows shrink the controls and drop the "Size" label so nothing is pushed out of the header.
                    let avail = ui.available_width();
                    let (slider_w, search_w, show_label) = if avail < 800.0 {
                        (64.0, 120.0, false)
                    } else if avail < 900.0 {
                        (64.0, 120.0, true)
                    } else {
                        (100.0, 180.0, true)
                    };
                    // The size slider belongs to the list only; in the grid the preview box takes its freed width.
                    let slider_w = if in_list { slider_w } else { 0.0 };
                    let label_w = if in_list && show_label { 40.0 } else { 0.0 };
                    let gaps = (if in_list { 4.0 } else { 3.0 }) * theme::space::M;
                    let width = (avail - label_w - slider_w - 70.0 - 100.0 - search_w - gaps).max(100.0);
                    // The preview text drives both views: the list sample and each grid card.
                    ui.add(
                        egui::TextEdit::singleline(&mut self.text)
                            .hint_text("Type something to preview…")
                            .desired_width(width)
                            .min_size(egui::vec2(0.0, 28.0))
                            .align(egui::Align2::LEFT_CENTER)
                            .background_color(color::CHROME_RAISED),
                    );
                    ui.add_space(theme::space::M);
                    if in_list {
                        ui.scope(|ui| {
                            ui.spacing_mut().slider_width = slider_w;
                            if show_label {
                                ui.label(RichText::new("Size").color(color::CHROME_TEXT_DIM));
                            }
                            widgets::ruler_slider(ui, &mut self.size, SIZE_MIN..=SIZE_MAX, SIZE_STEP);
                        });
                        ui.add_space(theme::space::M);
                    }
                    if let Some(i) = widgets::segmented(ui, &["List", "Grid"], if in_list { 0 } else { 1 }) {
                        let view = if i == 1 { grid::View::Grid } else { grid::View::List };
                        self.set_view(view);
                        crate::store::save_view(view);
                    }
                    ui.add_space(theme::space::M);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("Search fonts")
                            .desired_width(search_w)
                            .min_size(egui::vec2(0.0, 28.0))
                            .align(egui::Align2::LEFT_CENTER)
                            .background_color(color::CHROME_RAISED),
                    );
                });
            });
    }
}
