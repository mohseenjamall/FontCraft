//! The header row: search, preview text, size slider and the view switch with its default pin.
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
                    let sized = self.view != grid::View::Grid;
                    // Narrow windows shrink the controls and drop the "Size" label so nothing is pushed out of the header.
                    let avail = ui.available_width();
                    let (slider_w, search_w, show_label) = if avail < 800.0 {
                        (64.0, 100.0, false)
                    } else if avail < 1000.0 {
                        (64.0, 120.0, true)
                    } else {
                        (100.0, 180.0, true)
                    };
                    // The size slider belongs to the list and the reel, each with its own size; in the grid the preview box takes its freed width.
                    let slider_w = if sized { slider_w } else { 0.0 };
                    let label_w = if sized && show_label { 40.0 } else { 0.0 };
                    let gaps = (if sized { 5.0 } else { 4.0 }) * theme::space::M;
                    let pin_label = avail >= 1000.0;
                    let pin_w = if pin_label { widgets::PIN_WIDE } else { widgets::PIN_NARROW };
                    let width = (avail - label_w - slider_w - 70.0 - 146.0 - pin_w - search_w - gaps).max(100.0);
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
                    if sized {
                        ui.scope(|ui| {
                            ui.spacing_mut().slider_width = slider_w;
                            if show_label {
                                ui.label(RichText::new("Size").color(color::CHROME_TEXT_DIM));
                            }
                            if self.view == grid::View::Reel {
                                widgets::ruler_slider(ui, &mut self.reel.size, crate::reel::SIZE_MIN..=crate::reel::SIZE_MAX, SIZE_STEP);
                            } else {
                                widgets::ruler_slider(ui, &mut self.size, SIZE_MIN..=SIZE_MAX, SIZE_STEP);
                            }
                        });
                        ui.add_space(theme::space::M);
                    }
                    self.view_switch(ui, pin_label);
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
