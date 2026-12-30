//! Reads FontBase's folders, collections and favorites, only ever reading its files.
//!
//! FontBase keeps them in Chromium's IndexedDB: a LevelDB (`.log` and `.ldb` files) holding values
//! in V8's serialization, with big values in separate `.blob` files. Only what is needed to find
//! four values is parsed here, and values are told apart by their shape, not their keys.
//! Anything unexpected is skipped, never trusted: every read is bounds-checked.
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use eframe::egui::{self, FontId, RichText, Stroke};

use crate::app::FontApp;
use crate::theme::{self, color, radius, size, space};
use crate::toast::Toast;
use crate::widgets;

/// What can be brought over.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// Top-level folders that still exist.
    pub folders: Vec<PathBuf>,
    /// Fonts lying directly in FontBase's own folder.
    pub files: Vec<PathBuf>,
    /// Collections and Favorites: name and member family names.
    pub groups: Vec<(String, Vec<String>)>,
}

/// FontBase's data folder, when it has one (Windows only).
pub fn data_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("FontBase").join("IndexedDB");
    (cfg!(windows) && dir.join("file__0.indexeddb.leveldb").is_dir()).then_some(dir)
}

pub fn read(dir: &Path) -> Result<Found, String> {
    let mut values = Vec::new();
    // Blobs oldest first, so a newer one of the same kind wins.
    let mut blobs = Vec::new();
    files_under(&dir.join("file__0.indexeddb.blob"), 3, &mut blobs);
    blobs.sort_by_key(|p| p.file_name().and_then(|n| u64::from_str_radix(&n.to_string_lossy(), 16).ok()));
    for path in blobs {
        values.extend(std::fs::read(path).ok().and_then(|b| value(&b)));
    }
    for (key, (_, stored)) in leveldb(&dir.join("file__0.indexeddb.leveldb"))? {
        let Some(stored) = stored else { continue };
        if key.starts_with(&[0, 1, 1, 1]) {
            // An IndexedDB record: a version number, then the value.
            let mut at = Cursor(&stored, 0);
            if at.varint().is_some() {
                values.extend(value(&stored[at.1..]));
            }
        }
    }
    interpret(&values)
}

fn interpret(values: &[Val]) -> Result<Found, String> {
    let (mut root, mut collections, mut folders, mut paths) = (None, None, None, None);
    for v in values {
        let Val::Object(map) = v else { continue };
        if let Some(r) = v.str("rootFolder") {
            root = Some(PathBuf::from(r));
        }
        let all = |keys: &[&str]| !map.is_empty() && map.values().all(|e| keys.iter().all(|k| e.get(k).is_some()));
        if all(&["query", "name"]) {
            collections = Some(map);
        } else if all(&["virtual", "path"]) {
            folders = Some(map);
        } else if all(&["fileName", "path", "id"]) {
            paths = Some(map);
        }
    }
    let (Some(root), Some(collections)) = (root, collections) else {
        return Err("FontBase's data couldn't be read. Nothing was changed.".into());
    };
    // FontBase writes "/Name" for places inside its own folder.
    let full = |stored: &str| {
        let rest = stored.trim_start_matches('/');
        let own = Path::new(rest);
        if own.is_absolute() { own.components().collect::<PathBuf>() } else { root.join(own).components().collect() }
    };

    let mut found = Found::default();
    for folder in folders.into_iter().flat_map(|m| m.values()) {
        let real = folder.get("virtual") == Some(&Val::Bool(false)) && folder.str("type") != Some("webfonts");
        // Subfolders come with their top folder.
        if let Some(path) = folder.str("path").filter(|_| real && folder.str("parent").is_none()) {
            let path = full(path);
            // Empty ones are leftovers (a "7zE…" folder from dragging out of 7-Zip).
            if std::fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_some()) {
                found.folders.push(path);
            }
        }
    }
    // PostScript name to every file carrying it.
    let mut files_of: HashMap<&str, Vec<PathBuf>> = HashMap::new();
    for entry in paths.into_iter().flat_map(|m| m.values()) {
        let (Some(id), Some(stored)) = (entry.str("id"), entry.str("path")) else { continue };
        let path = full(stored);
        if !path.is_file() || !crate::scan::is_font_file(&path) {
            continue;
        }
        if path.parent() == Some(root.components().collect::<PathBuf>().as_path()) {
            found.files.push(path.clone());
        }
        files_of.entry(id).or_default().push(path);
    }
    found.folders.sort();
    found.files.sort();

    for c in collections.values() {
        let (Some(name), kind) = (c.str("name"), c.str("type")) else { continue };
        let Some(Val::Array(ids)) = c.get("query").and_then(|q| q.get("ids")) else { continue };
        // "default" ones are All, Recent and so on; an unused Favorites is not worth a collection.
        if kind == Some("default") || (kind == Some("favorites") && ids.is_empty()) {
            continue;
        }
        // shortcut: member files are read on the UI thread, move to a thread if huge collections stall it.
        let mut families: Vec<String> = ids
            .iter()
            .filter_map(|id| {
                let Val::String(id) = id else { return None };
                files_of.get(id.as_str())?.iter().find_map(|p| crate::scan::family_of(p, id))
            })
            .collect();
        families.sort();
        families.dedup();
        found.groups.push((name.to_owned(), families));
    }
    found.groups.sort();
    Ok(found)
}

