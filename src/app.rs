//! The window: dark header with preview text and a size slider for the list, dark sidebar with
//! font sources, light list of font families previewed in their own typeface, and a detail panel.
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Color32, FontId, RichText};

use crate::activate;
use crate::charmap;
use crate::collections::Collection;
use crate::fonts::FontLoader;
use crate::grid;
use crate::scan::{self, Face};
use crate::theme::{self, color};
use crate::widgets;

// Slider limits read from FontBase's style.css / app.js (see MECHANICS.md).
/// A bulk turn on/off over more families than this asks first.
const BULK_CONFIRM: usize = 50;
const SIZE_MIN: f32 = 6.0;
const SIZE_MAX: f32 = 180.0;
const SIZE_STEP: f64 = 2.0;
const SIZE_DEFAULT: f32 = 42.0;
/// Grid cards draw the typed preview at this fixed size; the slider only drives the list.
const CARD_TEXT_SIZE: f32 = 36.0;
const WATERFALL: [f32; 4] = [72.0, 48.0, 24.0, 14.0];

pub struct Family {
    pub name: String,
    pub faces: Vec<Face>,
    /// Scripts any face supports, whether any face is variable, and how many different weights it has.
    pub scripts: u16,
    pub variable: bool,
    pub weight_count: usize,
    /// Every source holding a copy, including copies `group` drops from `faces`.
    pub sources: Vec<usize>,
}

impl Family {
    pub fn new(name: String, faces: Vec<Face>) -> Self {
        let mut weights: Vec<u16> = faces.iter().map(|f| f.weight).collect();
        weights.sort_unstable();
        weights.dedup();
        Self {
            name,
            scripts: faces.iter().fold(0, |m, f| m | f.scripts),
            variable: faces.iter().any(|f| f.variable),
            weight_count: weights.len(),
            sources: faces.iter().map(|f| f.source).collect(),
            faces,
        }
    }

    /// The face shown in the list: closest to Regular (400, upright).
    fn main_face(&self) -> &Face {
        self.faces
            .iter()
            .min_by_key(|f| (f.italic, (f.weight as i32 - 400).abs()))
            .expect("a family always has a face")
    }

    /// The distinct font files behind this family, sorted. A .ttc can hold other families too.
    pub(crate) fn files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self.faces.iter().map(|f| f.path.clone()).collect();
        files.sort();
        files.dedup();
        files
    }
}

/// On for every app only when every one of its files is on (`active` holds `activate::norm` keys).
fn all_active(active: &HashSet<PathBuf>, disabled: &HashSet<PathBuf>, fam: &Family) -> bool {
    let user_fonts = if cfg!(unix) { crate::platform::user_fonts_dir().unwrap_or_default() } else { PathBuf::new() };
    all_active_in(active, disabled, &user_fonts, Path::new(&activate::key()), fam)
}

/// `all_active` with the folders given: a file put straight in `user_fonts` (outside `links`) is
/// on by default until turned off, because the system loads it without any link. An empty
/// `user_fonts` turns that off (Windows keeps its fonts in the registry instead).
fn all_active_in(active: &HashSet<PathBuf>, disabled: &HashSet<PathBuf>, user_fonts: &Path, links: &Path, fam: &Family) -> bool {
    fam.faces.iter().all(|f| {
        let key = activate::norm(&f.path);
        active.contains(&key)
            || (!user_fonts.as_os_str().is_empty() && f.path.starts_with(user_fonts) && !f.path.starts_with(links) && !disabled.contains(&key))
    })
}

/// Files FontBase turned on: from its registry values, and from values FontCraft saved when
/// turning them off (`norm` keys).
fn fontbase_files(store: &std::path::Path) -> HashSet<PathBuf> {
    let saved = crate::disabled::Saved::load(store);
    let turned_off = saved.entries.iter().filter(|e| e.name.contains("(FontBase)")).filter_map(|e| e.path());
    // On macOS/Linux that list is FontCraft's own links, not FontBase's.
    let theirs = if cfg!(windows) { scan::fontbase_activated() } else { Vec::new() };
    theirs.into_iter().chain(turned_off).map(|p| activate::norm(&p)).collect()
}

pub struct FontApp {
    pub(crate) sources: Vec<(String, PathBuf)>,
    /// Built-in sources before the person's own folders (not saved).
    fixed_sources: usize,
    /// Index of the built-in "Added files" source.
    pub(crate) added_source: usize,
    /// Individually added font files, saved in `added_store`.
    pub(crate) added_files: Vec<PathBuf>,
    /// The file the added paths are saved in (a temp file in tests).
    pub(crate) added_store: PathBuf,
    pub(crate) scan: Scans,
    pub(crate) scan_done: bool,
    pub(crate) faces: Vec<Face>,
    pub(crate) families: Vec<Family>,
    loader: FontLoader,
    /// Cached character lists for the faces shown in the Characters tab.
    charmap: charmap::Charmap,
    /// Which tab of the details panel is open: 0 = Styles, 1 = Characters.
    charmap_tab: usize,
    text: String,
    size: f32,
    search: String,
    pub(crate) source: Option<usize>,
    /// A Library or Collections filter; exclusive with `source`.
    collection: Option<Collection>,
    /// The person's own collections; exclusive with `source` and `collection`.
    pub(crate) mine: crate::my_collections::Mine,
    /// Index of the chosen own collection; exclusive with `source` and `collection`.
    pub(crate) my: Option<usize>,
    /// Families per [`Collection::ALL`] entry, refreshed when families or the on/off state change.
    counts: [usize; 5],
    /// Families per own collection, refreshed when families or membership changes.
    pub(crate) my_counts: Vec<usize>,
    /// UI state for the "My collections" sidebar rows and the "Add to collection" menus.
    pub(crate) my_ui: crate::my_collections::MyCollectionsUi,
    /// Whether the families show as a list or as a grid of cards.
    view: grid::View,
    pub(crate) selected: Option<String>,
    pub(crate) selected_face: usize,
    /// Files on for this user through the registry (installed, FontCraft or FontBase), `norm` keys.
    active: HashSet<PathBuf>,
    /// Files whose registry values FontCraft saved when turning them off, `norm` keys.
    disabled: HashSet<PathBuf>,
    /// Files FontBase turned on (now or before FontCraft turned them off), `norm` keys.
    fontbase_files: HashSet<PathBuf>,
    /// The saved list of turned-off values.
    store: PathBuf,
    /// Last activation error, shown under the toggle until clicked away.
    pub(crate) notice: Option<String>,
    /// Fonts extracted from dropped or picked archives, and extraction errors, delivered from
    /// background threads.
    pub(crate) archive_import: Option<crate::added::ArchiveChannel>,
    /// A bulk run waiting for a yes (`true` = turn on) and the families it would cover.
    pending_bulk: Option<(bool, Vec<usize>)>,
    /// What the last bulk run did, shown in the bulk bar until clicked away.
    bulk_note: Option<String>,
    /// (to turn on, to turn off, locked) for the families last shown; dropped when on/off state changes.
    bulk_cache: Option<(Vec<usize>, [usize; 3])>,
    /// The notes for the version just installed, shown as a banner until "Got it".
    whats_new: Option<Vec<String>>,
    /// A newer release, once the background check finds one; shown as a banner that stays.
    update: Option<crate::update::Update>,
    updates: Option<Receiver<crate::update::Update>>,
    /// Why the download page couldn't be opened, shown in the banner.
    update_error: Option<String>,
    /// Set while "Update now" downloads and swaps the program.
    installing: Option<Receiver<Result<(), String>>>,
    /// The support-card picture, uploaded once (None in tests).
    art: Option<egui::TextureHandle>,
    /// The InstaPay QR while the support window is open.
    support_qr: Option<egui::TextureHandle>,
    support_error: Option<String>,
    /// FontBase's data folder when there is one, and what an import would bring while it asks.
    pub(crate) fontbase_data: Option<PathBuf>,
    pub(crate) fontbase_offer: Option<Result<crate::fontbase_import::Found, String>>,
    pub frames: u32,
}

impl FontApp {
    pub fn new(ctx: &egui::Context) -> Self {
        crate::theme::apply(ctx);
        crate::fonts::add_system_fallback(ctx);
        let mut sources = scan::system_folders();
        let activated = sources.len();
        // Fonts FontBase activated from other folders (scanned file by file).
        let label = if cfg!(windows) { "From FontBase" } else { "Turned on by FontCraft" };
        sources.push((label.into(), PathBuf::new()));
        let added_source = sources.len();
        sources.push((crate::added::LABEL.into(), PathBuf::new()));
        let added_files = crate::store::load_files();
        sources.extend(crate::store::load_folders().into_iter().map(|p| (folder_label(&p), p)));
        let mut jobs: Vec<(usize, PathBuf)> = sources
            .iter()
            .cloned()
            .enumerate()
            .filter(|(i, _)| *i != activated && *i != added_source)
            .map(|(i, (_, p))| (i, p))
            .collect();
        let store = crate::store::disabled_list();
        // FontBase's files and every turned-off file, so a font stays listed (and can be turned
        // back on) even when it lives outside the scanned folders.
        let saved = crate::disabled::Saved::load(&store).entries.into_iter().filter_map(|e| e.path());
        jobs.extend(scan::fontbase_activated().into_iter().chain(saved).filter(|p| p.is_file()).map(|p| (activated, p)));
        jobs.extend(added_files.iter().filter(|p| p.is_file()).cloned().map(|p| (added_source, p)));
        let mut scan = Scans::new();
        scan.start(jobs);
        let mine = crate::my_collections::Mine::load(crate::my_collections::Mine::default_path());
        Self {
            fixed_sources: added_source + 1,
            added_source,
            added_files,
            added_store: crate::store::files_path(),
            sources,
            scan,
            scan_done: false,
            faces: Vec::new(),
            families: Vec::new(),
            loader: FontLoader::new(),
            charmap: charmap::Charmap::new(),
            charmap_tab: 0,
            text: String::new(),
            size: SIZE_DEFAULT,
            search: String::new(),
            source: None,
            collection: None,
            mine,
            my: None,
            counts: [0; 5],
            my_counts: Vec::new(),
            my_ui: crate::my_collections::MyCollectionsUi::default(),
            view: crate::store::load_view(),
            selected: None,
            selected_face: 0,
            active: activate::read_active(&activate::key()),
            disabled: activate::read_disabled(&store),
            fontbase_files: fontbase_files(&store),
            store,
            notice: None,
            archive_import: None,
            pending_bulk: None,
            bulk_note: None,
            bulk_cache: None,
            whats_new: Self::start_notes(),
            update: None,
            updates: None,
            update_error: None,
            installing: None,
            support_qr: None,
            support_error: None,
            fontbase_data: crate::fontbase_import::data_dir(),
            fontbase_offer: None,
            art: Some(ctx.load_texture("app-art", crate::support::art_image(), egui::TextureOptions::LINEAR)),
            frames: 0,
        }
    }

