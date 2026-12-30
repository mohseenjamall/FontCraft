//! Design tokens. The only file that builds colors from raw RGB.
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Color32};

const fn hex(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }

/// The working-surface colours for one theme. `LIGHT` is today's look, unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub paper: Color32,
    pub card: Color32,
    pub selected: Color32,
    pub canvas_hover: Color32,
    pub canvas_line: Color32,
    pub ink: Color32,
    pub ink_dim: Color32,
    pub ink_muted: Color32,
    pub accent: Color32,
    pub danger: Color32,
}

impl Palette {
    pub const LIGHT: Self = Self {
        paper: hex(0xF7, 0xF5, 0xF0),
        card: hex(0xFF, 0xFF, 0xFF),
        selected: hex(0xE4, 0xEA, 0xFB),
        canvas_hover: hex(0xEF, 0xEC, 0xE5),
        canvas_line: hex(0xE3, 0xDF, 0xD6),
        ink: hex(0x1B, 0x1C, 0x1F),
        ink_dim: hex(0x5B, 0x5F, 0x66),
        ink_muted: hex(0x6C, 0x70, 0x77),
        accent: hex(0x1A, 0x4A, 0xC4),
        danger: hex(0xB4, 0x23, 0x18),
    };
    pub const DARK: Self = Self {
        paper: hex(0x14, 0x16, 0x1A),
        card: hex(0x1C, 0x1F, 0x26),
        selected: hex(0x22, 0x30, 0x5A),
        canvas_hover: hex(0x1F, 0x23, 0x2C),
        canvas_line: hex(0x2A, 0x2D, 0x33),
        ink: hex(0xE8, 0xEA, 0xEE),
        ink_dim: hex(0xA3, 0xA8, 0xB1),
        ink_muted: hex(0x8A, 0x90, 0x9A),
        accent: hex(0x8C, 0xA0, 0xFF),
        danger: hex(0xF0, 0x78, 0x6C),
    };
    /// The reel on ink, the header's colour, in either theme.
    pub const INK: Self = Self {
        paper: hex(0x10, 0x12, 0x16),
        card: hex(0x10, 0x12, 0x16),
        canvas_hover: hex(0x1F, 0x23, 0x30),
        ..Self::DARK
    };
    /// The reel on cobalt, in either theme: white is the accent.
    pub const COBALT: Self = Self {
        paper: hex(0x1A, 0x4A, 0xC4),
        card: hex(0x1A, 0x4A, 0xC4),
        selected: hex(0x24, 0x57, 0xD6),
        canvas_hover: hex(0x24, 0x57, 0xD6),
        canvas_line: hex(0x5F, 0x80, 0xDD),
        ink: hex(0xFF, 0xFF, 0xFF),
        ink_dim: hex(0xDB, 0xE3, 0xFB),
        ink_muted: hex(0xDB, 0xE3, 0xFB),
        accent: hex(0xFF, 0xFF, 0xFF),
        danger: hex(0xFF, 0xD9, 0xD5),
    };

    /// The floating bar, menus and dialogs, dark in either theme.
    pub const CHROME: Self = Self {
        paper: hex(0x15, 0x17, 0x1B),
        card: hex(0x1F, 0x23, 0x30),
        selected: hex(0x2A, 0x30, 0x42),
        canvas_hover: hex(0x2A, 0x30, 0x42),
        ink_muted: hex(0xA3, 0xA8, 0xB1),
        ..Self::DARK
    };

    /// Part of the way from this palette to `to`.
    pub fn toward(&self, to: &Self, t: f32) -> Self {
        let mix = |a: Color32, b: Color32| a.lerp_to_gamma(b, t);
        Self {
            paper: mix(self.paper, to.paper),
            card: mix(self.card, to.card),
            selected: mix(self.selected, to.selected),
            canvas_hover: mix(self.canvas_hover, to.canvas_hover),
            canvas_line: mix(self.canvas_line, to.canvas_line),
            ink: mix(self.ink, to.ink),
            ink_dim: mix(self.ink_dim, to.ink_dim),
            ink_muted: mix(self.ink_muted, to.ink_muted),
            accent: mix(self.accent, to.accent),
            danger: mix(self.danger, to.danger),
        }
    }
}

