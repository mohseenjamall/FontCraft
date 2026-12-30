//! Finds font files and reads their family / style names (no rendering here).
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub struct Face {
    pub path: PathBuf,
    pub index: u32,
    pub family: String,
    pub style: String,
    pub weight: u16,
    pub italic: bool,
    /// Index into samples::SCRIPTS: the writing system its default sample uses.
    pub script: u8,
    /// Every script the face supports (bit `i` = `samples::SCRIPTS[i]`), for collections and the preview filter.
    pub scripts: u16,
    /// Has an `fvar` table (adjustable weight, width and so on).
    pub variable: bool,
    /// Lowest and highest weight of a variable font with a weight axis.
    pub wght: Option<(u16, u16)>,
    pub source: usize,
}

impl Face {
    /// Unique id used as the egui font name.
    pub fn key(&self) -> String {
        format!("{}#{}", self.path.display(), self.index)
    }
}

const EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// True when the path has a font extension, ignoring case.
pub fn is_font_file(path: &Path) -> bool {
    // `._name.otf` is macOS metadata that travels inside zips and copied folders, not a font.
    if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._")) {
        return false;
    }
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Walks every folder (recursively) and sends each face it can read.
/// Files are split across threads because reading big CJK fonts dominates the time.
pub fn scan(folders: Vec<(usize, PathBuf)>, tx: Sender<Face>) {
    let mut files = Vec::new();
    for (source, dir) in &folders {
        collect_files(dir, *source, &mut files);
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let chunk = files.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for part in files.chunks(chunk) {
            let tx = tx.clone();
            s.spawn(move || {
                for (source, path) in part {
                    for face in faces_in_file(path, *source) {
                        if tx.send(face).is_err() {
                            return; // window closed
                        }
                    }
                }
            });
        }
    });
}

fn collect_files(dir: &Path, source: usize, out: &mut Vec<(usize, PathBuf)>) {
    collect_skipping(dir, source, out, Path::new(&crate::activate::key()));
}

/// `collect_files` that ignores the folder `skip` (FontCraft's links folder: those fonts are
/// listed from their originals, so scanning the links would list each one twice).
fn collect_skipping(dir: &Path, source: usize, out: &mut Vec<(usize, PathBuf)>, skip: &Path) {
    if dir.is_file() {
        out.push((source, dir.to_path_buf()));
        return;
    }
    walk(dir, source, out, &mut HashSet::new(), skip);
}

/// Recursive walk; `seen` holds canonical dirs so symlink loops end instead of recursing forever.
fn walk(dir: &Path, source: usize, out: &mut Vec<(usize, PathBuf)>, seen: &mut HashSet<PathBuf>, skip: &Path) {
    let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !seen.insert(real) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path != skip {
                walk(&path, source, out, seen, skip);
            }
        } else if is_font_file(&path) {
            out.push((source, path));
        } else if crate::archive::format_of(&path).is_some() {
            match crate::archive::extract_fonts(&path) {
                Ok(extraction) => {
                    for font in extraction.fonts {
                        out.push((source, font));
                    }
                }
                // A damaged or password-protected archive in a folder is skipped quietly; the
                // scan keeps going. Dropped or picked archives report through `added.rs` instead.
                Err(e) => eprintln!("FontCraft: skipping archive {}: {e}", path.display()),
            }
        }
    }
}

fn faces_in_file(path: &Path, source: usize) -> Vec<Face> {
    let Ok(data) = std::fs::read(path) else { return Vec::new() };
    let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
    (0..count)
        .filter_map(|index| {
            let face = ttf_parser::Face::parse(&data, index).ok()?;
            let family = name(&face, 16).or_else(|| name(&face, 1))?;
            let style = name(&face, 17).or_else(|| name(&face, 2)).unwrap_or_else(|| "Regular".into());
            Some(Face {
                path: path.to_path_buf(),
                index,
                family,
                style,
                weight: face.weight().to_number(),
                italic: face.is_italic(),
                script: crate::samples::script_of(|c| face.glyph_index(c).is_some_and(|g| g.0 != 0)),
                scripts: crate::samples::script_mask(|c| face.glyph_index(c).is_some_and(|g| g.0 != 0)),
                variable: face.is_variable(),
                wght: face
                    .variation_axes()
                    .into_iter()
                    .find(|a| a.tag == ttf_parser::Tag::from_bytes(b"wght"))
                    .map(|a| (a.min_value.ceil() as u16, a.max_value.floor() as u16)),
                source,
            })
        })
        .collect()
}

/// The family of the face in this file with this PostScript name.
pub fn family_of(path: &Path, postscript: &str) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    (0..ttf_parser::fonts_in_collection(&data).unwrap_or(1)).find_map(|index| {
        let face = ttf_parser::Face::parse(&data, index).ok()?;
        (name(&face, 6)? == postscript).then(|| name(&face, 16).or_else(|| name(&face, 1)))?
    })
}