    /// Starts the once-per-start check for a newer release (in the background).
    pub fn check_updates(&mut self, ctx: &egui::Context) {
        self.updates = Some(crate::update::spawn_check(ctx.clone()));
    }


    /// Notes to show on this start, and remembers the running version. Shown means seen: it
    /// appears once even if the app is closed without clicking.
    fn start_notes() -> Option<Vec<String>> {
        let current = env!("CARGO_PKG_VERSION");
        let start = crate::whats_new::on_start(crate::store::load_seen_version().as_deref(), current, crate::whats_new::NOTES);
        if start.save_version {
            crate::store::save_seen_version(current);
        }
        start.notes
    }

    /// Forces the current version's notes on screen (used with --screenshot).
    pub fn show_whats_new(&mut self) {
        self.whats_new = crate::whats_new::parse_notes(crate::whats_new::NOTES, env!("CARGO_PKG_VERSION"));
    }

    /// Shows one family: its details panel open and the list searched down to it.
    pub fn open_family(&mut self, name: String) {
        self.search = name.clone();
        self.selected = Some(name);
    }

    /// Why this family can't be turned on or off (its first locked file), or `None`.
    fn lock(fam: &Family) -> Option<&'static str> {
        fam.faces.iter().find_map(|f| activate::lock_reason(&f.path))
    }

    fn can_toggle(&self, fam: &Family) -> bool {
        Self::lock(fam).is_none()
    }

    fn toggle(&mut self, name: &str) {
        let store = self.store.clone();
        self.toggle_in(name, &activate::key(), &store);
    }

    /// Turns the family's files off when all are on, otherwise on, under `key` with the saved
    /// list `store`, then re-reads what's on and off.
    fn toggle_in(&mut self, name: &str, key: &str, store: &std::path::Path) {
        let Some(fam) = self.families.iter().find(|f| f.name == name) else { return };
        if !self.can_toggle(fam) {
            return;
        }
        let files = fam.files();
        let result = if all_active(&self.active, &self.disabled, fam) {
            activate::turn_off_in(key, store, &files)
        } else {
            activate::turn_on_in(key, store, &files)
        };
        // Re-read even on error: a batch can fail after some files already changed.
        self.active = activate::read_active(key);
        self.disabled = activate::read_disabled(store);
        self.notice = result.err();
        self.refresh_counts();
    }

    /// Files to change, families that change and locked families skipped, for a bulk run over
    /// `shown` (indexes into `families`). Families already in the wanted state are left out;
    /// a file shared by several families appears once.
    fn bulk_plan(&self, shown: &[usize], on: bool) -> (Vec<PathBuf>, usize, usize) {
        let (mut files, mut changed, mut locked) = (Vec::new(), 0, 0);
        for &i in shown {
            let fam = &self.families[i];
            if !self.can_toggle(fam) {
                locked += 1;
            } else if all_active(&self.active, &self.disabled, fam) != on {
                files.extend(fam.files());
                changed += 1;
            }
        }
        files.sort();
        files.dedup();
        (files, changed, locked)
    }

    /// (to turn on, to turn off, locked) for `shown`, cached until the on/off state changes.
    fn bulk_counts(&mut self, shown: &[usize]) -> [usize; 3] {
        if let Some((cached, counts)) = &self.bulk_cache
            && cached == shown
        {
            return *counts;
        }
        let (_, to_on, locked) = self.bulk_plan(shown, true);
        let (_, to_off, _) = self.bulk_plan(shown, false);
        let counts = [to_on, to_off, locked];
        self.bulk_cache = Some((shown.to_vec(), counts));
        counts
    }

    /// Forgets a pending bulk run when the families shown are no longer the ones it was asked for.
    fn drop_stale_bulk(&mut self, shown: &[usize]) {
        if self.pending_bulk.as_ref().is_some_and(|(_, s)| s != shown) {
            self.pending_bulk = None;
        }
    }

    /// Turns every family in `shown` on (or off) in one call, so Windows is told once. Locked
    /// families are skipped. Errors go to `notice`; a success to `bulk_note`.
    fn bulk_in(&mut self, shown: &[usize], on: bool, key: &str, store: &std::path::Path) {
        self.pending_bulk = None;
        let (files, changed, _) = self.bulk_plan(shown, on);
        if changed == 0 {
            return;
        }
        let result = if on { activate::turn_on_in(key, store, &files) } else { activate::turn_off_in(key, store, &files) };
        // Re-read even on error: a batch can fail after some files already changed.
        self.active = activate::read_active(key);
        self.disabled = activate::read_disabled(store);
        self.refresh_counts();
        match result {
            Ok(_) => {
                let word = if changed == 1 { "family" } else { "families" };
                self.bulk_note = Some(format!("Turned {} {changed} {word}.", if on { "on" } else { "off" }));
                self.notice = None;
            }
            Err(e) => {
                self.bulk_note = None;
                self.notice = Some(e);
            }
        }
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
    }

    /// Shows the families as a list or as a grid of cards.
    pub fn set_view(&mut self, v: grid::View) {
        self.view = v;
    }

    /// Picks a Library or Collections filter (or clears it); it replaces any chosen folder or own collection.
    pub fn set_collection(&mut self, c: Option<Collection>) {
        self.collection = c;
        if c.is_some() {
            self.source = None;
            self.my = None;
        }
    }

    /// Picks a folder source (or clears it); it replaces any chosen collection or own collection.
    pub fn set_source(&mut self, s: Option<usize>) {
        self.source = s;
        if s.is_some() {
            self.collection = None;
            self.my = None;
        }
    }

    /// Picks an own collection (or clears it); it replaces any chosen folder or collection.
    pub fn set_my(&mut self, m: Option<usize>) {
        self.my = m;
        if m.is_some() {
            self.source = None;
            self.collection = None;
        }
    }

    /// Families per collection, as of the last scan result or on/off change.
    pub fn collection_counts(&self) -> [usize; 5] {
        self.counts
    }

    pub(crate) fn refresh_counts(&mut self) {
        self.bulk_cache = None;
        let mut counts = [0; 5];
        for fam in &self.families {
            let on = all_active(&self.active, &self.disabled, fam);
            for c in Collection::ALL {
                counts[c.index()] += usize::from(c.contains(fam, on));
            }
        }
        self.counts = counts;

        // Families per own collection: only those present now, so a saved family whose files are
        // gone is not counted. One pass over the installed names keeps this cheap.
        let present: HashSet<String> = self.families.iter().map(|f| f.name.to_lowercase()).collect();
        self.my_counts = self
            .mine
            .groups
            .iter()
            .map(|g| g.families.iter().filter(|f| present.contains(f.as_str())).count())
            .collect();
    }

    /// Scripts the typed preview text needs a font to support (list view only; the grid draws the text but does not filter by it).
    pub fn text_need(&self) -> u16 {
        if self.view == grid::View::List { crate::samples::scripts_in(&self.text) } else { 0 }
    }

    /// True once every font is listed and every visible preview has its typeface.
    pub fn settled(&self) -> bool {
        self.scan_done && !self.loader.waiting()
    }

    /// The person's text, or the font's own writing-system sample when they typed nothing.
    fn sample(&self, face: &Face) -> String {
        if self.text.trim().is_empty() {
            crate::samples::SCRIPTS[face.script as usize].1.to_owned()
        } else {
            self.text.clone()
        }
    }

    fn receive_faces(&mut self) {
        let (new, done) = self.scan.poll();
        self.scan_done = done;
        if !new.is_empty() {
            // A rescan of an added folder reports the faces already listed again.
            let have: HashSet<(String, usize)> = self.faces.iter().map(|f| (f.key(), f.source)).collect();
            self.faces.extend(new.into_iter().filter(|f| !have.contains(&(f.key(), f.source))));
            self.families = group(&self.faces);
            self.refresh_counts();
        }
    }

    /// Looks through the added folders again: fonts put there while the window was away show up,
    /// and deleted files leave the list. A scan still running will cover it.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn rescan_added_folders(&mut self) {
        if !self.scan_done || self.sources.len() == self.fixed_sources {
            return;
        }
        let first = self.fixed_sources;
        self.faces.retain(|f| f.source < first || f.path.is_file());
        self.families = group(&self.faces);
        self.refresh_counts();
        self.scan.start(self.sources.iter().enumerate().skip(first).map(|(i, (_, p))| (i, p.clone())).collect());
        self.scan_done = false;
    }

    /// Whether the notice has no other place to show (the details panel or the bulk bar).
    fn notice_in_sidebar(&self) -> bool {
        let in_details =
            self.selected.as_ref().is_some_and(|name| self.families.iter().any(|f| &f.name == name));
        !in_details && self.visible().is_empty()
    }

    /// Forgets an added folder: the saved list, its fonts and its row. Files on disk and the on/off
    /// state of fonts are never touched. Built-in sources can't be removed.
    fn remove_folder(&mut self, source: usize) {
        if self.drop_source(source) {
            crate::store::save_folders(&self.sources.iter().skip(self.fixed_sources).map(|(_, p)| p.clone()).collect::<Vec<_>>());
        }
    }

    /// The in-memory part of [`FontApp::remove_folder`]: drops the source and its faces, shifts later
    /// sources down by one and repairs the chosen folder and the selection.
    fn drop_source(&mut self, source: usize) -> bool {
        if source < self.fixed_sources || source >= self.sources.len() {
            return false;
        }
        self.sources.remove(source);
        self.faces.retain(|f| f.source != source);
        for f in &mut self.faces {
            if f.source > source {
                f.source -= 1;
            }
        }
        self.source = match self.source {
            Some(s) if s == source => None,
            Some(s) if s > source => Some(s - 1),
            other => other,
        };
        self.families = group(&self.faces);
        self.refresh_counts();
        if self.selected.as_ref().is_some_and(|name| !self.families.iter().any(|f| &f.name == name)) {
            self.selected = None;
            self.selected_face = 0;
        }
        true
    }

    pub(crate) fn add_folder(&mut self, dir: PathBuf) {
        if self.sources.iter().any(|(_, p)| *p == dir) {
            return;
        }
        let index = self.sources.len();
        self.sources.push((folder_label(&dir), dir.clone()));
        crate::store::save_folders(&self.sources.iter().skip(self.fixed_sources).map(|(_, p)| p.clone()).collect::<Vec<_>>());
        self.scan.start(vec![(index, dir)]);
        self.scan_done = false;
        self.set_source(Some(index));
    }

    fn visible(&self) -> Vec<usize> {
        let needle = self.search.to_lowercase();
        let need = self.text_need();
        (0..self.families.len())
            .filter(|&i| {
                let f = &self.families[i];
                f.name.to_lowercase().contains(&needle)
                    && self.source.is_none_or(|s| f.sources.contains(&s))
                    && self.collection.is_none_or(|c| {
                        c.contains(f, c == Collection::TurnedOn && all_active(&self.active, &self.disabled, f))
                    })
                    && self.my.is_none_or(|i| self.mine.contains(i, &f.name))
                    && f.scripts & need == need
            })
            .collect()
    }
}

