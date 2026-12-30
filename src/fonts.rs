//! Loads font files into egui on demand, off the UI thread, so only the fonts on screen cost memory.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, FontData, FontFamily, FontInsert, InsertFontFamily, epaint::text::{FontPriority, FontProvider}};

use crate::scan::Face;

/// The loaded fonts, which egui asks for by family the first time a family is drawn. Adding fonts
/// with `add_font` instead makes egui start over: every glyph on screen is drawn again for each
/// font that arrives, which stutters while scrolling.
#[derive(Default)]
struct Shelf(Mutex<HashMap<String, FontInsert>>);

impl FontProvider for Shelf {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let FontFamily::Name(name) = family else { return Vec::new() };
        let fonts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        fonts.get(&**name).cloned().into_iter().collect()
    }
}

pub struct FontLoader {
    requests: Sender<(String, PathBuf, u32)>,
    loaded: Receiver<FontInsert>,
    requested: HashSet<String>,
    shelf: Arc<Shelf>,
    /// Whether egui knows the shelf.
    installed: bool,
    ready: HashSet<String>,
}

impl FontLoader {
    pub fn new() -> Self {
        let (requests, req_rx) = channel::<(String, PathBuf, u32)>();
        let (done_tx, loaded) = channel();
        std::thread::spawn(move || {
            // .ttc files hold several faces: read each file once.
            let mut files: HashMap<PathBuf, egui::epaint::text::Blob> = HashMap::new();
            for (key, path, index) in req_rx {
                let blob = match files.get(&path) {
                    Some(b) => b.clone(),
                    None => match std::fs::read(&path) {
                        Ok(bytes) => {
                            let b: egui::epaint::text::Blob = Arc::new(bytes);
                            files.insert(path.clone(), b.clone());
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
        Self { requests, loaded, requested: HashSet::new(), shelf: Arc::default(), installed: false, ready: HashSet::new() }
    }

    /// Call once at the start of every frame.
    pub fn pump(&mut self, ctx: &egui::Context) {
        if !self.installed {
            ctx.add_font_provider(self.shelf.clone());
            self.installed = true;
        }
        for insert in self.loaded.try_iter() {
            self.ready.insert(insert.name.clone());
            self.shelf.0.lock().unwrap_or_else(PoisonError::into_inner).insert(insert.name.clone(), insert);
        }
        if self.waiting() {
            ctx.request_repaint();
        }
    }

    /// The egui family for this face, or None while it is still loading (and asks for it).
    pub fn family(&mut self, face: &Face) -> Option<FontFamily> {
        let key = face.key();
        if self.ready.contains(&key) {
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

/// egui's built-in fonts have no Arabic or Hebrew; borrow them from the OS for any text that needs them.
pub fn add_system_fallback(ctx: &egui::Context) {
    for path in crate::platform::fallback_fonts() {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let family = InsertFontFamily { family: FontFamily::Proportional, priority: FontPriority::Lowest };
        ctx.add_font(FontInsert::new(&name, FontData::from_blob(Arc::new(bytes), 0), vec![family]));
    }
}