impl FontApp {
    /// The part of `found` that is not here yet, so importing twice adds nothing.
    fn not_yet_imported(&self, found: &Found) -> Found {
        let key = crate::activate::norm;
        Found {
            folders: found.folders.iter().filter(|f| !self.sources.iter().any(|(_, p)| key(p) == key(f))).cloned().collect(),
            files: found.files.iter().filter(|f| !self.added_files.iter().any(|p| key(p) == key(f))).cloned().collect(),
            groups: found.groups.iter().filter(|(name, families)| self.mine.missing(name, families) != Some(0)).cloned().collect(),
        }
    }

    fn import_fontbase(&mut self, new: Found) {
        for folder in new.folders {
            self.add_folder(folder);
        }
        if !new.files.is_empty() {
            self.add_files(new.files);
        }
        for (name, families) in &new.groups {
            self.mine.merge(name, families);
        }
        if let Err(e) = self.mine.save() {
            self.notice = Some(e);
        }
        self.set_source(None);
        self.refresh_counts();
    }

    /// Says what an import would bring and changes nothing until "Import".
    pub(crate) fn fontbase_dialog(&mut self, ctx: &egui::Context) {
        let Some(offer) = &self.fontbase_offer else { return };
        let new = offer.as_ref().map(|found| self.not_yet_imported(found));
        let nothing = new.as_ref().is_ok_and(|n| *n == Found::default());
        let (mut import, mut again, mut close) = (false, false, false);
        let title = match &new {
            Err(_) => "FontBase couldn’t be read",
            Ok(_) if nothing => "Nothing new to import",
            Ok(_) => "Import from FontBase",
        };
        close |= widgets::dialog(ctx, "fontbase", title, 400.0, |ui| {
            let corner = ui.max_rect().right_top() + egui::vec2(-8.0, 12.0);
            close |= widgets::close(ui, ui.scope_id().with("close import"), corner, "Close").clicked();
            let say = |ui: &mut egui::Ui, text: &str| drop(ui.label(RichText::new(text).color(color::ink_dim())));
            match &new {
                Err(_) => say(ui, "Close FontBase and try again."),
                Ok(_) if nothing => say(ui, "Everything in FontBase is already here."),
                Ok(new) => {
                    say(ui, "This is what FontBase has and FontCraft doesn’t. Importing doesn’t change FontBase.");
                    ui.add_space(space::M);
                    totals(ui, new);
                    if !new.groups.is_empty() {
                        ui.add_space(space::M);
                        collections(ui, &new.groups);
                    }
                }
            }
            ui.add_space(space::L);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| match &new {
                Err(_) => {
                    again = widgets::primary_button(ui, "Try again").clicked();
                    close |= widgets::paper_button(ui, "Close").clicked();
                }
                Ok(_) if nothing => close |= widgets::primary_button(ui, "Done").clicked(),
                Ok(_) => {
                    import = widgets::primary_button(ui, "Import").clicked();
                    close |= widgets::paper_button(ui, "Cancel").clicked();
                }
            });
        });
        if import && let Ok(new) = new {
            let text = imported(new.folders.len(), new.files.len(), new.groups.len());
            self.import_fontbase(new);
            if self.notice.is_none() {
                self.toast = Some(Toast::new(text));
            }
        }
        if again {
            self.fontbase_offer = self.fontbase_data.as_deref().map(read);
        } else if import || close {
            self.fontbase_offer = None;
        }
    }
}