/// Reads one name-table entry, preferring US English.
fn name(face: &ttf_parser::Face, id: u16) -> Option<String> {
    let mut fallback = None;
    for n in face.names().into_iter().filter(|n| n.name_id == id) {
        if let Some(s) = n.to_string().filter(|s| !s.trim().is_empty()) {
            if n.language_id == 0x409 {
                return Some(s);
            }
            fallback.get_or_insert(s);
        }
    }
    fallback
}

/// Folders the system loads fonts from: (label, path).
pub fn system_folders() -> Vec<(String, PathBuf)> {
    let system = crate::platform::system_font_dirs().into_iter().map(|p| ("System".to_string(), p));
    let user = crate::platform::user_fonts_dir().map(|p| ("Installed by you".to_string(), p));
    system.chain(user).collect()
}

/// Font files FontBase turned on from anywhere on disk. Its native add-on (registerFonts,
/// 0x180001200) writes each one to the current user's font registry key as
/// "<name> (FontBase)\n" = <file path>, after AddFontResourceW.
#[cfg(windows)]
pub fn fontbase_activated() -> Vec<PathBuf> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts")
    else {
        return Vec::new();
    };
    key.enum_values()
        .flatten()
        .filter(|(name, _)| name.contains(" (FontBase)"))
        .filter_map(|(name, _)| key.get_value::<String, _>(&name).ok())
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect()
}

/// Original files behind FontCraft's links, so a font linked from an unscanned folder stays listed.
#[cfg(not(windows))]
pub fn fontbase_activated() -> Vec<PathBuf> {
    crate::activate::read_active(&crate::activate::key()).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn reads_names_from_a_system_font() {
        let (_, dir) = system_folders().into_iter().next().expect("windows fonts folder");
        let faces = faces_in_file(&dir.join("arial.ttf"), 0);
        assert!(faces.iter().any(|f| f.family == "Arial" && f.weight == 400 && !f.italic));
    }

    #[cfg(windows)]
    #[test]
    fn family_of_matches_the_postscript_name() {
        let (_, dir) = system_folders().into_iter().next().expect("windows fonts folder");
        assert_eq!(family_of(&dir.join("arial.ttf"), "ArialMT"), Some("Arial".into()));
        assert_eq!(family_of(&dir.join("arial.ttf"), "Other"), None);
    }

    #[test]
    fn recognises_font_extensions_ignoring_case() {
        for path in ["a.ttf", "b.OTF", "c.ttc", "d.Otc", "خط.ttf"] {
            assert!(is_font_file(Path::new(path)), "{path}");
        }
        for path in ["a.txt", "font", "font.ttf.bak", "__MACOSX/._a.otf", "خط"] {
            assert!(!is_font_file(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn scan_skips_the_links_folder() {
        let root = std::env::temp_dir().join(format!("fontcraft_skip_{}", std::process::id()));
        let links = root.join("FontCraft");
        std::fs::create_dir_all(&links).unwrap();
        std::fs::write(root.join("a.ttf"), b"x").unwrap();
        std::fs::write(links.join("a-1234.ttf"), b"x").unwrap();
        let mut out = Vec::new();
        collect_skipping(&root, 0, &mut out, &links);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(out.len(), 1);
        assert!(out[0].1.ends_with("a.ttf"));
    }

    #[test]
    fn scan_extracts_fonts_from_an_archive_in_the_folder() {
        let root = std::env::temp_dir().join(format!("fontcraft-scan-root-{:?}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fonts.zip"),
            root.join("fonts.zip"),
        )
        .unwrap();
        let mut out = Vec::new();
        collect_files(&root, 0, &mut out);
        let _ = std::fs::remove_dir_all(&root);
        let names: Vec<_> = out.iter().map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        // Every font in the archive is listed under the folder's source, base name only.
        assert_eq!(out.len(), 9, "{names:?}");
        assert!(out.iter().all(|(s, _)| *s == 0));
        assert!(names.iter().any(|n| n == "نص عربي.ttf"));
        assert!(names.iter().any(|n| n == "_CON.ttf"));
        assert!(names.iter().any(|n| n == "evil.ttf"));
        assert!(!names.iter().any(|n| n.contains('\\') || n.contains('/') || n.contains("..")));
        // Extracted fonts are real files that can be turned on and off like any other file.
        for (_, path) in &out {
            assert!(path.is_file());
        }
    }

    #[cfg(unix)]
    #[test]
    fn scan_finishes_on_symlink_loop() {
        let root = std::env::temp_dir().join(format!("fontcraft_loop_{}", std::process::id()));
        let fonts = root.join("fonts");
        std::fs::create_dir_all(&fonts).unwrap();
        std::fs::write(fonts.join("a.ttf"), b"not a font").unwrap();
        std::os::unix::fs::symlink(&root, fonts.join("loop")).unwrap();

        let mut out = Vec::new();
        collect_files(&fonts, 0, &mut out);
        let _ = std::fs::remove_dir_all(&root);

        assert_eq!(out.len(), 1);
        assert!(out[0].1.ends_with("a.ttf"));
    }
}
