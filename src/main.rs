#![cfg_attr(not(test), windows_subsystem = "windows")]
mod activate;
mod archive;
mod bar;
mod ask;
mod blank;
mod bulk;
mod cards;
mod charmap;
// Built on every OS so its file logic is tested on Windows too; only used on macOS and Linux.
mod activate_unix;
mod added;
mod app;
mod collections;
mod compare;
mod default_view;
mod details;
mod disabled;
mod fold;
mod fonts;
mod fontbase_import;
mod my_collections;
mod news;
mod notice;
mod grid;
mod groups;
mod header;
mod keep;
mod platform;
mod reel;
mod reel_draw;
mod reel_motion;
mod samples;
mod scan;
mod sidebar;
mod sound;
mod store;
mod support;
mod thanks;
mod theme;
mod toast;
#[cfg(windows)]
mod tray;
mod update;
mod whats_new;
mod widgets;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;

/// Minimum frames before a `--screenshot` picture; it also waits for the fonts to finish loading.
const SHOT_FRAMES: u32 = 120;
/// Give up waiting for fonts after this many frames and take the picture anyway.
const SHOT_MAX_FRAMES: u32 = 1500;

struct Shot {
    path: PathBuf,
    requested: bool,
    image: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

struct Runner {
    app: app::FontApp,
    shot: Option<Shot>,
    /// Frames left before a `--hidden` start puts its window away.
    hide_in: u8,
    #[cfg(windows)]
    _tray: Option<tray_icon::TrayIcon>,
}

/// Side of egui's glyph picture. It takes the largest the graphics card allows (often 16384), and
/// a few hundred large sentences in the reel would then fill hundreds of megabytes.
const GLYPHS_SIDE: usize = 4096;

impl eframe::App for Runner {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        input.max_texture_side = input.max_texture_side.map(|side| side.min(GLYPHS_SIDE));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
        #[cfg(windows)]
        {
            let ctx = ui.ctx();
            if ctx.input(|i| i.viewport().close_requested()) && tray::close_hides() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                tray::hide();
            }
            if self.hide_in > 0 {
                self.hide_in -= 1;
                ctx.request_repaint();
                if self.hide_in == 0 {
                    tray::hide();
                }
            }
        }
        let Some(shot) = &mut self.shot else { return };
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        let ready = self.app.frames >= SHOT_FRAMES && (self.app.settled() || self.app.frames >= SHOT_MAX_FRAMES);
        if ready && !shot.requested {
            shot.requested = true;
            let slot = shot.image.clone();
            ctx.request_screenshot(move |img| *slot.lock().unwrap() = Some(img));
        }
        if let Some(img) = shot.image.lock().unwrap().take() {
            if let Err(e) = save_png(&img, &shot.path) {
                eprintln!("screenshot failed: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn save_png(img: &egui::ColorImage, path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let [w, h] = img.size;
    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    let buf = image::RgbaImage::from_raw(w as u32, h as u32, bytes).ok_or("bad image size")?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    buf.save(path)?;
    Ok(())
}

/// The installer's uninstaller sits beside an installed copy.
#[cfg(windows)]
fn is_installed(exe: &std::path::Path) -> bool {
    exe.with_file_name("unins000.exe").is_file()
}

#[cfg(windows)]
fn set_app_id() {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    // SAFETY: passing a valid NUL-terminated UTF-16 string for the AppUserModelID.
    let app_id: Vec<u16> = "mohseenjamall.FontCraft".encode_utf16().chain(Some(0)).collect();
    // A portable copy has no shortcut carrying this ID, so pinning it gave a blank, dead icon.
    if !std::env::current_exe().is_ok_and(|exe| is_installed(&exe)) {
        return;
    }
    let hr = unsafe { SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr()) };
    if hr < 0 {
        eprintln!("SetCurrentProcessExplicitAppUserModelID failed: HRESULT = 0x{hr:08X}");
    }
}

fn main() -> eframe::Result {
    #[cfg(windows)]
    set_app_id();

    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let shot_path = arg("--screenshot").map(PathBuf::from);
    // Opens one family at start, list filtered to it (used with --screenshot to check its panel and row).
    let select = arg("--select");
    // Starts with this preview text (used with --screenshot to check how a sample draws).
    let text = arg("--text");
    // Starts with one collection chosen (turnedon, arabic, english, variable, weights, or one of your own), for screenshots.
    let collection = arg("--collection");
    // Starts in this view: grid, list or reel (used with --screenshot).
    let view = arg("--view");
    // Forces "light" or "dark" for screenshots; without it the system decides.
    let theme = arg("--theme").and_then(|v| match v.as_str() {
        "light" => Some(egui::Theme::Light),
        "dark" => Some(egui::Theme::Dark),
        _ => None,
    });

    // Shows the current version's "What's new" banner, for screenshots.
    let whats_new = args.iter().any(|a| a == "--whats-new");

    // Start by the clock only (used by "Start with Windows").
    let hidden = args.iter().any(|a| a == "--hidden");
    // One running copy; screenshot checks are left alone.
    #[cfg(windows)]
    let instance = match &shot_path {
        Some(_) => None,
        None => match tray::claim() {
            Some(instance) => Some(instance),
            None => return Ok(()),
        },
    };

    // Opens the support window, for screenshots.
    let support = args.iter().any(|a| a == "--support");

    // Window size for screenshots, e.g. `--size 720x480` (checks the narrow layout).
    let size = arg("--size")
        .and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?])))
        .unwrap_or([1280.0, 800.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FontCraft")
        .with_inner_size(size)
        .with_min_inner_size([720.0, 480.0])
        .with_icon(std::sync::Arc::new(support::app_icon()));
    if shot_path.is_some() {
        // Don't steal focus from the person while a check runs.
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions { viewport, run_and_return: true, ..Default::default() };
    eframe::run_native(
        "FontCraft",
        options,
        Box::new(move |cc| {
            let checking = shot_path.is_some();
            let shot = shot_path.map(|path| Shot { path, requested: false, image: Default::default() });
            if let Some(theme) = theme {
                cc.egui_ctx.set_theme(theme);
            }
            let mut app = app::FontApp::new(&cc.egui_ctx);
            // Checks stay offline unless a test names the latest version itself.
            if !checking || std::env::var_os("FONTCRAFT_LATEST").is_some() {
                app.check_updates(&cc.egui_ctx);
            }
            if whats_new {
                app.show_whats_new();
            }
            if support {
                app.open_support(&cc.egui_ctx);
            }
            if let Some(text) = text {
                app.set_text(text);
            }
            if let Some(view) = &view {
                app.set_view(grid::View::parse(view));
            }
            if let Some(name) = &collection {
                match collections::Collection::parse(name) {
                    Some(collections::Collection::TurnedOn) => app.set_collection(Some(collections::Collection::TurnedOn)),
                    chip @ Some(_) => app.chip = chip,
                    // Not a built-in one: one of the person's own, by name.
                    None => app.set_my(app.mine.groups.iter().position(|g| &g.name == name)),
                }
            }
            if let Some(name) = select {
                app.open_family(name);
            }
            #[cfg(windows)]
            let tray = instance.and_then(|instance| {
                tray::install(cc, instance, support::app_icon(), hidden)
                    .map_err(|e| eprintln!("no icon by the clock: {e}"))
                    .ok()
            });
            Ok(Box::new(Runner {
                app,
                shot,
                #[cfg(windows)]
                hide_in: if hidden && tray.is_some() { 2 } else { 0 },
                #[cfg(not(windows))]
                hide_in: 0,
                #[cfg(windows)]
                _tray: tray,
            }))
        }),
    )
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn only_a_copy_beside_its_uninstaller_counts_as_installed() {
        let dir = std::env::temp_dir().join(format!("fontcraft-installed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("fontcraft.exe");
        assert!(!super::is_installed(&exe));
        std::fs::write(dir.join("unins000.exe"), b"").unwrap();
        assert!(super::is_installed(&exe));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