/// "Imported 3 folders, 1 font and 4 collections", leaving out what there was none of.
fn imported(folders: usize, files: usize, groups: usize) -> String {
    let parts: Vec<String> = [(folders, "folder"), (files, "font"), (groups, "collection")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| counted(n, what))
        .collect();
    match parts.as_slice() {
        [start @ .., last] if !start.is_empty() => format!("Imported {} and {last}", start.join(", ")),
        _ => format!("Imported {}", parts.concat()),
    }
}

fn counted(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Three numbers side by side.
fn totals(ui: &mut egui::Ui, new: &Found) {
    let gap = space::S;
    let width = (ui.available_width() - 2.0 * gap) / 3.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 64.0), egui::Sense::hover());
    let parts = [(new.folders.len(), "folder"), (new.files.len(), "single font"), (new.groups.len(), "collection")];
    for (i, (n, what)) in parts.into_iter().enumerate() {
        let at = rect.min + egui::vec2(i as f32 * (width + gap), 0.0);
        let cell = egui::Rect::from_min_size(at, egui::vec2(width, rect.height()));
        ui.painter().rect_stroke(cell, radius::CONTROL, Stroke::new(1.0, color::POPUP_LINE), egui::StrokeKind::Inside);
        let what = format!("{what}{}", if n == 1 { "" } else { "s" });
        ui.painter().text(at + egui::vec2(12.0, 10.0), egui::Align2::LEFT_TOP, n, FontId::new(20.0, theme::medium()), color::ink());
        ui.painter().text(at + egui::vec2(12.0, 36.0), egui::Align2::LEFT_TOP, what, FontId::proportional(size::META), color::ink_dim());
    }
}

/// The collections by name, each with its number of fonts.
fn collections(ui: &mut egui::Ui, groups: &[(String, Vec<String>)]) {
    egui::Frame::NONE.stroke(Stroke::new(1.0, color::POPUP_LINE)).corner_radius(radius::CONTROL).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
            for (name, families) in groups {
                ui.horizontal(|ui| {
                    ui.set_min_height(26.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(families.len().to_string()).font(FontId::monospace(size::META)).color(color::ink_dim()));
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(name).color(color::ink())).truncate());
                        });
                    });
                });
            }
        });
    });
}

fn files_under(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_file() {
            out.push(path);
        } else if depth > 0 {
            files_under(&path, depth - 1, out);
        }
    }
}

// --- LevelDB ---

struct Cursor<'a>(&'a [u8], usize);

impl<'a> Cursor<'a> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.0.get(self.1)?;
        self.1 += 1;
        Some(b)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.0.get(self.1..self.1.checked_add(n)?)?;
        self.1 += n;
        Some(s)
    }

    fn varint(&mut self) -> Option<u64> {
        let mut out = 0;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            out |= u64::from(b & 127) << shift;
            if b < 128 {
                return Some(out);
            }
        }
        None
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = usize::try_from(self.varint()?).ok()?;
        self.take(n)
    }
}

/// Newest write per key: sequence number and value (`None` once deleted).
type Records = BTreeMap<Vec<u8>, (u64, Option<Vec<u8>>)>;

fn put(records: &mut Records, key: &[u8], seq: u64, value: Option<&[u8]>) {
    if records.get(key).is_none_or(|(old, _)| *old <= seq) {
        records.insert(key.to_vec(), (seq, value.map(<[u8]>::to_vec)));
    }
}

fn leveldb(dir: &Path) -> Result<Records, String> {
    let mut records = Records::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("FontBase's data couldn't be opened: {e}"))?;
    for path in entries.flatten().map(|e| e.path()) {
        let kind = path.extension().and_then(|e| e.to_str());
        if !matches!(kind, Some("ldb" | "log")) {
            continue;
        }
        // FontBase may delete a file while we look; the rest is still worth reading.
        let Ok(data) = std::fs::read(&path) else { continue };
        if kind == Some("ldb") {
            let _ = table(&data, &mut records);
        } else {
            log(&data, &mut records);
        }
    }
    Ok(records)
}

