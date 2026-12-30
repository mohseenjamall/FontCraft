//! Shared chrome widgets: buttons, a section label, the ruler slider and the switch.
use std::ops::RangeInclusive;

use eframe::egui::{self, Color32, FontId, Response, RichText, Stroke};

use crate::theme::{self, color, radius, size, space};

/// Minor ruler tick: every 6 px of value.
const TICK_MINOR: f32 = 6.0;
/// Major ruler tick: every 30 px of value.
const TICK_MAJOR: f32 = 30.0;
const TICK_MINOR_HEIGHT: f32 = 3.0;
const TICK_MAJOR_HEIGHT: f32 = 6.0;
/// Hard cap so the ruler can never flood the frame with painter calls.
const TICK_LIMIT: usize = 36;

/// Cobalt with white text; hover and press use their own tokens.
pub fn primary_button(ui: &mut egui::Ui, label: &str) -> Response {
    button(
        ui,
        label,
        color::COBALT,
        color::COBALT_HOVER,
        color::COBALT_PRESSED,
        Stroke::NONE,
        Color32::WHITE,
    )
}

/// Transparent with a 1 px hairline; the fill rises on hover.
pub fn ghost_button(ui: &mut egui::Ui, label: &str) -> Response {
    button(
        ui,
        label,
        Color32::TRANSPARENT,
        color::CHROME_HOVER,
        color::CHROME_RAISED,
        Stroke::new(1.0, color::CHROME_LINE),
        color::CHROME_TEXT,
    )
}

/// A destructive action: danger fill with the card colour for the label, which stays readable
/// in both themes (see the contrast test in `theme`).
pub fn danger_button(ui: &mut egui::Ui, label: &str) -> Response {
    button(ui, label, color::danger(), color::danger(), color::danger(), Stroke::NONE, color::card())
}

/// The ghost button for the light canvas (details panel); muted text when the ui is disabled.
pub fn paper_button(ui: &mut egui::Ui, label: &str) -> Response {
    let text = if ui.is_enabled() { color::ink() } else { color::ink_muted() };
    button(ui, label, Color32::TRANSPARENT, color::canvas_hover(), color::selected(), Stroke::new(1.0, color::canvas_line()), text)
}

/// A [`paper_button`] that stays pressed while `on`.
pub fn paper_toggle(ui: &mut egui::Ui, label: &str, on: bool) -> Response {
    let (fill, line) = if on { (color::selected(), color::accent()) } else { (Color32::TRANSPARENT, color::canvas_line()) };
    let response = button(ui, label, fill, color::canvas_hover(), color::selected(), Stroke::new(1.0, line), color::ink());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    response
}

/// A square button with a speaker, crossed out when `on` is false.
pub fn speaker(ui: &mut egui::Ui, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let fill = if response.hovered() { color::canvas_hover() } else { Color32::TRANSPARENT };
    let line = if response.has_focus() { color::accent() } else { color::canvas_line() };
    let painter = ui.painter();
    painter.rect(rect, radius::CONTROL, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    let p = |x: f32, y: f32| rect.center() + egui::vec2(x, y);
    let stroke = Stroke::new(1.3, color::ink());
    painter.add(egui::Shape::closed_line(vec![p(-7.0, -2.0), p(-4.0, -2.0), p(-0.5, -5.0), p(-0.5, 5.0), p(-4.0, 2.0), p(-7.0, 2.0)], stroke));
    if on {
        painter.add(egui::Shape::line(vec![p(2.5, -2.5), p(3.5, 0.0), p(2.5, 2.5)], stroke));
        painter.add(egui::Shape::line(vec![p(5.0, -4.5), p(6.8, 0.0), p(5.0, 4.5)], stroke));
    } else {
        painter.line_segment([p(2.5, -2.5), p(7.0, 2.5)], stroke);
        painter.line_segment([p(2.5, 2.5), p(7.0, -2.5)], stroke);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Small heading above a group on the light canvas (the waterfall list).
pub fn paper_section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::new(size::BODY, theme::medium())).color(color::ink_dim()));
}

