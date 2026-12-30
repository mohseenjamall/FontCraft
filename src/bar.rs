//! The dark bar that floats under the fonts: the preview text, its size, the view and which view
//! opens first.
use eframe::egui;

use crate::app::{FontApp, SIZE_MAX, SIZE_MIN, SIZE_STEP};
use crate::grid::View;
use crate::theme::{self, color, space};
use crate::widgets::{self, Field, FieldIcon};

const HEIGHT: f32 = 52.0;
/// Between the bar and the bottom of the window.
const LIFT: f32 = 14.0;
/// What the fonts leave free for it at the bottom.
pub const ROOM: f32 = HEIGHT + LIFT + space::M;
const SIDE: f32 = 10.0;
/// The slider's value box and the gap before it.
const VALUE_W: f32 = 66.0;
const SWITCH_W: f32 = 150.0;
/// The narrowest the text field gets before something else goes.
const FIELD_MIN: f32 = 110.0;
/// Any narrower and it only shows its icon.
const FIELD_LEAST: f32 = 72.0;

/// What fits in a bar at most `room` wide: whether the pin has its label, and the widths of the
/// slider and the text field (0 for none), which would like to be `wanted`.
fn fit(room: f32, wanted: f32, sized: bool, labelled: bool) -> (bool, f32, f32) {
    let rest = |label: bool, slider: f32| {
        let pin = if label { widgets::PIN_WIDE } else { widgets::PIN_NARROW };
        let slider = if slider > 0.0 { slider + VALUE_W + space::M } else { 0.0 };
        2.0 * SIDE + SWITCH_W + pin + 2.0 * space::M + slider
    };
    let sliders: &[f32] = if sized { &[150.0, 110.0, 70.0, 0.0] } else { &[0.0] };
    for (label, full) in [(labelled, true), (false, false)] {
        for &slider in sliders {
            let left = room - rest(label, slider);
            if left >= if full { wanted } else { FIELD_MIN } {
                return (label, slider, left.min(wanted));
            }
        }
    }
    // With hardly any room there is no text field at all, and the bar is one gap shorter.
    let left = room - rest(false, 0.0);
    (false, 0.0, if left >= FIELD_LEAST { left } else { 0.0 })
}

impl FontApp {
    pub(crate) fn bar(&mut self, ctx: &egui::Context) {
        let stage = self.stage;
        let id = egui::Id::unique("preview text");
        let used = !self.text.is_empty() || ctx.memory(|m| m.has_focus(id));
        // The field opens up while it is in use.
        let wanted = ctx.animate_value_with_time(id.with("width"), if used { 340.0 } else { 244.0 }, if crate::platform::less_motion() { 0.0 } else { 0.18 });
        let sized = self.view != View::Grid;
        let (label, slider, field) = fit(stage.width() - 2.0 * space::L, wanted, sized, self.view != self.home);
        let area = egui::Area::new(egui::Id::unique("bar"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(stage.center_bottom() - egui::vec2(0.0, LIFT))
            .constrain(false);
        area.show(ctx, |ui| {
            let frame = egui::Frame::NONE
                .fill(color::HEADER)
                .stroke(egui::Stroke::new(1.0, color::CHROME_LINE))
                .corner_radius(theme::radius::DIALOG)
                .inner_margin(egui::Margin::symmetric(SIDE as i8, 0));
            frame.show(ui, |ui| {
                widgets::in_chrome(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = space::M;
                    ui.set_height(HEIGHT);
                    ui.horizontal_centered(|ui| {
                        let hint = "Type your own text";
                        if field > 0.0 {
                            Field { id, width: field, icon: FieldIcon::Text, hint, name: "Preview text", quiet: true, clearable: false, key: None }.show(ui, &mut self.text);
                        }
                        if slider > 0.0 {
                            ui.scope(|ui| {
                                ui.spacing_mut().slider_width = slider;
                                ui.spacing_mut().item_spacing.x = space::S;
                                if self.view == View::Reel {
                                    widgets::ruler_slider(ui, &mut self.reel.size, crate::reel::SIZE_MIN..=crate::reel::SIZE_MAX, SIZE_STEP);
                                } else {
                                    widgets::ruler_slider(ui, &mut self.size, SIZE_MIN..=SIZE_MAX, SIZE_STEP);
                                }
                            });
                        }
                        self.view_switch(ui, label);
                    });
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_gives_things_up_in_order() {
        assert_eq!(fit(1000.0, 244.0, true, true), (true, 150.0, 244.0), "all of it");
        assert_eq!(fit(1000.0, 244.0, false, false), (false, 0.0, 244.0), "the grid has no size");
        let widths: Vec<f32> = (200..1000).map(|w| w as f32).collect();
        for &w in &widths {
            let (label, slider, field) = fit(w, 340.0, true, true);
            let pin = if label { widgets::PIN_WIDE } else { widgets::PIN_NARROW };
            let slider = if slider > 0.0 { slider + VALUE_W + space::M } else { 0.0 };
            let all = 2.0 * SIDE + SWITCH_W + pin + 2.0 * space::M + slider + field;
            assert!(all <= w || field == 0.0, "{all} in {w}");
        }
        let (label, slider, field) = fit(488.0, 244.0, true, true);
        assert!(!label && slider >= 70.0 && field >= FIELD_MIN, "the smallest window keeps every control");
    }
}