/// One block of a table file, unpacked: `size` bytes at `offset`, then a compression byte.
fn block(file: &[u8], handle: &mut Cursor) -> Option<Vec<u8>> {
    let (offset, size) = (usize::try_from(handle.varint()?).ok()?, usize::try_from(handle.varint()?).ok()?);
    let end = offset.checked_add(size)?;
    let raw = file.get(offset..end)?;
    match file.get(end)? {
        0 => Some(raw.to_vec()),
        1 => unsnap(raw),
        _ => None,
    }
}

/// The entries of a block; keys share a prefix with the one before.
fn entries(block: &[u8], mut each: impl FnMut(&[u8], &[u8])) -> Option<()> {
    let restarts = u32::from_le_bytes(block.get(block.len().checked_sub(4)?..)?.try_into().ok()?) as usize;
    let end = block.len().checked_sub(restarts.checked_add(1)?.checked_mul(4)?)?;
    let mut at = Cursor(&block[..end], 0);
    let mut key = Vec::new();
    while at.1 < end {
        let (shared, new, len) = (at.varint()?, at.varint()?, at.varint()?);
        key.truncate(usize::try_from(shared).ok()?);
        key.extend_from_slice(at.take(usize::try_from(new).ok()?)?);
        each(&key, at.take(usize::try_from(len).ok()?)?);
    }
    Some(())
}

fn table(file: &[u8], records: &mut Records) -> Option<()> {
    // The 48-byte footer starts with the handles of the meta index and the index.
    let mut footer = Cursor(file.get(file.len().checked_sub(48)?..)?, 0);
    footer.varint()?;
    footer.varint()?;
    let index = block(file, &mut footer)?;
    entries(&index, |_, handle| {
        if let Some(data) = block(file, &mut Cursor(handle, 0)) {
            entries(&data, |key, value| {
                // The last 8 bytes of a table key are the sequence number and "written or deleted".
                let Some((user, tail)) = key.split_last_chunk::<8>() else { return };
                let tail = u64::from_le_bytes(*tail);
                put(records, user, tail >> 8, (tail & 255 != 0).then_some(value));
            });
        }
    })
}

/// A write-ahead log: records split over 32 KiB blocks, each record a batch of writes.
fn log(file: &[u8], records: &mut Records) {
    let mut batch = Vec::new();
    for chunk in file.chunks(32 * 1024) {
        let mut at = Cursor(chunk, 0);
        while let Some(header) = at.take(7) {
            let len = u16::from_le_bytes([header[4], header[5]]) as usize;
            let kind = header[6];
            let Some(data) = at.take(len) else { break };
            if matches!(kind, 1 | 2) {
                batch.clear();
            }
            batch.extend_from_slice(data);
            if matches!(kind, 1 | 4) {
                let _ = writes(&batch, records);
            }
        }
    }
}

fn writes(batch: &[u8], records: &mut Records) -> Option<()> {
    let mut at = Cursor(batch, 0);
    let seq = u64::from_le_bytes(at.take(8)?.try_into().ok()?);
    let count = u32::from_le_bytes(at.take(4)?.try_into().ok()?);
    for i in 0..u64::from(count) {
        let written = at.byte()? != 0;
        let key = at.bytes()?;
        let value = if written { Some(at.bytes()?) } else { None };
        put(records, key, seq.saturating_add(i), value);
    }
    Some(())
}

fn unsnap(data: &[u8]) -> Option<Vec<u8>> {
    // The claimed size is checked before anything is allocated.
    (snap::raw::decompress_len(data).ok()? <= 64 << 20).then(|| snap::raw::Decoder::new().decompress_vec(data).ok())?
}

// --- V8 serialization ---

#[derive(Debug, PartialEq)]
enum Val {
    String(String),
    Bool(bool),
    Object(BTreeMap<String, Val>),
    Array(Vec<Val>),
    Other,
}

impl Val {
    fn get(&self, key: &str) -> Option<&Val> {
        match self {
            Val::Object(map) => map.get(key),
            _ => None,
        }
    }

    fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Val::String(s)) => Some(s),
            _ => None,
        }
    }
}

/// A stored value: Chromium's wrapper (maybe Snappy-packed), then V8's own header.
fn value(stored: &[u8]) -> Option<Val> {
    let unpacked;
    let data = match stored.strip_prefix(&[0xff, 0x11, 0x02]) {
        Some(packed) => {
            unpacked = unsnap(packed)?;
            &unpacked[..]
        }
        None => stored,
    };
    let start = data.get(..data.len().min(32))?.windows(2).position(|w| w[0] == 0xff && (0x0d..=0x0f).contains(&w[1]))?;
    parse(&mut Cursor(data, start + 2), 0)
}