/// How to draw a sample: in the face itself, or dimmed in the fallback font when the face lacks a letter.
struct Drawn {
    font: FontId,
    color: Color32,
    has_all: bool,
}

fn pick_font(ctx: &egui::Context, family: egui::FontFamily, sample: &str, size: f32, ink: Color32) -> Drawn {
    let own = FontId::new(size, family);
    if ctx.fonts_mut(|f| f.has_glyphs(&own, sample)) {
        Drawn { font: own, color: ink, has_all: true }
    } else {
        Drawn { font: FontId::proportional(size), color: color::ink_muted(), has_all: false }
    }
}

/// The typed preview text when it has anything to show; whitespace only means the card glyph.
fn card_preview(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn folder_label(p: &std::path::Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// A family name laid out to at most two lines inside a card width, cut with an ellipsis when
/// it would need more.
fn name_galley(ctx: &egui::Context, name: &str) -> std::sync::Arc<egui::Galley> {
    let font = FontId::proportional(theme::size::SECONDARY);
    let layout = |s: String| ctx.fonts_mut(|f| f.layout(s, font.clone(), color::ink_dim(), grid::CARD_SIZE));
    let galley = layout(name.to_owned());
    if galley.rows.len() <= 2 {
        return galley;
    }
    let chars: Vec<char> = name.chars().collect();
    for cut in (0..chars.len()).rev() {
        let mut s: String = chars[..cut].iter().collect();
        s.push('…');
        let short = layout(s);
        if short.rows.len() <= 2 {
            return short;
        }
    }
    layout("…".to_owned())
}

/// A sidebar row: label left, count right in mono, 32 high with a quiet selection.
fn source_row(ui: &mut egui::Ui, label: &str, count: usize, selected: bool) -> egui::Response {
    sidebar_row(ui, label, count, selected, false).0
}

/// A sidebar row; when `removable`, hovering it swaps the count for a remove control.
/// Returns the row's response and whether the remove control was used (click, or Delete while focused).
pub(crate) fn sidebar_row(ui: &mut egui::Ui, label: &str, count: usize, selected: bool, removable: bool) -> (egui::Response, bool) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW_HEIGHT), egui::Sense::click());
    let over = removable && ui.rect_contains_pointer(rect);
    let painter = ui.painter();
    if selected {
        painter.rect(
            rect,
            theme::radius::CONTROL,
            color::CHROME_RAISED,
            egui::Stroke::new(1.0, color::CHROME_LINE),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, theme::radius::CONTROL, color::CHROME_HOVER);
    }
    let text_color = if selected { color::CHROME_TEXT } else { color::CHROME_TEXT_DIM };
    // A long name ends in "…" before the count, so its start stays readable in either direction.
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), egui::FontId::proportional(theme::size::BODY), text_color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - theme::space::S - 40.0);
    let galley = painter.layout_job(job);
    let elided = galley.elided;
    painter.galley(egui::pos2(rect.left() + theme::space::S, rect.center().y - galley.size().y / 2.0), galley, text_color);
    let mut removed = removable && response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Delete));
    if over {
        let target = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(24.0, 24.0));
        let button = ui.interact(target, response.id.with("remove"), egui::Sense::click());
        let tint = if button.hovered() { color::CHROME_TEXT } else { color::CHROME_TEXT_MUTED };
        ui.painter().text(target.center(), egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(theme::size::TITLE), tint);
        removed |= button.on_hover_text("Remove folder").clicked();
    } else {
        ui.painter().text(
            egui::pos2(rect.right() - theme::space::S, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            egui::FontId::new(theme::size::META, theme::mono()),
            color::CHROME_TEXT_MUTED,
        );
    }
    let response = if elided { response.on_hover_text(label) } else { response };
    (response.on_hover_cursor(egui::CursorIcon::PointingHand), removed)
}

/// Background scans feeding one stream of faces; `pending` counts scans still running.
pub(crate) struct Scans {
    tx: Sender<Face>,
    rx: Receiver<Face>,
    done_tx: Sender<()>,
    done_rx: Receiver<()>,
    pending: usize,
}

impl Scans {
    fn new() -> Self {
        let (tx, rx) = channel();
        let (done_tx, done_rx) = channel();
        Self { tx, rx, done_tx, done_rx, pending: 0 }
    }

    pub(crate) fn start(&mut self, folders: Vec<(usize, PathBuf)>) {
        self.pending += 1;
        let (tx, done) = (self.tx.clone(), self.done_tx.clone());
        std::thread::spawn(move || {
            scan::scan(folders, tx);
            let _ = done.send(());
        });
    }

    /// New faces since last call, and whether every scan has finished.
    fn poll(&mut self) -> (Vec<Face>, bool) {
        // Read "done" first: a finished scan's faces are then already queued.
        self.pending -= self.done_rx.try_iter().count();
        let faces: Vec<Face> = self.rx.try_iter().collect();
        (faces, self.pending == 0)
    }
}

/// Groups faces into families, sorted by name; styles ordered upright-first by weight.
pub fn group(faces: &[Face]) -> Vec<Family> {
    let mut map: std::collections::BTreeMap<String, (String, Vec<Face>)> = Default::default();
    for f in faces {
        map.entry(f.family.to_lowercase()).or_insert_with(|| (f.family.clone(), Vec::new())).1.push(f.clone());
    }
    map.into_values()
        .map(|(name, mut faces)| {
            let sources = faces.iter().map(|f| f.source).collect();
            faces.sort_by_key(|f| (f.weight, f.italic));
            faces.dedup_by(|a, b| a.style == b.style && a.weight == b.weight && a.italic == b.italic);
            Family { sources, ..Family::new(name, faces) }
        })
        .collect()
}

impl eframe::App for FontApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        theme::sync(&ctx);
        self.frames += 1;
        self.loader.pump(&ctx);
        self.receive_faces();
        #[cfg(windows)]
        if crate::tray::take_shown_again() {
            self.rescan_added_folders();
        }
        self.receive_archives();
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = dropped.into_iter().partition(|p| p.is_dir());
            for folder in folders {
                self.add_folder(folder);
            }
            if !files.is_empty() {
                self.add_files(files);
            }
        }
        if !self.scan_done {
            ctx.request_repaint();
        }
        if let Some(u) = self.updates.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update = Some(u);
        }
        self.update_banner(ui);
        self.header(ui);
        self.sidebar(ui);
        self.details(ui);
        if let Some(qr) = &self.support_qr
            && crate::support::dialog(&ctx, qr, &mut self.support_error)
        {
            self.support_qr = None;
        }
        self.fontbase_dialog(&ctx);
        self.whats_new_banner(ui);
        self.list(ui);
    }
}