/// Set from the OS theme once per frame; read by the colour accessors.
static DARK_THEME: AtomicBool = AtomicBool::new(false);

pub mod color {
    use std::cell::Cell;
    use std::sync::atomic::Ordering;

    use super::{Color32, DARK_THEME, Palette, hex};

    pub const HEADER: Color32 = hex(0x10, 0x12, 0x16);
    pub const SIDEBAR: Color32 = hex(0x15, 0x17, 0x1B);
    pub const CHROME_RAISED: Color32 = hex(0x1F, 0x23, 0x30);
    pub const CHROME_HOVER: Color32 = hex(0x1A, 0x1D, 0x23);
    pub const CHROME_LINE: Color32 = hex(0x2A, 0x2D, 0x33);
    /// Around the menus and dialogs that float over the fonts.
    pub const POPUP_LINE: Color32 = hex(0x3A, 0x3F, 0x4A);
    pub const CHROME_TEXT: Color32 = hex(0xE8, 0xEA, 0xEE);
    pub const CHROME_TEXT_DIM: Color32 = hex(0xA3, 0xA8, 0xB1);
    pub const CHROME_TEXT_MUTED: Color32 = hex(0x7B, 0x81, 0x8B);
    /// Error text on the dark chrome: the light palette's danger is too dark for it.
    pub const CHROME_DANGER: Color32 = hex(0xF0, 0x78, 0x6C);
    pub const ACCENT_ON_DARK: Color32 = hex(0x6A, 0x85, 0xFF);
    pub const COBALT: Color32 = hex(0x1A, 0x4A, 0xC4);
    pub const COBALT_HOVER: Color32 = hex(0x24, 0x57, 0xD6);
    pub const COBALT_PRESSED: Color32 = hex(0x17, 0x3F, 0xA8);
    #[allow(dead_code)] // part of the token set; no success state in the UI yet
    pub const SUCCESS: Color32 = hex(0x2F, 0x7D, 0x4F);

    thread_local! {
        /// The palette in use inside [`on`].
        static STAGE: Cell<Option<Palette>> = const { Cell::new(None) };
    }

    /// The palette of the current theme, or the one given to [`on`].
    pub fn palette() -> Palette {
        STAGE.get().unwrap_or(if DARK_THEME.load(Ordering::Relaxed) { Palette::DARK } else { Palette::LIGHT })
    }

    /// Draws `add` with these working-surface colours instead of the theme's.
    pub fn on<R>(palette: Palette, add: impl FnOnce() -> R) -> R {
        let was = STAGE.replace(Some(palette));
        let result = add();
        STAGE.set(was);
        result
    }

    pub fn paper() -> Color32 { palette().paper }
    pub fn card() -> Color32 { palette().card }
    pub fn selected() -> Color32 { palette().selected }
    pub fn canvas_hover() -> Color32 { palette().canvas_hover }
    pub fn canvas_line() -> Color32 { palette().canvas_line }
    pub fn ink() -> Color32 { palette().ink }
    pub fn ink_dim() -> Color32 { palette().ink_dim }
    pub fn ink_muted() -> Color32 { palette().ink_muted }
    pub fn accent() -> Color32 { palette().accent }
    pub fn danger() -> Color32 { palette().danger }

    /// The switch's on fill when hovered: today's cobalt hover in light, the accent in dark.
    pub fn accent_hover() -> Color32 {
        if let Some(stage) = STAGE.get() {
            stage.accent
        } else if DARK_THEME.load(Ordering::Relaxed) { Palette::DARK.accent } else { COBALT_HOVER }
    }
}

pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    #[allow(dead_code)] // top of the spacing scale
    pub const XL: f32 = 24.0;
    #[allow(dead_code)]
    pub const XXL: f32 = 32.0;
}

/// f32: egui's `corner_radius(8.0)` call sites in app.rs pass floats.
pub mod radius {
    pub const CONTROL: f32 = 8.0;
    pub const CARD: f32 = 12.0;
    /// Dialogs and the floating bar.
    pub const DIALOG: f32 = 16.0;
}

