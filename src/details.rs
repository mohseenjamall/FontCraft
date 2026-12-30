//! The details panel on the right: the chosen family's path, on/off switch, styles and characters.
use eframe::egui::{self, FontId, RichText};

use crate::activate;
use crate::app::{FontApp, WATERFALL, all_active, pick_font};
use crate::charmap;
use crate::theme::{self, color};
use crate::widgets;

impl FontApp {
    pub(crate) fn details(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.selected.clone() else { return };
        let Some(fam) = self.families.iter().find(|f| f.name == name) else { return };
        let faces = fam.faces.clone();
        let files = fam.files();
        let on = all_active(&self.active, &self.disabled, fam);
        let saved_off = files.iter().any(|f| self.disabled.contains(&activate::norm(f)));
        let by_fontbase = files.iter().any(|f| self.fontbase_files.contains(&activate::norm(f)));
        let lock = Self::lock(fam);
        let can = lock.is_none();
        let can_remove = self.can_remove_added(fam);
        let shares: Vec<String> = self
            .families
            .iter()
            .filter(|f| f.name != name && f.faces.iter().any(|x| files.contains(&x.path)))
            .map(|f| f.name.clone())
            .collect();
        let mut clicked = false;
        let mut remove = false;
        egui::Panel::right("details")
            .default_size(420.0)
            .max_size(ui.available_width() * 0.6)
            .resizable(true)
            .frame(egui::Frame::NONE.fill(color::card()).inner_margin(egui::Margin::same(16)))
            .show(ui, |ui| {
                ui.visuals_mut().override_text_color = Some(color::ink());
                ui.visuals_mut().selection.bg_fill = color::selected();
                ui.visuals_mut().selection.stroke.color = color::ink();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).size(theme::size::DETAIL).color(color::ink()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::paper_button(ui, "×").on_hover_text("Close").clicked() {
                            self.selected = None;
                        }
                    });
                });
                ui.label(RichText::new(faces[0].path.display().to_string()).font(FontId::new(theme::size::META, theme::mono())).color(color::ink_muted()));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let text = match (can, on) {
                        (false, _) => if cfg!(windows) { "System font: needs administrator" } else { "Locked" },
                        (true, true) => "Turn off",
                        (true, false) => "Turn on",
                    };
                    // A locked font gets a plain label (a faded disabled button would fall under 4.5:1).
                    if can {
                        let resp = if on { widgets::paper_button(ui, text) } else { widgets::primary_button(ui, text) };
                        clicked = resp.clicked();
                    } else {
                        ui.label(RichText::new(text).size(theme::size::SECONDARY).color(color::ink_dim()))
                            .on_hover_text(lock.unwrap_or_default());
                    }
                    if on && can {
                        ui.label(RichText::new("On for all apps").size(theme::size::SECONDARY).color(color::accent()));
                    } else if saved_off {
                        ui.label(RichText::new("Off. Turn on restores it as it was.").size(theme::size::SECONDARY).color(color::ink_muted()));
                    }
                    ui.add_space(theme::space::M);
                    // The same menu the right-click opens, for anyone without a right button
                    // (and for keyboard users, who can reach this button with Tab).
                    let button = widgets::paper_button(ui, "Add to collection…").on_hover_text("Add or remove this font in your collections");
                    egui::Popup::menu(&button)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| self.collection_menu(ui, &name));
                });
                if can_remove {
                    ui.add_space(theme::space::XS);
                    remove = widgets::paper_button(ui, "Remove from list")
                        .on_hover_text("The font file stays on your disk")
                        .clicked();
                }
                if by_fontbase && can {
                    ui.label(RichText::new("FontBase may still show this font as on until you open it there.").size(11.0).color(color::ink_muted()));
                }
                if !shares.is_empty() && can {
                    ui.label(
                        RichText::new(format!("Also in this file: {}. They turn on and off together.", shares.join(", ")))
                            .size(11.0)
                            .color(color::ink_muted()),
                    );
                }
                if let Some(n) = &self.notice {
                    let notice = egui::Label::new(RichText::new(n).size(12.0).color(color::danger()))
                        .sense(egui::Sense::click());
                    if ui.add(notice).on_hover_text("Click to dismiss").clicked() {
                        self.notice = None;
                    }
                }
                ui.separator();
                let mut tab = self.charmap_tab;
                ui.horizontal(|ui| {
                    if let Some(t) = widgets::segmented(ui, &["Styles", "Characters"], tab, None) {
                        tab = t;
                    }
                });
                self.charmap_tab = tab;
                ui.add_space(theme::space::S);
                match tab {
                    0 => {
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            for (k, face) in faces.iter().enumerate() {
                                let fam = self.loader.family(face);
                                let label = RichText::new(&face.style).size(22.0);
                                let label = match fam {
                                    Some(f) => label.family(f),
                                    None => label.color(color::canvas_line()),
                                };
                                if ui.selectable_label(self.selected_face == k, label).clicked() {
                                    self.selected_face = k;
                                }
                            }
                            ui.add_space(16.0);
                            widgets::paper_section_label(ui, "Waterfall");
                            let face = &faces[self.selected_face.min(faces.len() - 1)];
                            let sample = self.sample(face);
                            if let Some(f) = self.loader.family(face) {
                                for size in WATERFALL {
                                    let d = pick_font(ui.ctx(), f.clone(), &sample, size, color::ink());
                                    ui.label(RichText::new(format!("{size} px")).font(FontId::new(theme::size::META, theme::mono())).color(color::ink_muted()));
                                    ui.add(egui::Label::new(RichText::new(&sample).font(d.font).color(d.color)).wrap());
                                }
                            }
                        });
                    }
                    _ => {
                        let ctx = ui.ctx().clone();
                        charmap::characters_tab(
                            ui,
                            &faces,
                            self.selected_face,
                            &mut self.loader,
                            &mut self.charmap,
                            &ctx,
                        );
                    }
                }
            });
        if remove {
            self.remove_added_family(&name);
        } else if clicked {
            self.toggle(&name);
        }
    }
}