/// Shared drawing for the button kinds, so all keep the same metrics.
fn button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    hover: Color32,
    pressed: Color32,
    stroke: Stroke,
    text: Color32,
) -> Response {
    let font = FontId::new(size::BODY, theme::medium());
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text);
    let padding = egui::vec2(space::M, 6.0);
    let mut wanted = galley.size() + 2.0 * padding;
    if ui.layout().horizontal_justify() {
        wanted.x = ui.available_width();
    }
    let (rect, response) = ui.allocate_exact_size(wanted, egui::Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        pressed
    } else if response.hovered() {
        hover
    } else {
        fill
    };
    ui.painter().rect(rect, radius::CONTROL, fill, stroke, egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A two-or-more segment switch, 28 px high with a hairline track: the chosen segment sits on
/// `CHROME_RAISED`, the others are dim and lift on hover. `marked` gets a
/// short accent line under its label. Returns the segment clicked this frame.
pub fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: usize, marked: Option<usize>) -> Option<usize> {
    const HEIGHT: f32 = 28.0;
    let font = FontId::new(size::BODY, theme::medium());
    // Placeholder colour, so the same galley can be painted as chosen or dim.
    let galleys: Vec<std::sync::Arc<egui::Galley>> = labels
        .iter()
        .map(|label| ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER))
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| (g.size().x + 2.0 * space::M).max(HEIGHT)).collect();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(widths.iter().sum(), HEIGHT), egui::Sense::click());
    let painter = ui.painter();
    painter.rect(rect, radius::CONTROL, Color32::TRANSPARENT, Stroke::new(1.0, color::CHROME_LINE), egui::StrokeKind::Inside);
    let pointer = response.hover_pos();
    let mut left = rect.left();
    let mut clicked = None;
    for (i, galley) in galleys.into_iter().enumerate() {
        let seg = egui::Rect::from_min_size(egui::pos2(left, rect.top()), egui::vec2(widths[i], HEIGHT));
        left += widths[i];
        let inner = seg.shrink(2.0);
        let hovered = pointer.is_some_and(|p| seg.contains(p));
        let chosen = i == selected;
        if chosen {
            painter.rect(inner, radius::CONTROL, color::CHROME_RAISED, Stroke::new(1.0, color::CHROME_LINE), egui::StrokeKind::Inside);
        } else if hovered {
            painter.rect_filled(inner, radius::CONTROL, color::CHROME_HOVER);
        }
        let text = if chosen { color::CHROME_TEXT } else { color::CHROME_TEXT_DIM };
        painter.galley(seg.center() - galley.size() / 2.0, galley, text);
        if marked == Some(i) {
            let line = egui::Rect::from_center_size(egui::pos2(seg.center().x, inner.bottom() - 2.0), egui::vec2(12.0, 2.0));
            painter.rect_filled(line, 1.0, color::ACCENT_ON_DARK);
        }
        if hovered && response.clicked() {
            clicked = Some(i);
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    clicked
}

/// Room the pin takes in the header, with and without its label.
pub const PIN_WIDE: f32 = 126.0;
pub const PIN_NARROW: f32 = 28.0;

/// The pin beside the view switch: "Set as default", or a quiet "Default view" when this view
/// already is. Without `label` only the pin shows.
pub fn pin(ui: &mut egui::Ui, pinned: bool, label: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(if label { PIN_WIDE } else { PIN_NARROW }, 28.0), egui::Sense::click());
    let name = if pinned { "Default view" } else { "Set as default" };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, pinned, name));
    let painter = ui.painter();
    if !pinned {
        let fill = if response.hovered() { color::CHROME_HOVER } else { Color32::TRANSPARENT };
        let line = if response.has_focus() { color::ACCENT_ON_DARK } else { color::CHROME_LINE };
        painter.rect(rect, radius::CONTROL, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    }
    let ink = if pinned { color::CHROME_TEXT_DIM } else { color::CHROME_TEXT };
    // A 16 px pushpin: head, waist, collar and needle.
    let at = egui::pos2(if label { rect.left() + space::S } else { rect.center().x - 8.0 }, rect.center().y - 8.0);
    let p = |x: f32, y: f32| at + egui::vec2(x, y);
    let stroke = Stroke::new(1.3, ink);
    painter.line_segment([p(5.5, 2.5), p(10.5, 2.5)], stroke);
    let body = vec![p(6.5, 2.5), p(9.5, 2.5), p(9.5, 6.5), p(11.5, 9.0), p(4.5, 9.0), p(6.5, 6.5)];
    if pinned {
        // The waist makes the outline concave, so it is filled as two convex parts.
        painter.rect_filled(egui::Rect::from_min_max(p(6.5, 2.5), p(9.5, 6.5)), 0.0, ink);
        painter.add(egui::Shape::convex_polygon(vec![p(6.5, 6.5), p(9.5, 6.5), p(11.5, 9.0), p(4.5, 9.0)], ink, Stroke::NONE));
    }
    painter.add(egui::Shape::closed_line(body, stroke));
    painter.line_segment([p(8.0, 9.0), p(8.0, 14.0)], stroke);
    if label {
        let font = FontId::new(size::BODY, theme::medium());
        painter.text(egui::pos2(at.x + 22.0, rect.center().y), egui::Align2::LEFT_CENTER, name, font, ink);
    }
    if pinned { response } else { response.on_hover_cursor(egui::CursorIcon::PointingHand) }
}

