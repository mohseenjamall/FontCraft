//! Loads font files into egui on demand, off the UI thread, so only the fonts on screen cost memory.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, FontData, FontFamily, FontInsert, InsertFontFamily, epaint::text::{FontPriority, FontProvider}};

use crate::scan::Face;

/// The loaded fonts, which egui asks for by family the first time a family is drawn. Adding fonts
/// with `add_font` instead makes egui start over: every glyph on screen is drawn again for each
/// font that arrives, which stutters while scrolling.
#[derive(Default)]
struct Shelf(Mutex<HashMap<String, FontInsert>>);

impl Shelf {
    fn fonts(&self) -> MutexGuard<'_, HashMap<String, FontInsert>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl FontProvider for Shelf {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let FontFamily::Name(name) = family else { return Vec::new() };
        self.fonts().get(&**name).cloned().into_iter().collect()
    }
}

/// Fonts off screen may hold this many bytes before some are let go.
const SPARE: usize = 16 << 20;
/// Letting go makes egui draw every glyph on screen again, so it waits for a still moment, up to
/// this many bytes.
const SPARE_MOVING: usize = 2 * SPARE;

/// A picture of glyphs bigger than this is drawn afresh once the movement that filled it stops.
const GLYPHS: usize = 16 << 20;

type Blob = egui::epaint::text::Blob;

pub struct FontLoader {
    requests: Sender<(String, PathBuf, u32)>,
    loaded: Receiver<FontInsert>,
    requested: HashSet<String>,
    shelf: Arc<Shelf>,
    /// Whether egui knows the shelf.
    installed: bool,
    /// Loaded fonts: size in bytes and the last frame that drew them.
    ready: HashMap<String, (usize, u64)>,
    frame: u64,
    /// Something on screen is moving; `pump` clears it, the view that moves sets it each frame.
    pub moving: bool,
    /// `moving` as it was a frame earlier.
    moved: bool,
}

impl FontLoader {
    pub fn new() -> Self {
        let (requests, req_rx) = channel::<(String, PathBuf, u32)>();
        let (done_tx, loaded) = channel();
        std::thread::spawn(move || {
            // .ttc files hold several faces: they share one copy for as long as any is in use.
            let mut files: HashMap<PathBuf, Weak<dyn AsRef<[u8]> + Send + Sync>> = HashMap::new();
            for (key, path, index) in req_rx {
                let blob = match files.get(&path).and_then(Weak::upgrade) {
                    Some(b) => b,
                    None => match std::fs::read(&path) {
                        Ok(bytes) => {
                            let b: Blob = Arc::new(bytes);
                            files.insert(path, Arc::downgrade(&b));
                            b
                        }
                        Err(_) => continue, // file vanished: the row keeps its placeholder
                    },
                };
                let family = InsertFontFamily { family: FontFamily::Name(key.as_str().into()), priority: FontPriority::Highest };
                let insert = FontInsert::new(&key, FontData::from_blob(blob, index), vec![family]);
                if done_tx.send(insert).is_err() {
                    return;
                }
            }
        });
        Self {
            requests,
            loaded,
            requested: HashSet::new(),
            shelf: Arc::default(),
            installed: false,
            ready: HashMap::new(),
            frame: 0,
            moving: false,
            moved: false,
        }
    }

    /// Call once at the start of every frame.
    pub fn pump(&mut self, ctx: &egui::Context) {
        if !self.installed {
            ctx.add_font_provider(self.shelf.clone());
            self.installed = true;
        }
        for insert in self.loaded.try_iter() {
            self.ready.insert(insert.name.clone(), (insert.data.bytes().len(), self.frame));
            self.shelf.fonts().insert(insert.name.clone(), insert);
        }
        let gone = spare(&self.ready, self.frame, if self.moving { SPARE_MOVING } else { SPARE });
        for key in &gone {
            self.shelf.fonts().remove(key);
            self.ready.remove(key);
            self.requested.remove(key);
        }
        let stopped = self.moved && !self.moving;
        let glyphs = || ctx.fonts(|f| f.font_image_size().iter().product::<usize>() * size_of::<egui::Color32>());
        if !gone.is_empty() || (stopped && glyphs() > GLYPHS) {
            // egui forgets its own copies only when it starts over.
            ctx.set_font_providers(vec![self.shelf.clone()]);
        }
        if self.moving {
            // One more frame after the last moving one, to tidy up.
            ctx.request_repaint();
        }
        self.moved = self.moving;
        self.frame += 1;
        self.moving = false;
        if self.waiting() {
            ctx.request_repaint();
        }
    }