fn parse(at: &mut Cursor, depth: u8) -> Option<Val> {
    let mut tag = at.byte()?;
    while tag == 0 {
        tag = at.byte()?; // padding
    }
    let depth = depth.checked_add(1).filter(|d| *d < 32)?;
    Some(match tag {
        b'"' => Val::String(at.bytes()?.iter().map(|&b| char::from(b)).collect()),
        b'S' => Val::String(String::from_utf8_lossy(at.bytes()?).into_owned()),
        b'c' => {
            let units: Vec<u16> = at.bytes()?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            Val::String(String::from_utf16_lossy(&units))
        }
        b'T' => Val::Bool(true),
        b'F' => Val::Bool(false),
        b'_' | b'0' | b'-' => Val::Other,
        b'I' | b'U' | b'^' => {
            at.varint()?;
            Val::Other
        }
        b'N' | b'D' => {
            at.take(8)?;
            Val::Other
        }
        b'o' => {
            let map = properties(at, b'{', depth)?;
            at.varint()?;
            Val::Object(map)
        }
        b'A' => {
            let len = at.varint()?;
            let mut items = Vec::new();
            for _ in 0..len {
                items.push(parse(at, depth)?);
            }
            properties(at, b'$', depth)?;
            at.varint()?;
            at.varint()?;
            Val::Array(items)
        }
        b'a' => {
            at.varint()?;
            let map = properties(at, b'@', depth)?;
            at.varint()?;
            at.varint()?;
            Val::Array(map.into_values().collect())
        }
        _ => return None,
    })
}