pub mod size {
    pub const META: f32 = 11.0;
    pub const SECONDARY: f32 = 12.0;
    pub const BODY: f32 = 13.0;
    #[allow(dead_code)] // section title size, used by the next view
    pub const TITLE: f32 = 15.0;
    pub const DETAIL: f32 = 20.0;
}

pub const ROW_HEIGHT: f32 = 32.0;

#[cfg(test)] // only the contrast test measures colours
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio, 1.0 to 21.0, order-independent.
#[cfg(test)]
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Archivo Medium, for fixed English labels only.
pub fn medium() -> egui::FontFamily {
    egui::FontFamily::Name("ui-medium".into())
}

/// IBM Plex Mono.
pub fn mono() -> egui::FontFamily {
    egui::FontFamily::Name("ui-mono".into())
}

/// Reads the OS theme into the flag; call once at the top of each frame.
pub fn sync(ctx: &egui::Context) {
    DARK_THEME.store(ctx.theme() == egui::Theme::Dark, Ordering::Relaxed);
}

/// Registers the UI faces and applies the design system. Call once, at startup.
pub fn apply(ctx: &egui::Context) {
    register_fonts(ctx);
    ctx.all_styles_mut(|style| {
        style.text_styles = text_styles();
        style.spacing = spacing();
    });
    ctx.style_mut_of(egui::Theme::Light, |style| style.visuals = paper_visuals(&Palette::LIGHT, false));
    ctx.style_mut_of(egui::Theme::Dark, |style| style.visuals = paper_visuals(&Palette::DARK, true));
}