    /// The egui family for this face, or None while it is still loading (and asks for it).
    pub fn family(&mut self, face: &Face) -> Option<FontFamily> {
        let key = face.key();
        if let Some((_, used)) = self.ready.get_mut(&key) {
            *used = self.frame;
            return Some(FontFamily::Name(key.into()));
        }
        if self.requested.insert(key.clone()) {
            let _ = self.requests.send((key, face.path.clone(), face.index));
        }
        None
    }

    pub fn waiting(&self) -> bool {
        self.requested.len() > self.ready.len()
    }
}

/// The fonts to let go once those not drawn in frame `last` hold more than `limit` bytes: the
/// longest unused first, until half the limit is left, so it does not happen again right away.
fn spare(ready: &HashMap<String, (usize, u64)>, last: u64, limit: usize) -> Vec<String> {
    let mut idle: Vec<(&String, usize, u64)> = ready.iter().filter(|(_, f)| f.1 < last).map(|(k, f)| (k, f.0, f.1)).collect();
    let mut held: usize = idle.iter().map(|f| f.1).sum();
    if held <= limit {
        return Vec::new();
    }
    idle.sort_by_key(|f| f.2);
    let mut gone = Vec::new();
    for (key, size, _) in idle {
        if held <= limit / 2 {
            break;
        }
        held -= size;
        gone.push(key.clone());
    }
    gone
}

/// egui's built-in fonts have no Arabic or Hebrew; borrow them from the OS for any text that needs them,
/// whichever weight of the interface it is set in.
pub fn add_system_fallback(ctx: &egui::Context) {
    for path in crate::platform::fallback_fonts() {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let families = [FontFamily::Proportional, crate::theme::medium(), crate::theme::mono()]
            .map(|family| InsertFontFamily { family, priority: FontPriority::Lowest });
        ctx.add_font(FontInsert::new(&name, FontData::from_blob(Arc::new(bytes), 0), families.to_vec()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(fonts: &[(&str, usize, u64)]) -> HashMap<String, (usize, u64)> {
        fonts.iter().map(|(k, size, used)| ((*k).to_owned(), (*size, *used))).collect()
    }

    #[test]
    fn the_longest_unused_fonts_go_first_and_only_past_the_limit() {
        let fonts = ready(&[("old", 40, 1), ("older", 40, 0), ("new", 40, 8), ("shown", 500, 9)]);
        assert!(spare(&fonts, 9, 120).is_empty(), "at the limit nothing goes, whatever is on screen");
        assert_eq!(spare(&fonts, 9, 100), ["older", "old"]);
    }

    #[test]
    fn fonts_on_screen_stay_however_big_they_are() {
        let fonts = ready(&[("a", 900, 5), ("b", 900, 5)]);
        assert!(spare(&fonts, 5, 100).is_empty());
    }

    #[test]
    fn a_font_let_go_loads_again_when_it_is_needed() {
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/Archivo-Regular.ttf"));
        let face = |source: usize| Face {
            path: path.clone(),
            index: 0,
            family: "Archivo".into(),
            style: "Regular".into(),
            weight: 400,
            italic: false,
            script: 0,
            scripts: 1,
            variable: false,
            wght: None,
            source,
        };
        let ctx = egui::Context::default();
        let mut loader = FontLoader::new();
        let draw = |loader: &mut FontLoader, show: bool| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                loader.pump(ui.ctx());
                if show && let Some(family) = loader.family(&face(0)) {
                    ui.label(egui::RichText::new("Again").family(family));
                }
            });
            out.textures_delta.clear();
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        let key = face(0).key();
        let wait = |loader: &mut FontLoader| (0..500).any(|_| { draw(loader, true); loader.ready.contains_key(&key) });
        assert!(wait(&mut loader));
        // Pretend it is huge, then look away from it.
        loader.ready.get_mut(&key).unwrap().0 = SPARE_MOVING + 1;
        for _ in 0..3 {
            draw(&mut loader, false);
        }
        assert!(loader.ready.is_empty() && loader.shelf.fonts().is_empty() && !loader.waiting());
        assert!(wait(&mut loader), "asked for again, it comes back");
        draw(&mut loader, true);
    }
}