/// Key and value pairs up to the `end` tag, which is consumed.
fn properties(at: &mut Cursor, end: u8, depth: u8) -> Option<BTreeMap<String, Val>> {
    let mut map = BTreeMap::new();
    loop {
        match *at.0.get(at.1)? {
            0 => at.1 += 1,
            t if t == end => {
                at.1 += 1;
                return Some(map);
            }
            _ => {
                // A key that is a number (not a string) is read and dropped with its value.
                let key = parse(at, depth)?;
                let val = parse(at, depth)?;
                if let Val::String(key) = key {
                    map.insert(key, val);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut n: usize, out: &mut Vec<u8>) {
        while n >= 128 {
            out.push(n as u8 | 128);
            n >>= 7;
        }
        out.push(n as u8);
    }

    fn string(s: &str) -> Vec<u8> {
        let units: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut out = vec![b'c'];
        varint(units.len(), &mut out);
        out.extend(units);
        out
    }

    fn object(fields: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![b'o'];
        for (k, v) in fields {
            out.extend(string(k));
            out.extend(v);
        }
        out.push(b'{');
        varint(fields.len(), &mut out);
        out
    }

    fn array(items: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![b'A'];
        varint(items.len(), &mut out);
        out.extend(items.concat());
        out.push(b'$');
        varint(0, &mut out);
        varint(items.len(), &mut out);
        out
    }

    fn stored(body: Vec<u8>) -> Vec<u8> {
        [vec![0xff, 0x0f], body].concat()
    }

    /// A log file holding one write per value, as IndexedDB data records.
    fn log_file(values: &[Vec<u8>]) -> Vec<u8> {
        let mut file = Vec::new();
        for (i, v) in values.iter().enumerate() {
            let mut batch = (i as u64 + 1).to_le_bytes().to_vec();
            batch.extend(1u32.to_le_bytes());
            batch.extend([1, 5, 0, 1, 1, 1, i as u8]);
            varint(v.len() + 1, &mut batch);
            batch.push(1); // the record's version number
            batch.extend(v);
            file.extend([0; 4]); // checksum, unchecked
            file.extend((batch.len() as u16).to_le_bytes());
            file.push(1);
            file.extend(batch);
        }
        file
    }

    #[test]
    fn the_import_is_summed_up_in_words() {
        assert_eq!(imported(3, 12, 4), "Imported 3 folders, 12 fonts and 4 collections");
        assert_eq!(imported(0, 1, 2), "Imported 1 font and 2 collections");
        assert_eq!(imported(1, 0, 0), "Imported 1 folder");
    }

    #[test]
    fn reads_folders_collections_and_favorites_from_made_up_data() {
        let base = std::env::temp_dir().join(format!("fontcraft_fb_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (data, root) = (base.join("IndexedDB"), base.join("FontBase"));
        let db = data.join("file__0.indexeddb.leveldb");
        let blobs = data.join("file__0.indexeddb.blob/1/00");
        for dir in [&db, &blobs, &root.join("مجلد"), &root.join("empty")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(root.join("loose.ttf"), b"not a real font").unwrap();
        std::fs::write(root.join("مجلد/a.ttf"), b"not a real font").unwrap();

        let text = |s: &str| string(s);
        let collection = |name: &str, kind: &str, ids: &[&str]| {
            let ids: Vec<_> = ids.iter().map(|i| string(i)).collect();
            object(&[("name", text(name)), ("type", text(kind)), ("query", object(&[("ids", array(&ids))]))])
        };
        let folder = |path: &str, virt: u8| object(&[("path", text(path)), ("virtual", vec![virt])]);
        let settings = stored(object(&[("rootFolder", text(&root.to_string_lossy()))]));
        let collections = stored(object(&[
            ("ALL", collection("All", "default", &[])),
            ("FAVORITES", collection("Favorites", "favorites", &[])),
            ("x", collection("تجربة", "", &["Missing-Regular"])),
        ]));
        std::fs::write(db.join("000001.log"), log_file(&[settings, collections])).unwrap();
        let folders = stored(object(&[
            ("a", folder("/مجلد", b'F')),
            ("b", folder("/gone", b'F')),
            ("c", folder("/virtual", b'T')),
            ("d", folder("/empty", b'F')),
        ]));
        let packed = snap::raw::Encoder::new().compress_vec(&folders).unwrap();
        std::fs::write(blobs.join("a"), [vec![0xff, 0x11, 0x02], packed].concat()).unwrap();
        let paths = stored(object(&[(
            "/loose.ttf",
            object(&[("id", text("Loose")), ("path", text("/loose.ttf")), ("fileName", text("loose.ttf"))]),
        )]));
        std::fs::write(blobs.join("b"), paths).unwrap();

        let found = read(&data).unwrap();
        assert_eq!(found.folders, [root.join("مجلد")]);
        assert_eq!(found.files, [root.join("loose.ttf")]);
        assert_eq!(found.groups, [("تجربة".to_string(), Vec::new())]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn data_that_is_not_fontbase_is_an_error_not_a_panic() {
        let dir = std::env::temp_dir().join(format!("fontcraft_fbbad_{}", std::process::id()));
        let db = dir.join("file__0.indexeddb.leveldb");
        std::fs::create_dir_all(&db).unwrap();
        std::fs::write(db.join("1.ldb"), vec![0xff; 100]).unwrap();
        std::fs::write(db.join("2.log"), vec![0xab; 40_000]).unwrap();
        assert!(read(&dir).is_err());
        for junk in [&[0xff, 0x0f, b'o'][..], &[0xff, 0x0f, b'A', 0xff, 0xff, 0xff, 0x7f]] {
            assert_eq!(value(junk), None);
        }
        assert_eq!(value(&[vec![0xff, 0x0f], b"A\x01".repeat(1000)].concat()), None, "deep nesting stops");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_import_adds_nothing_and_merges_by_name() {
        let mut app = FontApp::for_test(1, Vec::new());
        app.mine.merge("Favorites", &["Arial".into()]);
        let found = Found {
            groups: vec![("favorites".into(), vec!["Arial".into(), "Tahoma".into()]), ("New".into(), Vec::new())],
            ..Found::default()
        };
        let new = app.not_yet_imported(&found);
        assert_eq!(new, found);
        app.import_fontbase(new);
        assert_eq!(app.mine.groups.len(), 2, "same name in another case is one collection");
        assert_eq!(app.mine.groups[0].families.len(), 2);
        assert_eq!(app.not_yet_imported(&found), Found::default());
    }

    /// `cargo test real_fontbase -- --ignored --nocapture` on a machine with FontBase.
    #[test]
    #[ignore]
    fn real_fontbase() {
        let found = read(&data_dir().expect("FontBase data")).unwrap();
        println!("{found:#?}");
    }
}