/// Text that acts as a link: cobalt, underlined, pointing hand.
pub fn link(ui: &mut egui::Ui, text: &str) -> Response {
    let label = egui::Label::new(RichText::new(text).size(size::SECONDARY).color(color::accent()).underline()).sense(egui::Sense::click());
    ui.add(label).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Small heading above a group of rows: 13 px medium, secondary colour.
pub fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::new(size::BODY, theme::medium())).color(color::CHROME_TEXT_DIM));
}

/// The normal egui slider with its value in px, plus a ruler under the track.
pub fn ruler_slider(ui: &mut egui::Ui, value: &mut f32, range: RangeInclusive<f32>, step: f64) -> Response {
    let response = ui.add(egui::Slider::new(value, range.clone()).step_by(step).suffix(" px"));
    // The slider and its value box share one response; the track is the slider's own width.
    let track = egui::Rect::from_min_size(
        response.rect.left_top(),
        egui::vec2(ui.spacing().slider_width, response.rect.height()),
    );
    let ruler = egui::Rect::from_min_max(
        egui::pos2(track.left(), track.bottom() + 1.0),
        egui::pos2(track.right(), track.bottom() + 1.0 + TICK_MAJOR_HEIGHT),
    );
    // Painted into the header's spare height without moving the cursor, so the next widget keeps its place.
    paint_ticks(ui.painter(), track, ruler, &range);
    response
}

fn paint_ticks(painter: &egui::Painter, track: egui::Rect, ruler: egui::Rect, range: &RangeInclusive<f32>) {
    let (min, max) = (*range.start(), *range.end());
    if max <= min {
        return;
    }
    // The handle centres are inset from the track ends by its radius, as the slider draws them.
    let inset = track.height() / 2.5;
    let span = track.width() - 2.0 * inset;
    if span <= 0.0 {
        return;
    }
    let stroke = Stroke::new(1.0, color::CHROME_LINE);
    let mut value = (min / TICK_MINOR).ceil() * TICK_MINOR;
    let mut drawn = 0;
    while value <= max + 0.001 && drawn < TICK_LIMIT {
        let t = (value - min) / (max - min);
        let x = track.left() + inset + t * span;
        let turns = value / TICK_MAJOR;
        let major = (turns - turns.round()).abs() < 0.001;
        let height = if major { TICK_MAJOR_HEIGHT } else { TICK_MINOR_HEIGHT };
        painter.vline(x, egui::Rangef::new(ruler.top(), ruler.top() + height), stroke);
        drawn += 1;
        value += TICK_MINOR;
    }
}