fn register_fonts(ctx: &egui::Context) {
    let inserts: [(&str, &'static [u8], egui::FontFamily); 3] = [
        ("Archivo", include_bytes!("../assets/fonts/Archivo-Regular.ttf") as &[u8], egui::FontFamily::Proportional),
        ("ui-medium", include_bytes!("../assets/fonts/Archivo-Medium.ttf"), medium()),
        ("ui-mono", include_bytes!("../assets/fonts/PlexMono-Regular.ttf"), mono()),
    ];
    for (name, bytes, family) in inserts {
        let family = egui::InsertFontFamily { family, priority: egui::FontPriority::Highest };
        ctx.add_font(egui::FontInsert::new(name, egui::FontData::from_static(bytes), vec![family]));
    }
}

fn text_styles() -> std::collections::BTreeMap<egui::TextStyle, egui::FontId> {
    use egui::TextStyle::{Body, Button, Heading, Monospace, Small};
    [
        (Small, egui::FontId::proportional(size::META)),
        (Body, egui::FontId::proportional(size::BODY)),
        (Button, egui::FontId::proportional(size::BODY)),
        (Heading, egui::FontId::proportional(size::DETAIL)),
        (Monospace, egui::FontId::new(size::BODY, mono())),
    ]
    .into()
}

fn spacing() -> egui::Spacing {
    let mut s = egui::Spacing::default();
    s.item_spacing = egui::vec2(space::S, space::XS);
    s.button_padding = egui::vec2(space::M, space::XS);
    s.menu_margin = egui::Margin::same(space::S as i8);
    s.window_margin = egui::Margin::same(space::M as i8);
    s.indent = space::L;
    s.icon_spacing = space::XS;
    s
}

fn widget(state: &mut egui::style::WidgetVisuals, bg: Color32, line: Color32, text: Color32) {
    state.bg_fill = bg;
    state.weak_bg_fill = bg;
    state.bg_stroke = egui::Stroke::new(1.0, line);
    state.fg_stroke = egui::Stroke::new(1.0, text);
    state.corner_radius = egui::CornerRadius::same(radius::CONTROL as u8);
    state.expansion = 0.0;
}

fn widgets(base: Color32, fill: Color32, hover: Color32, pressed: Color32, line: Color32, text: Color32) -> egui::style::Widgets {
    let mut w = egui::style::Widgets::default();
    widget(&mut w.noninteractive, base, line, text);
    widget(&mut w.inactive, fill, line, text);
    widget(&mut w.hovered, hover, line, text);
    widget(&mut w.active, pressed, line, text);
    widget(&mut w.open, hover, line, text);
    w
}

fn paper_visuals(p: &Palette, dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(p.ink);
    v.panel_fill = p.paper;
    v.window_fill = p.card;
    v.faint_bg_color = p.canvas_hover;
    v.extreme_bg_color = p.card;
    v.code_bg_color = p.canvas_hover;
    v.window_stroke = egui::Stroke::new(1.0, p.canvas_line);
    // Selection and primary buttons keep the cobalt fill with white text in both themes.
    v.selection.bg_fill = color::COBALT;
    v.selection.stroke = egui::Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = p.accent;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.widgets = widgets(p.paper, p.card, p.canvas_hover, p.selected, p.canvas_line, p.ink);
    v
}

/// Dark controls for the header and sidebar, with the accent for selection.
pub fn chrome_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(color::CHROME_TEXT);
    v.panel_fill = color::SIDEBAR;
    v.window_fill = color::HEADER;
    v.faint_bg_color = color::CHROME_HOVER;
    v.extreme_bg_color = color::HEADER;
    v.code_bg_color = color::CHROME_HOVER;
    v.window_stroke = egui::Stroke::new(1.0, color::CHROME_LINE);
    v.selection.bg_fill = color::ACCENT_ON_DARK;
    v.selection.stroke = egui::Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = color::ACCENT_ON_DARK;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.widgets = widgets(color::HEADER, color::CHROME_RAISED, color::CHROME_HOVER, color::CHROME_RAISED, color::CHROME_LINE, color::CHROME_TEXT);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test] fn contrast_of_black_on_white_is_21() { assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01); }
    #[test] fn light_palette_keeps_todays_values() {
        let p = Palette::LIGHT;
        assert_eq!(p.paper, Color32::from_rgb(0xF7, 0xF5, 0xF0));
        assert_eq!(p.card, Color32::from_rgb(0xFF, 0xFF, 0xFF));
        assert_eq!(p.selected, Color32::from_rgb(0xE4, 0xEA, 0xFB));
        assert_eq!(p.canvas_hover, Color32::from_rgb(0xEF, 0xEC, 0xE5));
        assert_eq!(p.canvas_line, Color32::from_rgb(0xE3, 0xDF, 0xD6));
        assert_eq!(p.ink, Color32::from_rgb(0x1B, 0x1C, 0x1F));
        assert_eq!(p.ink_dim, Color32::from_rgb(0x5B, 0x5F, 0x66));
        assert_eq!(p.ink_muted, Color32::from_rgb(0x6C, 0x70, 0x77));
        assert_eq!(p.accent, color::COBALT);
        assert_eq!(p.danger, Color32::from_rgb(0xB4, 0x23, 0x18));
    }
    #[test] fn dark_palette_differs_from_light() {
        let (l, d) = (Palette::LIGHT, Palette::DARK);
        assert_ne!(l.paper, d.paper);
        assert_ne!(l.card, d.card);
        assert_ne!(l.selected, d.selected);
        assert_ne!(l.canvas_hover, d.canvas_hover);
        assert_ne!(l.canvas_line, d.canvas_line);
        assert_ne!(l.ink, d.ink);
        assert_ne!(l.ink_dim, d.ink_dim);
        assert_ne!(l.ink_muted, d.ink_muted);
        assert_ne!(l.accent, d.accent);
        assert_ne!(l.danger, d.danger);
    }
    #[test] fn accessors_follow_the_dark_flag() {
        let was = DARK_THEME.swap(true, Ordering::SeqCst);
        assert_eq!(color::paper(), Palette::DARK.paper);
        assert_eq!(color::card(), Palette::DARK.card);
        assert_eq!(color::selected(), Palette::DARK.selected);
        assert_eq!(color::canvas_hover(), Palette::DARK.canvas_hover);
        assert_eq!(color::canvas_line(), Palette::DARK.canvas_line);
        assert_eq!(color::ink(), Palette::DARK.ink);
        assert_eq!(color::ink_dim(), Palette::DARK.ink_dim);
        assert_eq!(color::ink_muted(), Palette::DARK.ink_muted);
        assert_eq!(color::accent(), Palette::DARK.accent);
        assert_eq!(color::danger(), Palette::DARK.danger);
        DARK_THEME.store(false, Ordering::SeqCst);
        assert_eq!(color::paper(), Palette::LIGHT.paper);
        assert_eq!(color::accent(), Palette::LIGHT.accent);
        DARK_THEME.store(was, Ordering::SeqCst);
    }
    #[test] fn a_stage_replaces_the_colours_only_inside_it() {
        let outside = color::palette();
        color::on(Palette::COBALT, || {
            assert_eq!((color::card(), color::accent_hover()), (Palette::COBALT.card, Color32::WHITE));
            color::on(Palette::INK, || assert_eq!(color::card(), Palette::INK.card));
            assert_eq!(color::palette(), Palette::COBALT);
        });
        assert_eq!(color::palette(), outside);
        assert_eq!(Palette::LIGHT.toward(&Palette::INK, 1.0), Palette::INK);
        assert_eq!(Palette::LIGHT.toward(&Palette::INK, 0.0), Palette::LIGHT);
    }
    #[test] fn text_roles_reach_4_5_on_their_surface() {
        use color::*;
        for p in [Palette::LIGHT, Palette::DARK, Palette::INK, Palette::COBALT, Palette::CHROME] {
            for (fg, bg) in [(p.ink, p.paper), (p.ink_dim, p.paper), (p.ink_muted, p.paper),
                (p.ink_muted, p.card), (p.accent, p.paper), (p.accent, p.selected),
                (p.ink, p.selected), (p.danger, p.card)] {
                assert!(contrast(fg, bg) >= 4.5, "{fg:?} on {bg:?} = {}", contrast(fg, bg));
            }
        }
        // Chrome and primary-button pairs do not change with the theme.
        for (fg, bg) in [(CHROME_TEXT, SIDEBAR), (CHROME_TEXT, HEADER), (CHROME_TEXT_DIM, SIDEBAR),
            (CHROME_TEXT_MUTED, SIDEBAR), (CHROME_DANGER, SIDEBAR), (CHROME_DANGER, CHROME_RAISED),
            (ACCENT_ON_DARK, SIDEBAR), (Color32::WHITE, COBALT),
            (Color32::WHITE, COBALT_HOVER)] {
            assert!(contrast(fg, bg) >= 4.5, "{fg:?} on {bg:?} = {}", contrast(fg, bg));
        }
    }
    #[test] fn hairlines_are_visible_but_quiet() {
        use color::*;
        assert!(contrast(CHROME_LINE, SIDEBAR) >= 1.2);
        for p in [Palette::LIGHT, Palette::DARK] {
            assert!(contrast(p.canvas_line, p.paper) >= 1.1, "{:?} on {:?} = {}", p.canvas_line, p.paper, contrast(p.canvas_line, p.paper));
        }
    }
    #[test] fn apply_sets_the_text_scale() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let s = ctx.global_style();
        assert_eq!(s.text_styles[&egui::TextStyle::Body].size, size::BODY);
        assert_eq!(s.text_styles[&egui::TextStyle::Heading].size, size::DETAIL);
        assert_eq!(s.text_styles[&egui::TextStyle::Small].size, size::META);
    }
    #[test] fn apply_sets_paper_visuals_for_both_themes() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let light = ctx.style_of(egui::Theme::Light);
        let dark = ctx.style_of(egui::Theme::Dark);
        assert_eq!(light.visuals.panel_fill, Palette::LIGHT.paper);
        assert_eq!(light.visuals.override_text_color, Some(Palette::LIGHT.ink));
        assert_eq!(dark.visuals.panel_fill, Palette::DARK.paper);
        assert_eq!(dark.visuals.override_text_color, Some(Palette::DARK.ink));
        assert_eq!(dark.visuals.widgets.noninteractive.bg_fill, Palette::DARK.paper);
    }
    #[test] fn arabic_still_reaches_a_fallback_font() {
        // only meaningful where the OS has an Arabic font to borrow
        if crate::platform::fallback_fonts().is_empty() { return; }
        let ctx = egui::Context::default();
        apply(&ctx);
        crate::fonts::add_system_fallback(&ctx);
        let mut out = ctx.run_pass(Default::default(), |_| {}); // fonts take effect on the next frame
        out.textures_delta.clear();
        // Titles and file paths can be Arabic too.
        for family in [egui::FontFamily::Proportional, medium(), mono()] {
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&egui::FontId::new(13.0, family.clone()), "مرحبا")), "{family}");
        }
    }
}