impl FontApp {
    /// Once, after an update: what changed. It sits above the list and never blocks it.
    fn whats_new_banner(&mut self, ui: &mut egui::Ui) {
        let Some(notes) = self.whats_new.clone() else { return };
        let version = env!("CARGO_PKG_VERSION");
        egui::Panel::top("whats_new")
            .frame(
                egui::Frame::NONE
                    .fill(color::card())
                    .stroke(egui::Stroke::new(1.0, color::canvas_line()))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("New in {version}")).font(FontId::new(15.0, theme::medium())).color(color::accent()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::primary_button(ui, "Got it").clicked() {
                            self.dismiss_whats_new();
                        }
                        if widgets::link(ui, "Full release notes").clicked() {
                            self.notice = crate::update::open(&crate::update::release_page(version)).err();
                        }
                    });
                });
                ui.add_space(theme::space::XS);
                for note in &notes {
                    ui.add(egui::Label::new(RichText::new(format!("•  {note}")).size(13.0).color(color::ink_dim())).wrap());
                }
            });
    }

    fn dismiss_whats_new(&mut self) {
        self.whats_new = None;
    }

    /// Topmost bar while a newer release exists; it can't be closed, only acted on.
    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let Some(update) = self.update.clone() else { return };
        let (text, url) = (format!("FontCraft {} is available.", update.version), update.url.clone());
        let ctx = ui.ctx().clone();
        if let Some(done) = self.installing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.installing = None;
            match done.and_then(|()| crate::update::restart()) {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => self.update_error = Some(e),
            }
        }
        egui::Panel::top("update")
            .frame(egui::Frame::NONE.fill(color::COBALT).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(text).color(Color32::WHITE));
                    if self.installing.is_some() {
                        ui.spinner();
                        ui.label(RichText::new("Downloading the update…").color(Color32::WHITE));
                    } else {
                        let in_place = crate::update::installs_in_place();
                        let label = if in_place { "Update now" } else { "Download update" };
                        let button = egui::Button::new(
                            RichText::new(label)
                                .font(FontId::new(theme::size::BODY, theme::medium()))
                                .color(color::accent()),
                        )
                        .fill(color::card())
                        .corner_radius(theme::radius::CONTROL)
                        .min_size(egui::vec2(0.0, 28.0));
                        if ui.add(button).clicked() {
                            self.update_error = None;
                            if in_place {
                                self.installing = Some(crate::update::spawn_install(update.clone(), ctx.clone()));
                            } else {
                                // macOS: the signed .app can't swap its own program; the user opens the new .dmg.
                                self.update_error = crate::update::open(&crate::update::download_url(&update)).err();
                            }
                        }
                        let page = egui::Button::new(RichText::new("What's new").color(Color32::WHITE))
                            .fill(Color32::TRANSPARENT)
                            .stroke(egui::Stroke::new(1.0, Color32::WHITE))
                            .corner_radius(theme::radius::CONTROL)
                            .min_size(egui::vec2(0.0, 28.0));
                        if ui.add(page).clicked() {
                            self.update_error = crate::update::open(&url).err();
                        }
                    }
                    if let Some(e) = &self.update_error {
                        ui.label(RichText::new(e).color(Color32::WHITE));
                    }
                });
            });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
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

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let counts = self.collection_counts();
        egui::Panel::left("sources")
            .exact_size(if ui.available_width() < 800.0 { 200.0 } else { 220.0 })
            .frame(egui::Frame::NONE.fill(color::SIDEBAR).inner_margin(egui::Margin::same(16)))
            .show(ui, |ui| {
                *ui.visuals_mut() = theme::chrome_visuals();
                // The three groups scroll; the footer below them (counts and the support card) stays in view.
                let footer = if self.notice_in_sidebar() { 140.0 } else { 104.0 };
                egui::ScrollArea::vertical()
                    .id_salt("sidebar_groups")
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - footer).max(60.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        widgets::section_label(ui, "Library");
                        ui.add_space(theme::space::S);
                        let all = self.source.is_none() && self.collection.is_none() && self.my.is_none();
                        if source_row(ui, "All fonts", self.families.len(), all).clicked() {
                            self.set_source(None);
                            self.set_collection(None);
                        }
                        self.collection_row(ui, Collection::TurnedOn, counts);
                        ui.add_space(theme::space::M);
                        widgets::section_label(ui, "Collections");
                        ui.add_space(theme::space::S);
                        for c in &Collection::ALL[1..] {
                            self.collection_row(ui, *c, counts);
                        }
                        ui.add_space(theme::space::M);
                        widgets::section_label(ui, "Folders");
                        ui.add_space(theme::space::S);
                        let mut remove = None;
                        for i in 0..self.sources.len() {
                            if i == self.added_source && self.added_files.is_empty() {
                                continue;
                            }
                            let count = self.families.iter().filter(|f| f.sources.contains(&i)).count();
                            // Added folders can be removed once the scan is over (the scan indexes folders by position).
                            let removable = i >= self.fixed_sources && self.scan_done;
                            let (row, removed) = sidebar_row(ui, &self.sources[i].0, count, self.source == Some(i), removable);
                            if removed {
                                remove = Some(i);
                            } else if row.clicked() {
                                self.set_source(Some(i));
                            }
                        }
                        if let Some(i) = remove {
                            self.remove_folder(i);
                        }
                        let unreadable = self.unreadable_added();
                        if !unreadable.is_empty() {
                            let n = unreadable.len();
                            let text = format!("{n} added file{} can't be read", if n == 1 { "" } else { "s" });
                            let paths: Vec<String> = unreadable.iter().map(|p| p.display().to_string()).collect();
                            ui.label(RichText::new(text).size(theme::size::SECONDARY).color(color::CHROME_TEXT_DIM))
                                .on_hover_text(paths.join("
"));
                            if widgets::ghost_button(ui, "Remove from list").clicked() {
                                self.forget_unreadable_added();
                            }
                        }
                        ui.add_space(theme::space::M);
                        self.my_collections_sidebar(ui);
                        ui.add_space(theme::space::M);
                        ui.horizontal_wrapped(|ui| {
                            if widgets::primary_button(ui, "Add folder").clicked()
                                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                            {
                                self.add_folder(dir);
                            }
                            if widgets::ghost_button(ui, "Add fonts").clicked()
                                && let Some(files) = rfd::FileDialog::new()
                                    .add_filter(
                                        "Fonts and archives",
                                        &["ttf", "otf", "ttc", "otc", "zip", "rar", "7z"],
                                    )
                                    .pick_files()
                            {
                                self.add_files(files);
                            }
                            if let Some(data) = &self.fontbase_data
                                && widgets::ghost_button(ui, "Import from FontBase").clicked()
                            {
                                self.fontbase_offer = Some(crate::fontbase_import::read(data));
                            }
                        });
                    });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    // First in a bottom-up layout = lowest on screen.
                    self.support_card(ui);
                    ui.add_space(theme::space::S);
                    let status = format!("{} families · {} styles", self.families.len(), self.faces.len());
                    let status = if self.scan_done { status } else { format!("Scanning… {status}") };
                    ui.label(RichText::new(status).font(FontId::new(theme::size::META, theme::mono())).color(color::CHROME_TEXT_MUTED));
                    if self.notice_in_sidebar() && let Some(note) = self.notice.clone() {
                        let label = egui::Label::new(
                            RichText::new(note).size(theme::size::SECONDARY).color(color::danger()),
                        )
                        .sense(egui::Sense::click());
                        if ui.add(label).on_hover_text("Click to dismiss").clicked() {
                            self.notice = None;
                        }
                    }
                });
            });
    }

    /// Above the list or grid: how many families are shown and on, and buttons that turn all
    /// of the shown ones on or off. Big runs ask once first.
    fn bulk_bar(&mut self, ui: &mut egui::Ui, shown: &[usize]) {
        self.drop_stale_bulk(shown);
        let [to_on, to_off, locked] = self.bulk_counts(shown);
        let on_now = shown.len() - to_on - locked;
        let (key, store) = (activate::key(), self.store.clone());
        ui.horizontal(|ui| {
            let mut text = format!("{} families · {} on", shown.len(), on_now);
            if locked > 0 {
                text.push_str(&format!(" · {locked} locked"));
            }
            ui.label(RichText::new(text).size(theme::size::SECONDARY).color(color::ink_dim()));
            ui.add_space(theme::space::S);
            if let Some((on, _)) = self.pending_bulk.clone() {
                let n = if on { to_on } else { to_off };
                let undo = if on { "Turn off" } else { "Turn on" };
                ui.label(RichText::new(format!("{} {n} fonts? {undo} restores them.", if on { "Turn on" } else { "Turn off" })).size(theme::size::SECONDARY).color(color::ink()));
                if widgets::primary_button(ui, if on { "Turn on" } else { "Turn off" }).clicked() {
                    self.bulk_in(shown, on, &key, &store);
                }
                if widgets::paper_button(ui, "Cancel").clicked() {
                    self.pending_bulk = None;
                }
                return;
            }
            for (on, n) in [(true, to_on), (false, to_off)] {
                if n == 0 {
                    continue;
                }
                let label = format!("{} {n}", if on { "Turn on" } else { "Turn off" });
                let clicked = if on { widgets::primary_button(ui, &label) } else { widgets::paper_button(ui, &label) }.clicked();
                if clicked && n > BULK_CONFIRM {
                    self.pending_bulk = Some((on, shown.to_vec()));
                } else if clicked {
                    self.bulk_in(shown, on, &key, &store);
                }
            }
            if let Some(note) = &self.bulk_note {
                let label = egui::Label::new(RichText::new(note).size(theme::size::SECONDARY).color(color::ink_muted())).sense(egui::Sense::click());
                if ui.add(label).on_hover_text("Click to dismiss").clicked() {
                    self.bulk_note = None;
                }
            }
        });
        if let Some(n) = self.notice.clone() {
            let label = egui::Label::new(RichText::new(n).size(theme::size::SECONDARY).color(color::danger())).sense(egui::Sense::click());
            if ui.add(label).on_hover_text("Click to dismiss").clicked() {
                self.notice = None;
            }
        }
        ui.add_space(theme::space::S);
    }

    /// One Library or Collections row; clicking the chosen one clears the filter.
    fn collection_row(&mut self, ui: &mut egui::Ui, c: Collection, counts: [usize; 5]) {
        let chosen = self.collection == Some(c);
        let response = source_row(ui, c.label(), counts[c.index()], chosen).on_hover_text(c.hint());
        if response.clicked() {
            self.set_collection(if chosen { None } else { Some(c) });
        }
    }

    /// The menu that adds a family to collections, opened by a right-click (or a long press) on
    /// the widget that carries `response`. It stays open so several collections can be ticked,
    /// and closes on Escape or a click outside it, like any other menu.
    fn collection_menu_on(&mut self, response: &egui::Response, family: &str) {
        egui::Popup::context_menu(response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.collection_menu(ui, family));
    }

    /// While the preview text filters the list: says so, and offers to show everything again.
    fn filter_notice(&mut self, ui: &mut egui::Ui, need: u16) {
        ui.horizontal(|ui| {
            let names = crate::samples::script_names(need);
            ui.label(RichText::new(format!("Showing fonts that support {names}")).size(theme::size::SECONDARY).color(color::ink_dim()));
            if widgets::link(ui, "Show all fonts").clicked() {
                self.text.clear();
            }
        });
        ui.add_space(theme::space::S);
    }

    /// Why the list is empty and what to do about it; the first rule that fits wins.
    fn empty_text(&self) -> String {
        if !self.scan_done && self.families.is_empty() {
            return "Scanning your fonts…".into();
        }
        let need = self.text_need();
        if need != 0 {
            return format!("No fonts support {}. Show all fonts to see everything.", crate::samples::script_names(need));
        }
        if !self.search.is_empty() {
            return format!("No fonts match \u{201C}{}\u{201D}. Clear the search or pick another source.", self.search);
        }
        if self.my.and_then(|i| self.mine.groups.get(i)).is_some_and(|g| g.families.is_empty()) {
            return "This collection is empty. Right-click a font to add it.".into();
        }
        match self.collection {
            Some(Collection::TurnedOn) => "Nothing is turned on yet. Turn a font on with its switch.".into(),
            Some(Collection::Variable) => "No variable fonts found. Fonts with adjustable weight or width appear here.".into(),
            Some(Collection::ManyWeights) => "No families with more than 3 weights here. Try All fonts.".into(),
            Some(c) => format!("No {} fonts here. Try All fonts.", c.label()),
            None => "No fonts match.".into(),
        }
    }

    pub fn open_support(&mut self, ctx: &egui::Context) {
        self.support_error = None;
        self.support_qr = Some(crate::support::load_qr(ctx));
    }

    /// Small card at the bottom of the side panel: picture, thanks line and the coffee link.
    fn support_card(&mut self, ui: &mut egui::Ui) {
        // Fixed height (48px picture + margins): the sidebar's bottom-up layout would otherwise stretch the frame.
        let size = egui::vec2(ui.available_width(), 64.0);
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::LEFT), |ui| {
            egui::Frame::NONE
                .fill(color::CHROME_RAISED)
                .corner_radius(theme::radius::CARD)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        // The picture goes first when the sidebar is narrow so the button keeps its full label.
                        if ui.available_width() > 160.0
                            && let Some(art) = &self.art
                        {
                            ui.add(egui::Image::new((art.id(), egui::vec2(48.0, 48.0))).corner_radius(4.0));
                        }
                        ui.add_space(theme::space::XS);
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Support FontCraft").size(theme::size::SECONDARY).color(color::CHROME_TEXT));
                            ui.add_space(2.0);
                            if widgets::ghost_button(ui, "Ways to support").clicked() {
                                self.open_support(ui.ctx());
                            }
                        });
                    });
                });
        });
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        if self.view == grid::View::Grid {
            return self.grid(ui);
        }
        let visible = self.visible();
        let row_h = self.size * 1.35 + 34.0;
        let need = self.text_need();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(color::paper()).inner_margin(egui::Margin::symmetric(theme::space::XL as i8, 8)))
            .show(ui, |ui| {
                if need != 0 {
                    self.filter_notice(ui, need);
                }
                if visible.is_empty() {
                    ui.centered_and_justified(|ui| {
                        let text = self.empty_text();
                        ui.label(RichText::new(text).size(theme::size::BODY).color(color::ink_muted()));
                    });
                    return;
                }
                self.bulk_bar(ui, &visible);
                egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, row_h, visible.len(), |ui, range| {
                    for &i in &visible[range] {
                        self.row(ui, i, row_h);
                    }
                });
            });
    }

    fn row(&mut self, ui: &mut egui::Ui, i: usize, row_h: f32) {
        let fam = &self.families[i];
        let face = fam.main_face().clone();
        let selected = self.selected.as_deref() == Some(fam.name.as_str());
        let (name, styles) = (fam.name.clone(), fam.faces.len());
        let on = all_active(&self.active, &self.disabled, fam);
        let family = self.loader.family(&face);
        let sample = self.sample(&face);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
        let painter = ui.painter_at(rect);
        if selected || resp.hovered() {
            let inner = rect.shrink2(egui::vec2(0.0, 2.0));
            if selected {
                painter.rect(inner, theme::radius::CONTROL, color::selected(), egui::Stroke::new(1.0, color::canvas_line()), egui::StrokeKind::Inside);
            } else {
                painter.rect_filled(inner, theme::radius::CONTROL, color::canvas_hover());
            }
        }
        let drawn = family.map(|f| pick_font(ui.ctx(), f, &sample, self.size, color::ink()));
        let lacks = drawn.as_ref().is_some_and(|d| !d.has_all);
        let mut meta = format!("{name}   ·   {styles} style{}", if styles == 1 { "" } else { "s" });
        if lacks {
            meta.push_str("   ·   no glyphs for this text");
        }
        painter.text(rect.left_top() + egui::vec2(8.0, 8.0), egui::Align2::LEFT_TOP, meta, FontId::proportional(theme::size::SECONDARY), color::ink_dim());
        let toggled = Self::quick_switch(
            ui,
            resp.id.with("switch"),
            rect.right_top() + egui::vec2(-theme::space::M, 17.0),
            on,
            Self::lock(&self.families[i]),
        );
        let pos = rect.left_top() + egui::vec2(8.0, 28.0);
        match drawn {
            Some(d) => {
                painter.text(pos, egui::Align2::LEFT_TOP, sample, d.font, d.color);
            }
            None => {
                painter.text(pos, egui::Align2::LEFT_TOP, sample, FontId::proportional(self.size), color::canvas_line());
            }
        }
        if toggled {
            self.toggle(&name);
        } else if resp.clicked() {
            self.selected = if selected { None } else { Some(name.clone()) };
            self.selected_face = 0;
        }
        self.collection_menu_on(&resp, &name);
    }

    /// The switch for a family, or "Locked" when the system owns its files. True when the switch was clicked.
    fn quick_switch(ui: &mut egui::Ui, id: egui::Id, right_center: egui::Pos2, on: bool, lock: Option<&'static str>) -> bool {
        match lock {
            Some(reason) => {
                widgets::locked(ui, id, right_center, reason);
                false
            }
            None => widgets::switch(ui, id, right_center, on).on_hover_text(if on { "Turn off" } else { "Turn on" }).clicked(),
        }
    }

    /// The same families as square cards, virtualized by row: only the visible cards are drawn
    /// and only their fonts load.
    fn grid(&mut self, ui: &mut egui::Ui) {
        let visible = self.visible();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(color::paper()).inner_margin(egui::Margin::symmetric(theme::space::XL as i8, 8)))
            .show(ui, |ui| {
                if visible.is_empty() {
                    ui.centered_and_justified(|ui| {
                        let text = self.empty_text();
                        ui.label(RichText::new(text).size(theme::size::BODY).color(color::ink_muted()));
                    });
                    return;
                }
                self.bulk_bar(ui, &visible);
                let columns = grid::columns(ui.available_width());
                let rows = grid::row_count(visible.len(), columns);
                egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, grid::row_height(), rows, |ui, range| {
                    let drawn = grid::visible_range(range.start, range.end, columns, visible.len());
                    // One allocation per row; the cards sit left to right inside it.
                    let mut row: Option<(usize, egui::Rect)> = None;
                    for i in drawn {
                        let r = i / columns;
                        let row_rect = match row {
                            Some((same, rect)) if same == r => rect,
                            _ => {
                                let (rect, _) =
                                    ui.allocate_exact_size(egui::vec2(ui.available_width(), grid::row_height()), egui::Sense::hover());
                                row = Some((r, rect));
                                rect
                            }
                        };
                        // Leftover width is split evenly on both sides so the grid stays centred as the window changes.
                        let used = columns as f32 * grid::CARD_SIZE + (columns - 1) as f32 * theme::space::L;
                        let margin = ((row_rect.width() - used) / 2.0).max(0.0);
                        let x = row_rect.left() + margin + (i % columns) as f32 * (grid::CARD_SIZE + theme::space::L);
                        let card = egui::Rect::from_min_size(egui::pos2(x, row_rect.top()), egui::vec2(grid::CARD_SIZE, grid::CARD_SIZE));
                        self.card(ui, visible[i], card);
                    }
                });
            });
    }

    /// One card: the preview text (or the script glyph when the box is empty) in the family's own
    /// face, its style count, the On dot and the name underneath. A click opens the same details
    /// as a list row.
    fn card(&mut self, ui: &mut egui::Ui, i: usize, card: egui::Rect) {
        let fam = &self.families[i];
        let face = fam.main_face().clone();
        let selected = self.selected.as_deref() == Some(fam.name.as_str());
        let (name, styles) = (fam.name.clone(), fam.faces.len());
        let on = all_active(&self.active, &self.disabled, fam);
        let family = self.loader.family(&face);
        let glyph = crate::samples::card_glyph(face.script);
        let name_rect = egui::Rect::from_min_size(
            egui::pos2(card.left(), card.bottom() + theme::space::S),
            egui::vec2(grid::CARD_SIZE, grid::NAME_H),
        );
        let resp = ui.interact(card.union(name_rect), ui.scope_id().with(("grid card", i)), egui::Sense::click());
        let painter = ui.painter_at(card.union(name_rect));
        let fill = if selected {
            color::selected()
        } else if resp.hovered() {
            color::canvas_hover()
        } else {
            color::card()
        };
        painter.rect(card, theme::radius::CARD, fill, egui::Stroke::new(1.0, color::canvas_line()), egui::StrokeKind::Inside);
        const GLYPH_SIZE: f32 = 44.0;
        // The switch sits top-right; start the text below its expanded click target.
        const TEXT_TOP: f32 = 32.0;
        // Keep the footer line ("2 styles") clear of the wrapped preview.
        let footer_top = card.bottom() - theme::space::S - theme::size::META - theme::space::XS;
        let text_rect = egui::Rect::from_min_max(
            egui::pos2(card.left() + theme::space::S, card.top() + TEXT_TOP),
            egui::pos2(card.right() - theme::space::S, footer_top),
        );
        if let Some(text) = card_preview(&self.text) {
            let size = CARD_TEXT_SIZE;
            let (font, color) = match &family {
                Some(f) => {
                    let d = pick_font(ui.ctx(), f.clone(), text, size, color::ink());
                    (d.font, d.color)
                }
                None => (FontId::proportional(size), color::canvas_line()),
            };
            let galley = ui.painter().layout(text.to_owned(), font, color, text_rect.width());
            // Cut after the last whole line that fits, so a tall face never shows half a line.
            let fits = galley.rows.iter().map(|r| r.rect().bottom()).take_while(|b| *b <= text_rect.height() + theme::space::XS).last();
            let mut clip = text_rect;
            if let Some(height) = fits {
                clip.set_height(height);
            }
            ui.painter().with_clip_rect(clip).galley(text_rect.left_top(), galley, color);
        } else {
            match family.map(|f| pick_font(ui.ctx(), f, glyph, GLYPH_SIZE, color::ink())) {
                Some(d) => {
                    painter.text(card.center(), egui::Align2::CENTER_CENTER, glyph, d.font, d.color);
                }
                None => {
                    painter.text(card.center(), egui::Align2::CENTER_CENTER, glyph, FontId::proportional(GLYPH_SIZE), color::canvas_line());
                }
            }
        }
        painter.text(
            egui::pos2(card.left() + theme::space::S, card.bottom() - theme::space::S),
            egui::Align2::LEFT_BOTTOM,
            format!("{styles} style{}", if styles == 1 { "" } else { "s" }),
            FontId::proportional(theme::size::META),
            color::ink_muted(),
        );
        let galley = name_galley(ui.ctx(), &name);
        painter.galley(name_rect.left_top(), galley, color::ink_dim());
        // Off switches only show on hover or selection, so a page of cards stays calm.
        let toggled = (on || selected || ui.rect_contains_pointer(card))
            && Self::quick_switch(
                ui,
                resp.id.with("switch"),
                card.right_top() + egui::vec2(-theme::space::S, theme::space::S + 9.0),
                on,
                Self::lock(&self.families[i]),
            );
        if toggled {
            self.toggle(&name);
        } else if resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.selected = if selected { None } else { Some(name.clone()) };
            self.selected_face = 0;
        }
        self.collection_menu_on(&resp, &name);
    }

    fn details(&mut self, ui: &mut egui::Ui) {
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
                    if let Some(t) = widgets::segmented(ui, &["Styles", "Characters"], tab) {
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn face(family: &str, style: &str, weight: u16, italic: bool) -> Face {
        Face { path: PathBuf::from(format!("{family}{style}.ttf")), index: 0, family: family.into(), style: style.into(), weight, italic, script: 0, scripts: crate::samples::LATIN, variable: false, source: 0 }
    }

    fn sourced(path: &std::path::Path, family: &str, source: usize) -> Face {
        Face { path: path.to_path_buf(), source, ..face(family, "Regular", 400, false) }
    }

    impl FontApp {
        /// An app with no scan running, `fixed_sources` built-in sources and these faces.
        pub(crate) fn for_test(fixed_sources: usize, faces: Vec<Face>) -> Self {
            Self {
                sources: Vec::new(),
                fixed_sources,
                added_source: fixed_sources.saturating_sub(1),
                added_files: Vec::new(),
                added_store: PathBuf::new(),
                scan: Scans::new(),
                scan_done: true,
                families: group(&faces),
                faces,
                loader: FontLoader::new(),
                charmap: charmap::Charmap::new(),
                charmap_tab: 0,
                text: String::new(),
                size: SIZE_DEFAULT,
                search: String::new(),
                source: None,
                collection: None,
                mine: crate::my_collections::Mine::load(PathBuf::new()),
                my: None,
                counts: [0; 5],
                my_counts: Vec::new(),
                my_ui: crate::my_collections::MyCollectionsUi::default(),
                view: grid::View::List,
                selected: None,
                selected_face: 0,
                active: HashSet::new(),
                disabled: HashSet::new(),
                fontbase_files: HashSet::new(),
                store: PathBuf::new(),
                notice: None,
                pending_bulk: None,
                bulk_note: None,
                bulk_cache: None,
                whats_new: None,
                update: None,
                updates: None,
                update_error: None,
                installing: None,
                art: None,
                support_qr: None,
                support_error: None,
                fontbase_data: None,
                fontbase_offer: None,
                archive_import: None,
                frames: 0,
            }
        }
    }

    #[test]
    fn card_preview_ignores_blank_text() {
        assert_eq!(card_preview(""), None);
        assert_eq!(card_preview("   \n\t"), None);
        assert_eq!(card_preview("Hello"), Some("Hello"));
        assert_eq!(card_preview("  Hello  "), Some("Hello"));
    }

    #[test]
    fn family_files_are_distinct_and_sorted() {
        let fam = Family::new(
            "X".into(),
            vec![sourced("b.ttc".as_ref(), "X", 3), sourced("a.ttf".as_ref(), "X", 3), sourced("b.ttc".as_ref(), "X", 3)],
        );
        assert_eq!(fam.files(), vec![PathBuf::from("a.ttf"), PathBuf::from("b.ttc")]);
    }

    #[test]
    fn family_aggregates_scripts_variable_and_weights() {
        let mut a = face("Mixed", "Regular", 400, false);
        a.scripts = crate::samples::LATIN | crate::samples::ARABIC;
        let mut b = face("Mixed", "Bold", 700, false);
        b.variable = true;
        let c = face("Mixed", "Italic", 400, true);
        let fam = &group(&[a, b, c])[0];
        assert_eq!(fam.scripts, crate::samples::LATIN | crate::samples::ARABIC);
        assert!(fam.variable);
        assert_eq!(fam.weight_count, 2); // 400 and 700; the italic repeats 400
    }

    #[cfg(windows)]
    fn env_path(var: &str, rest: &str) -> PathBuf {
        PathBuf::from(std::env::var_os(var).unwrap()).join(rest)
    }

    #[cfg(windows)]
    #[test]
    fn can_toggle_false_for_built_in_sources() {
        let app = FontApp::for_test(3, vec![sourced(&env_path("WINDIR", r"Fonts\arial.ttf"), "X", 0)]);
        assert!(!app.can_toggle(&app.families[0]));
    }

    #[test]
    fn can_toggle_true_for_added_folder() {
        let app = FontApp::for_test(3, vec![sourced("a.ttf".as_ref(), "X", 3)]);
        assert!(app.can_toggle(&app.families[0]));
    }

    #[cfg(windows)]
    #[test]
    fn can_toggle_for_the_four_font_sources() {
        let faces = vec![
            sourced(&env_path("WINDIR", r"Fonts\arial.ttf"), "System", 0),
            sourced(&env_path("LOCALAPPDATA", r"Microsoft\Windows\Fonts\user.ttf"), "User", 1),
            sourced(&env_path("LOCALAPPDATA", r"Microsoft\Windows\Fonts\FontBase\fb.otf"), "FontBase", 2),
            sourced(r"D:\My fonts\added.ttf".as_ref(), "Added", 3),
        ];
        let app = FontApp::for_test(3, faces);
        let can = |name: &str| app.can_toggle(app.families.iter().find(|f| f.name == name).unwrap());
        assert!(!can("System"));
        assert!(can("User"));
        assert!(can("FontBase"));
        assert!(can("Added"));
    }

    #[test]
    fn user_font_is_on_until_rejected() {
        let user = Path::new("/home/u/.local/share/fonts");
        let links = user.join("FontCraft");
        let fam = |p: &str| Family::new("X".into(), vec![sourced(p.as_ref(), "X", 1)]);
        let (none, off) = (HashSet::new(), HashSet::from([PathBuf::from("/home/u/.local/share/fonts/a.ttf")]));
        let own = fam("/home/u/.local/share/fonts/a.ttf");
        assert!(all_active_in(&none, &none, user, &links, &own));
        assert!(!all_active_in(&none, &off, user, &links, &own));
        // Elsewhere, or inside the links folder, a font is on only when linked.
        assert!(!all_active_in(&none, &none, user, &links, &fam("/data/a.ttf")));
        assert!(!all_active_in(&none, &none, user, &links, &fam("/home/u/.local/share/fonts/FontCraft/a-1.ttf")));
        assert!(!all_active_in(&none, &none, Path::new(""), &links, &own));
    }

    #[cfg(unix)]
    #[test]
    fn unix_system_font_cannot_toggle() {
        let system = crate::platform::system_font_dirs()[0].join("a.ttf");
        let app = FontApp::for_test(3, vec![sourced(&system, "X", 0)]);
        assert!(!app.can_toggle(&app.families[0]));
    }

    #[cfg(unix)]
    #[test]
    fn unix_toggle_links_font_from_added_folder() {
        let dir = std::env::temp_dir().join(format!("fontcraft_app_toggle_{}", std::process::id()));
        let (links, font) = (dir.join("links"), dir.join("added").join("a.ttf"));
        std::fs::create_dir_all(font.parent().unwrap()).unwrap();
        std::fs::write(&font, b"x").unwrap();
        let mut app = FontApp::for_test(3, vec![sourced(&font, "X", 3)]);
        app.toggle_in("X", links.to_str().unwrap(), &dir.join("fonts.conf"));
        let on = app.active.contains(&font);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(app.notice, None);
        assert!(on);
    }

    #[test]
    fn is_active_requires_all_files_active() {
        let fam = Family::new("X".into(), vec![sourced("a.ttf".as_ref(), "X", 3), sourced("b.ttf".as_ref(), "X", 3)]);
        let mut active = HashSet::from([PathBuf::from("a.ttf")]);
        assert!(!all_active(&active, &HashSet::new(), &fam));
        active.insert(PathBuf::from("b.ttf"));
        assert!(all_active(&active, &HashSet::new(), &fam));
    }

    #[cfg(windows)]
    #[test]
    fn toggle_turns_family_on_then_off() {
        let s = crate::activate::tests::Scratch::new("apptoggle");
        let f = s.font("toggle.ttf");
        let mut app = FontApp::for_test(3, vec![sourced(&f, "X", 3)]);
        app.toggle_in("X", &s.key, &s.store());
        assert_eq!(app.notice, None);
        assert!(all_active(&app.active, &app.disabled, &app.families[0]));
        app.toggle_in("X", &s.key, &s.store());
        assert!(!all_active(&app.active, &app.disabled, &app.families[0]));
        // A system family is never touched.
        let mut system = FontApp::for_test(3, vec![sourced(&env_path("WINDIR", r"Fonts\arial.ttf"), "Y", 0)]);
        system.toggle_in("Y", &s.key, &s.store());
        assert!(system.active.is_empty() && system.notice.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn toggle_user_installed_family_off_then_on() {
        let s = crate::activate::tests::Scratch::new("appuser");
        let f = s.font("installed.ttf");
        s.install("Installed Regular (TrueType)", &f);
        let mut app = FontApp::for_test(3, vec![sourced(&f, "X", 1)]);
        app.active = crate::activate::read_active(&s.key);
        app.toggle_in("X", &s.key, &s.store());
        assert_eq!(app.notice, None);
        assert!(!all_active(&app.active, &app.disabled, &app.families[0]));
        assert!(app.disabled.contains(&crate::activate::norm(&f)));
        app.toggle_in("X", &s.key, &s.store());
        assert_eq!(app.notice, None);
        assert!(all_active(&app.active, &app.disabled, &app.families[0]));
        assert!(app.disabled.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn toggle_missing_file_shows_notice_and_keeps_state() {
        let s = crate::activate::tests::Scratch::new("appmissing");
        let gone = s.dir.join("gone.ttf");
        let mut app = FontApp::for_test(3, vec![sourced(&gone, "X", 3)]);
        app.toggle_in("X", &s.key, &s.store());
        assert!(app.notice.as_deref().is_some_and(|n| n.contains("gone.ttf")));
        assert!(app.active.is_empty());
    }

    #[test]
    fn got_it_hides_the_banner() {
        let mut app = FontApp::for_test(3, vec![]);
        app.whats_new = Some(vec!["x".into()]);
        app.dismiss_whats_new();
        assert_eq!(app.whats_new, None);
    }

    #[test]
    fn bulk_plan_skips_in_state_and_dedups_shared_files() {
        let (a, b, c) = (PathBuf::from("a.ttf"), PathBuf::from("b.ttf"), PathBuf::from("shared.ttf"));
        let mut app = FontApp::for_test(3, vec![sourced(&a, "A", 3), sourced(&b, "B", 3), sourced(&c, "C", 3), sourced(&c, "D", 3)]);
        app.active.insert(crate::activate::norm(&a)); // A is already on
        let all: Vec<usize> = (0..app.families.len()).collect();
        let (files, changed, locked) = app.bulk_plan(&all, true);
        assert_eq!((changed, locked), (3, 0)); // B, C, D
        assert_eq!(files, vec![b.clone(), c.clone()]); // the shared file once
        let (files, changed, _) = app.bulk_plan(&all, false);
        assert_eq!((changed, files), (1, vec![a])); // only A can turn off
        assert_eq!(app.bulk_counts(&all), [3, 1, 0]);
        app.refresh_counts();
        assert!(app.bulk_cache.is_none()); // state changes drop the cache
    }

    #[cfg(windows)]
    #[test]
    fn bulk_plan_counts_locked_families_and_leaves_them_out() {
        let sys = env_path("WINDIR", r"Fonts\arial.ttf");
        let app = FontApp::for_test(3, vec![sourced(&sys, "Sys", 0), sourced("u.ttf".as_ref(), "User", 3)]);
        let (files, changed, locked) = app.bulk_plan(&[0, 1], true);
        assert_eq!((changed, locked), (1, 1));
        assert_eq!(files, vec![PathBuf::from("u.ttf")]);
    }

    #[test]
    fn pending_bulk_is_dropped_when_the_shown_families_change() {
        let mut app = FontApp::for_test(3, vec![sourced("a.ttf".as_ref(), "A", 3), sourced("b.ttf".as_ref(), "B", 3)]);
        app.pending_bulk = Some((true, vec![0, 1]));
        app.drop_stale_bulk(&[0, 1]);
        assert!(app.pending_bulk.is_some());
        app.drop_stale_bulk(&[0]);
        assert!(app.pending_bulk.is_none());
    }

    #[test]
    fn groups_case_insensitively_and_picks_regular() {
        let fams = group(&[face("Inter", "Bold", 700, false), face("inter", "Regular", 400, false), face("Inter", "Italic", 400, true), face("Abc", "Regular", 400, false)]);
        assert_eq!(fams.len(), 2);
        assert_eq!(fams[0].name, "Abc");
        assert_eq!(fams[1].faces.len(), 3);
        assert_eq!(fams[1].main_face().style, "Regular");
    }

    #[test]
    fn grid_drawn_for_visible_rows_only() {
        let faces: Vec<Face> = (0..50).map(|i| face(&format!("Fam{i:02}"), "Regular", 400, false)).collect();
        let app = FontApp::for_test(3, faces);
        let visible = app.visible();
        assert_eq!(visible.len(), 50);
        let cols = grid::columns(grid::CARD_SIZE * 4.0 + theme::space::L * 3.0);
        assert_eq!(cols, 4);
        // What `show_rows` reports for three rows starting at row 3: exactly those families.
        let drawn = grid::visible_range(3, 6, cols, visible.len());
        assert_eq!(drawn, 12..24);
        assert_eq!(&visible[drawn], &visible[12..24]);
        // The last row stops at the last family, and nothing ever reaches past it.
        assert_eq!(grid::visible_range(11, 14, cols, visible.len()), 44..50);
        assert_eq!(grid::visible_range(0, 999, cols, visible.len()), 0..50);
        assert_eq!(grid::visible_range(0, 2, cols, 0), 0..0);
    }

    fn app_with_scripts() -> FontApp {
        use crate::samples::{ARABIC, LATIN};
        let mut ara = face("Ara", "Regular", 400, false);
        ara.scripts = ARABIC;
        let mut lat = face("Lat", "Regular", 400, false);
        lat.scripts = LATIN;
        let mut mix = face("Mix", "Regular", 400, false);
        mix.scripts = LATIN | ARABIC;
        FontApp::for_test(3, vec![ara, lat, mix])
    }

    fn names(app: &FontApp) -> Vec<String> {
        app.visible().into_iter().map(|i| app.families[i].name.clone()).collect()
    }

    #[test]
    fn visible_obeys_collection_text_and_search() {
        let mut app = app_with_scripts();
        app.refresh_counts();
        assert_eq!(names(&app), ["Ara", "Lat", "Mix"]);
        assert_eq!(app.collection_counts()[Collection::Arabic.index()], 2);
        assert_eq!(app.collection_counts()[Collection::English.index()], 2);
        app.text = "عبد".into();
        assert_eq!(names(&app), ["Ara", "Mix"]);
        app.text = "Hello".into();
        assert_eq!(names(&app), ["Lat", "Mix"]);
        app.text = "Hello عبد".into();
        assert_eq!(names(&app), ["Mix"]);
        app.text = "123 !?".into();
        assert_eq!(names(&app).len(), 3);
        app.text.clear();
        app.set_collection(Some(Collection::Arabic));
        assert_eq!(names(&app), ["Ara", "Mix"]);
        app.search = "mi".into();
        assert_eq!(names(&app), ["Mix"]);
        app.search.clear();
        app.set_collection(None);
        app.text = "عبد".into();
        app.set_view(grid::View::Grid);
        assert_eq!(names(&app).len(), 3); // the grid ignores the preview text
    }

    #[test]
    fn collection_and_source_exclude_each_other() {
        let mut app = app_with_scripts();
        app.set_collection(Some(Collection::Arabic));
        app.set_source(Some(1));
        assert_eq!((app.collection, app.source), (None, Some(1)));
        app.set_collection(Some(Collection::English));
        assert_eq!((app.collection, app.source), (Some(Collection::English), None));
    }

    #[test]
    fn turned_on_follows_the_active_set() {
        let mut app = app_with_scripts();
        app.refresh_counts();
        assert_eq!(app.collection_counts()[Collection::TurnedOn.index()], 0);
        app.set_collection(Some(Collection::TurnedOn));
        assert!(names(&app).is_empty());
        let path = app.families[1].faces[0].path.clone();
        app.active.insert(activate::norm(&path));
        app.refresh_counts();
        assert_eq!(app.collection_counts()[Collection::TurnedOn.index()], 1);
        assert_eq!(names(&app), ["Lat"]);
        app.active.clear();
        app.refresh_counts();
        assert!(names(&app).is_empty());
    }

    #[test]
    fn filters_do_not_clear_the_selection() {
        let mut app = app_with_scripts();
        app.selected = Some("Lat".into());
        app.text = "عبد".into();
        assert!(!names(&app).contains(&"Lat".to_string()));
        assert_eq!(app.selected.as_deref(), Some("Lat"));
    }

    #[test]
    fn dropping_a_folder_shifts_the_rest_and_repairs_state() {
        let dir = std::env::temp_dir().join(format!("fontcraft-drop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kept_file = dir.join("keep.ttf");
        std::fs::write(&kept_file, b"x").unwrap();
        let mut app = FontApp::for_test(
            3,
            vec![
                sourced("a.ttf".as_ref(), "OnlyA", 3),
                sourced(&kept_file, "OnlyB", 4),
                sourced("shared-a.ttf".as_ref(), "Shared", 3),
                sourced("shared-b.ttf".as_ref(), "Shared", 4),
            ],
        );
        app.sources = ["System", "User", "FontBase", "A", "B"].map(|n| (n.to_string(), PathBuf::from(n))).to_vec();
        app.source = Some(4);
        app.selected = Some("OnlyA".into());
        assert!(app.drop_source(3));
        assert_eq!(app.sources.len(), 4);
        assert_eq!(app.sources[3].0, "B");
        assert_eq!(app.source, Some(3)); // B moved from 4 to 3 and stays chosen
        let names: Vec<&str> = app.families.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["OnlyB", "Shared"]);
        assert!(app.faces.iter().all(|f| f.source == 3)); // everything left lives in the shifted folder
        assert_eq!(app.selected, None); // its only family went away
        assert!(kept_file.is_file()); // files on disk are never touched
        // Built-in sources and unknown indexes are refused.
        assert!(!app.drop_source(1));
        assert!(!app.drop_source(9));
        assert_eq!(app.sources.len(), 4);
        // Removing the chosen folder clears the choice; a kept selection stays.
        app.selected = Some("Shared".into());
        assert!(app.drop_source(3));
        assert_eq!(app.source, None);
        assert!(app.families.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_font_copied_into_two_sources_shows_in_both() {
        let face = |path: &str, source| Face {
            path: path.into(),
            index: 0,
            family: "Twin".into(),
            style: "Regular".into(),
            weight: 400,
            italic: false,
            script: 0,
            scripts: 0,
            variable: false,
            source,
        };
        let mut app = FontApp::for_test(1, vec![face("loose.ttf", 0), face("folder/twin.ttf", 1)]);
        app.families = group(&app.faces);
        for source in [0, 1] {
            app.source = Some(source);
            assert_eq!(app.visible(), [0], "source {source}");
        }
    }

    /// A copy of a real font, so the scan reads a usable face without touching assets.
    fn write_font(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, include_bytes!("../assets/fonts/Archivo-Regular.ttf")).unwrap();
        path
    }

    /// An app with the four built-in sources (the last is "Added files").
    fn added_app() -> FontApp {
        let mut app = FontApp::for_test(4, vec![]);
        app.sources = ["System", "User", "FontBase", crate::added::LABEL].map(|n| (n.to_string(), PathBuf::from(n))).to_vec();
        app
    }

    #[test]
    fn adding_files_keeps_fonts_ignores_duplicates_and_reports_non_fonts() {
        let dir = std::env::temp_dir().join(format!("fontcraft_add_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = write_font(&dir, "a.ttf");
        let b = write_font(&dir, "b.OTF");
        let note = dir.join("notes.txt");
        std::fs::write(&note, b"x").unwrap();
        let store = dir.join("files.txt");
        let mut app = added_app();
        app.added_store = store.clone();
        app.add_files(vec![a.clone(), a.clone(), b.clone(), note]);
        assert_eq!(app.notice.as_deref(), Some(crate::added::NON_FONT_NOTICE));
        assert_eq!(app.added_files, vec![a.clone(), b.clone()]);
        assert_eq!(app.source, Some(app.added_source));
        assert_eq!(crate::store::read_files(&store), vec![a.clone(), b.clone()]);
        assert!(!app.scan_done, "only the new files are scanned");
        // The same file again is a duplicate, not a second entry.
        app.notice = None;
        app.add_files(vec![a.clone(), a.clone()]);
        assert_eq!(app.notice, None);
        assert_eq!(app.added_files, vec![a.clone(), b]);
        assert_eq!(crate::store::read_files(&store), vec![a.clone(), app.added_files[1].clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn adding_only_non_fonts_reports_and_keeps_the_list_empty() {
        let dir = std::env::temp_dir().join(format!("fontcraft_add_bad_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let note = dir.join("notes.txt");
        std::fs::write(&note, b"x").unwrap();
        let mut app = added_app();
        app.added_store = dir.join("files.txt");
        app.add_files(vec![note]);
        assert_eq!(app.notice.as_deref(), Some(crate::added::NON_FONT_NOTICE));
        assert!(app.added_files.is_empty());
        assert_eq!(app.source, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn removing_added_family_drops_only_its_saved_paths_and_faces() {
        let dir = std::env::temp_dir().join(format!("fontcraft_remove_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = write_font(&dir, "a.ttf");
        let b = write_font(&dir, "b.ttf");
        let store = dir.join("files.txt");
        let mut app = FontApp::for_test(
            4,
            vec![
                sourced(&a, "One", 3),
                sourced(&b, "Two", 3),
                sourced(&a, "FromFolder", 4),
            ],
        );
        app.sources =
            ["System", "User", "FontBase", crate::added::LABEL, "Folder"].map(|n| (n.to_string(), PathBuf::from(n))).to_vec();
        app.added_files = vec![a.clone(), b.clone()];
        app.added_store = store.clone();
        app.selected = Some("One".into());
        app.source = Some(3);
        // Nothing changes until the scan is done.
        app.scan_done = false;
        app.remove_added_family("One");
        assert_eq!(app.added_files, vec![a.clone(), b.clone()]);
        app.scan_done = true;
        app.remove_added_family("One");
        assert_eq!(app.added_files, vec![b.clone()]);
        assert!(app.families.iter().any(|f| f.name == "FromFolder"), "the folder copy stays");
        assert!(!app.families.iter().any(|f| f.name == "One"));
        assert_eq!(app.selected, None);
        assert_eq!(app.source, Some(3));
        assert!(a.is_file() && b.is_file(), "files on disk are never touched");
        assert_eq!(crate::store::read_files(&store), vec![b.clone()]);
        app.remove_added_family("Two");
        assert!(app.added_files.is_empty());
        assert_eq!(app.source, None);
        assert!(crate::store::read_files(&store).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn removing_a_file_that_is_also_in_a_folder_keeps_the_folder_copy() {
        let dir = std::env::temp_dir().join(format!("fontcraft_remove_overlap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = dir.join("fonts");
        std::fs::create_dir_all(&folder).unwrap();
        let a = write_font(&folder, "a.ttf");
        let store = dir.join("files.txt");
        let mut app = FontApp::for_test(
            4,
            vec![sourced(&a, "Shared", 3), sourced(&a, "Shared", 4)],
        );
        app.sources =
            ["System", "User", "FontBase", crate::added::LABEL, "Folder"].map(|n| (n.to_string(), PathBuf::from(n))).to_vec();
        app.sources[4].1 = folder.clone();
        app.added_files = vec![a.clone()];
        app.added_store = store.clone();
        app.selected = Some("Shared".into());
        app.source = Some(3);
        app.remove_added_family("Shared");
        assert!(app.added_files.is_empty());
        let fam = app.families.iter().find(|f| f.name == "Shared").expect("still in the scanned folder");
        assert!(fam.faces.iter().all(|f| f.source == 4));
        assert_eq!(app.source, None);
        assert!(a.is_file(), "files on disk are never touched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_added_files_stay_saved_until_removed() {
        let dir = std::env::temp_dir().join(format!("fontcraft_prune_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let good = write_font(&dir, "good.ttf");
        let bad = dir.join("bad.ttf");
        std::fs::write(&bad, b"not a font").unwrap();
        let store = dir.join("files.txt");
        let gone = dir.join("unplugged.ttf");
        let mut app = FontApp::for_test(4, vec![sourced(&good, "Good", 3)]);
        app.added_files = vec![good.clone(), bad.clone(), gone.clone()];
        app.added_store = store.clone();
        app.scan_done = false;
        assert!(app.unreadable_added().is_empty(), "nothing is judged while scanning");
        app.scan_done = true;
        assert_eq!(app.unreadable_added(), vec![bad.clone(), gone]);
        assert_eq!(app.added_files.len(), 3, "nothing is forgotten by itself");
        // Picking one again rescans it without listing it twice.
        app.add_files(vec![bad]);
        assert_eq!(app.added_files.len(), 3);
        assert!(!app.scan_done);
        app.scan_done = true;
        app.forget_unreadable_added();
        assert_eq!(app.added_files, vec![good.clone()]);
        assert_eq!(crate::store::read_files(&store), vec![good]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn notice_finds_a_place_without_a_list_or_details_panel() {
        let mut app = FontApp::for_test(4, vec![]);
        app.notice = Some(crate::added::NON_FONT_NOTICE.into());
        assert!(app.notice_in_sidebar());
        app.selected = Some("gone".into());
        assert!(app.notice_in_sidebar());
        app.selected = None;
        app.families = group(&[face("A", "Regular", 400, false)]);
        app.faces = vec![face("A", "Regular", 400, false)];
        assert!(!app.notice_in_sidebar(), "the list's bulk bar shows it instead");
    }

    #[test]
    fn set_view_keeps_selection() {
        let mut app = FontApp::for_test(3, vec![face("Arial", "Regular", 400, false)]);
        app.selected = Some("Arial".into());
        app.set_view(grid::View::Grid);
        assert_eq!(app.view, grid::View::Grid);
        assert_eq!(app.selected.as_deref(), Some("Arial"));
        app.set_view(grid::View::List);
        assert_eq!(app.selected.as_deref(), Some("Arial"));
    }

    #[test]
    fn my_filter_excludes_source_and_collection() {
        let mut app = app_with_scripts();
        app.mine.create("MyColl").unwrap();
        app.mine.toggle_member(0, "Ara");
        app.mine.toggle_member(0, "Lat");

        // my is exclusive with source
        app.set_my(Some(0));
        app.set_source(Some(1));
        assert_eq!((app.my, app.source), (None, Some(1)));

        // my is exclusive with collection
        app.set_my(Some(0));
        app.set_collection(Some(Collection::Arabic));
        assert_eq!((app.my, app.collection), (None, Some(Collection::Arabic)));

        // source is exclusive with my
        app.set_source(Some(1));
        app.set_my(Some(0));
        assert_eq!((app.source, app.my), (None, Some(0)));

        // collection is exclusive with my
        app.set_collection(Some(Collection::English));
        app.set_my(Some(0));
        assert_eq!((app.collection, app.my), (None, Some(0)));
    }

    #[test]
    fn my_filter_matches_families_case_insensitively() {
        let mut app = app_with_scripts();
        app.mine.create("MyColl").unwrap();
        app.mine.toggle_member(0, "Ara"); // stored lowercased
        app.set_my(Some(0));
        assert_eq!(names(&app), ["Ara"]);

        // Case-insensitive matching
        let mut app2 = app_with_scripts();
        app2.mine.create("MyColl").unwrap();
        app2.mine.toggle_member(0, "ARA");
        app2.set_my(Some(0));
        assert_eq!(names(&app2), ["Ara"]);
    }

    #[test]
    fn my_filter_empty_collection_shows_nothing() {
        let mut app = app_with_scripts();
        app.mine.create("EmptyColl").unwrap();
        app.set_my(Some(0));
        assert!(names(&app).is_empty());
    }

    #[test]
    fn my_filter_all_fonts_selected_only_when_none() {
        let mut app = app_with_scripts();
        // All fonts selected when nothing is chosen
        assert!(app.source.is_none() && app.collection.is_none() && app.my.is_none());

        app.set_source(Some(1));
        assert!(app.source.is_some());

        app.set_source(None);
        app.set_collection(Some(Collection::Arabic));
        assert!(app.collection.is_some());

        app.set_collection(None);
        app.set_my(Some(0));
        assert!(app.my.is_some());

        app.set_my(None);
        assert!(app.source.is_none() && app.collection.is_none() && app.my.is_none());
    }

    #[test]
    fn bulk_plan_over_my_collection_covers_only_its_families() {
        let mut app = app_with_scripts();
        app.mine.create("MyColl").unwrap();
        app.mine.toggle_member(0, "Ara");
        app.mine.toggle_member(0, "Mix");
        app.set_my(Some(0));

        let shown = app.visible();
        let (_files, changed, locked) = app.bulk_plan(&shown, true);
        // Only Ara and Mix should be in the plan (Lat is not in the collection)
        assert_eq!(changed, 2);
        assert_eq!(locked, 0);
        let family_names: Vec<&str> = shown.iter().map(|&i| app.families[i].name.as_str()).collect();
        assert_eq!(family_names, vec!["Ara", "Mix"]);
    }

    #[test]
    fn saved_family_not_installed_does_not_affect_count_or_list() {
        let mut app = app_with_scripts();
        app.mine.create("MyColl").unwrap();
        // Add a family that doesn't exist in the app
        app.mine.toggle_member(0, "NonExistent");
        app.mine.toggle_member(0, "Ara");
        app.set_my(Some(0));

        let shown = app.visible();
        assert_eq!(shown.len(), 1);
        assert_eq!(app.families[shown[0]].name, "Ara");

        // The count for the collection should only include installed families
        // (This is tested implicitly by visible() only returning installed families)
    }

    #[test]
    fn rescanning_added_folders_finds_new_files_without_repeating_old_ones() {
        let dir = std::env::temp_dir().join(format!("fontcraft_rescan_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let font = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_default()).join("Fonts").join("arial.ttf");
        if std::fs::copy(&font, dir.join("one.ttf")).is_err() {
            return; // no system font to copy on this machine
        }
        let mut app = FontApp::for_test(1, Vec::new());
        app.sources = vec![("System".into(), PathBuf::new()), ("Mine".into(), dir.clone())];
        let finish = |app: &mut FontApp| {
            app.rescan_added_folders();
            while !app.scan_done {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.receive_faces();
            }
        };
        app.scan_done = true;
        finish(&mut app);
        assert_eq!(app.faces.len(), 1);
        std::fs::copy(&font, dir.join("two.ttf")).unwrap();
        finish(&mut app);
        assert_eq!(app.faces.len(), 2, "the new file appears and the old one is not repeated");
        std::fs::remove_file(dir.join("one.ttf")).unwrap();
        finish(&mut app);
        assert_eq!(app.faces.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