const SWITCH_W: f32 = 34.0;
const SWITCH_H: f32 = 18.0;

/// A pill switch whose right edge is at `right_center`: cobalt with the knob right when on,
/// a hairline outline with the knob left when off. The click target is a little larger.
pub fn switch(ui: &mut egui::Ui, id: egui::Id, right_center: egui::Pos2, on: bool) -> Response {
    let rect = egui::Rect::from_min_size(
        egui::pos2(right_center.x - SWITCH_W, right_center.y - SWITCH_H / 2.0),
        egui::vec2(SWITCH_W, SWITCH_H),
    );
    let response = ui.interact(rect.expand2(egui::vec2(4.0, 5.0)), id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let round = SWITCH_H / 2.0;
    let knob_x = if on { rect.right() - round } else { rect.left() + round };
    let painter = ui.painter();
    if on {
        let fill = if response.hovered() { color::accent_hover() } else { color::accent() };
        painter.rect_filled(rect, round, fill);
        painter.circle_filled(egui::pos2(knob_x, rect.center().y), round - 3.0, color::card());
    } else {
        let fill = if response.hovered() { color::canvas_hover() } else { Color32::TRANSPARENT };
        painter.rect(rect, round, fill, Stroke::new(1.0, color::ink_muted()), egui::StrokeKind::Inside);
        painter.circle_filled(egui::pos2(knob_x, rect.center().y), round - 4.5, color::ink_muted());
    }
    response
}

/// "Locked" in muted text, right-aligned at `right_center`, with the reason on hover (a font
/// the system owns has no switch).
pub fn locked(ui: &mut egui::Ui, id: egui::Id, right_center: egui::Pos2, reason: &str) {
    let galley = ui.painter().layout_no_wrap("Locked".to_owned(), FontId::proportional(size::META), color::ink_muted());
    let rect = egui::Rect::from_min_size(egui::pos2(right_center.x - galley.size().x, right_center.y - galley.size().y / 2.0), galley.size());
    ui.painter().galley(rect.min, galley, color::ink_muted());
    ui.interact(rect.expand(4.0), id, egui::Sense::hover()).on_hover_text(reason);
}

/// A menu entry the full width of its menu. `checked` is `Some` for an entry that can be ticked.
pub fn menu_row(ui: &mut egui::Ui, label: &str, checked: Option<bool>, text: Color32) -> Response {
    const HEIGHT: f32 = 30.0;
    /// Room for the box, kept on every row so the labels line up.
    const GUTTER: f32 = 22.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), egui::Sense::click());
    response.widget_info(|| match checked {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, true, label),
    });
    let painter = ui.painter();
    if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, radius::CONTROL, color::canvas_hover());
    }
    if let Some(on) = checked {
        let square = egui::Rect::from_center_size(egui::pos2(rect.left() + space::S + 7.0, rect.center().y), egui::vec2(14.0, 14.0));
        if on {
            painter.rect_filled(square, 3.0, color::COBALT);
            let at = |x: f32, y: f32| square.min + egui::vec2(x, y);
            painter.line(vec![at(3.0, 7.0), at(6.0, 10.0), at(11.0, 4.0)], Stroke::new(1.5, Color32::WHITE));
        } else {
            painter.rect_stroke(square, 3.0, Stroke::new(1.0, color::ink_muted()), egui::StrokeKind::Inside);
        }
    }
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(size::BODY), text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - GUTTER - 2.0 * space::S);
    let galley = painter.layout_job(job);
    painter.galley(egui::pos2(rect.left() + space::S + GUTTER, rect.center().y - galley.size().y / 2.0), galley, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
