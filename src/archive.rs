//! Listing and extracting the fonts inside zip, rar and 7z archives.
//! Archives are untrusted input: only font entries are written, entry names are reduced to their
//! base name (never joined with the entry path), and the limits count what is actually written,
//! not what the header claims.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use crate::notice::{Fix, Notice, file_name};
use crate::platform;
use crate::scan;

/// At most this many font entries are extracted from one archive.
const MAX_FONT_ENTRIES: u64 = 2000;
/// At most this many unpacked bytes are written for one archive.
const MAX_UNPACKED_BYTES: u64 = 500 * 1024 * 1024; // 500 MB

/// zip, rar or 7z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    Rar,
    SevenZ,
}

/// zip / rar / 7z by extension, case-insensitive; anything else is not an archive FontCraft opens.
pub fn format_of(path: &Path) -> Option<Format> {
    let ext = path.extension().and_then(OsStr::to_str).map(str::to_ascii_lowercase)?;
    match ext.as_str() {
        "zip" => Some(Format::Zip),
        "rar" => Some(Format::Rar),
        "7z" => Some(Format::SevenZ),
        _ => None,
    }
}

/// The result of extracting an archive's fonts.
#[allow(dead_code)] // the derived `Debug` is only used by tests' panic output
#[derive(Debug)]
pub struct Extraction {
    /// `<app data>/extracted/<sha256 of path, size and mtime>/`, holding the font files.
    pub folder: PathBuf,
    /// The extracted font files, ready to be scanned.
    pub fonts: Vec<PathBuf>,
    /// True when the folder already existed and the archive was not read again.
    pub already_done: bool,
}

/// Why an archive can't be listed or extracted.
#[derive(Debug)]
pub enum Error {
    /// No per-user data folder on this machine.
    NoDataDir,
    /// Not a zip, rar or 7z file.
    NotAnArchive(PathBuf),
    /// The archive or one of its entries can't be read.
    Io(PathBuf, std::io::Error),
    /// The archive is damaged or uses a feature FontCraft can't read.
    Damaged(PathBuf, String),
    /// The archive or an entry in it is password-protected; FontCraft never asks for passwords.
    PasswordProtected(PathBuf),
    /// An archive limit was hit: see the message.
    LimitExceeded(String),
}

impl Error {
    /// What to tell the person about `archive`.
    pub fn notice(&self, archive: &Path) -> Notice {
        let name = file_name(archive);
        let details = Fix::Details(self.to_string());
        match self {
            Error::PasswordProtected(_) => Notice::with(format!("{name} has a password, so it was skipped. Unpack it yourself, then add the folder."), Fix::AddFolder),
            Error::LimitExceeded(_) => Notice::with(format!("{name} is too large to unpack here. Unpack it yourself, then add the folder."), Fix::AddFolder),
            Error::Damaged(..) => Notice::with(format!("{name} couldn’t be opened. It may be damaged. Try downloading it again."), details),
            _ => Notice::with(format!("{name} couldn’t be opened."), details),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoDataDir => write!(f, "FontCraft has no per-user data folder"),
            Error::NotAnArchive(path) => {
                write!(f, "{} is not a zip, rar or 7z archive", path.display())
            }
            Error::Io(path, e) => write!(f, "can't read {}: {e}", path.display()),
            Error::Damaged(path, msg) => {
                write!(f, "{} is damaged or can't be read: {msg}", path.display())
            }
            Error::PasswordProtected(path) => {
                write!(f, "{} is password-protected and was skipped", path.display())
            }
            Error::LimitExceeded(msg) => write!(f, "archive is too large: {msg}"),
        }
    }
}

/// Extracts every font entry of `archive` into FontCraft's extracted folder and returns it.
/// The archive is only read: never modified or deleted. A folder that already exists means the
/// archive was extracted before (same path, size and modified time), so nothing is written again
/// and the archive is not read a second time.
pub fn extract_fonts(archive: &Path) -> Result<Extraction, Error> {
    // Tests never touch the person's own data folder.
    let data_dir = if cfg!(test) {
        std::env::temp_dir().join(format!("fontcraft-test-data-{}", process::id()))
    } else {
        platform::app_data_dir().ok_or(Error::NoDataDir)?
    };
    extract_fonts_into(archive, &data_dir)
}

/// Same as [`extract_fonts`], but writes into `data_dir/extracted` so tests can point it at a
/// temp folder.
pub(crate) fn extract_fonts_into(
    archive: &Path,
    data_dir: &Path,
) -> Result<Extraction, Error> {
    let kind = format_of(archive).ok_or_else(|| Error::NotAnArchive(archive.to_path_buf()))?;
    let meta = fs::metadata(archive).map_err(|e| Error::Io(archive.to_path_buf(), e))?;
    let hash = archive_hash(archive, &meta);
    let root = data_dir.join("extracted");
    let final_dir = root.join(&hash);
    if final_dir.is_dir() {
        let fonts = collect_fonts_in(&final_dir)?;
        return Ok(Extraction {
            folder: final_dir,
            fonts,
            already_done: true,
        });
    }
    // Unique per call: two threads may unpack the same archive at once.
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    let temp = root.join(format!(".fontcraft-temp-{hash}-{}-{call}", process::id()));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).map_err(|e| Error::Io(temp.clone(), e))?;
    let mut fonts = Vec::new();
    let mut used = HashSet::new();
    let mut stats = Stats::default();
    let mut sink = Sink {
        temp: &temp,
        fonts: &mut fonts,
        used: &mut used,
        stats: &mut stats,
    };
    let result = match kind {
        Format::Zip => read_zip(archive, &mut sink),
        Format::Rar => read_rar(archive, &mut sink),
        Format::SevenZ => read_seven_z(archive, &mut sink),
    };
    match result {
        Ok(()) => {
            if let Err(e) = fs::rename(&temp, &final_dir) {
                let _ = fs::remove_dir_all(&temp);
                if !final_dir.is_dir() {
                    return Err(Error::Io(final_dir, e));
                }
            }
            let fonts = sink
                .fonts
                .iter()
                .map(|p| final_dir.join(p.file_name().unwrap()))
                .collect();
            Ok(Extraction {
                folder: final_dir,
                fonts,
                already_done: false,
            })
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&temp);
            Err(e)
        }
    }
}

fn archive_hash(archive: &Path, meta: &Metadata) -> String {
    let mut hasher = Sha256::new();
    hasher.update(archive.to_string_lossy().as_bytes());
    hasher.update(&meta.len().to_le_bytes());
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    hasher.update(&mtime.to_le_bytes());
    hex_encode(&hasher.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn collect_fonts_in(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut fonts = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| Error::Io(dir.to_path_buf(), e))? {
        let entry = entry.map_err(|e| Error::Io(dir.to_path_buf(), e))?;
        let path = entry.path();
        if path.is_file() && scan::is_font_file(&path) {
            fonts.push(path);
        }
    }
    fonts.sort();
    Ok(fonts)
}

#[derive(Default)]
struct Stats {
    entries: u64,
    bytes: u64,
}

/// Writes one font entry into the temp folder, enforcing the limits on what is actually written.
struct Sink<'a> {
    temp: &'a Path,
    fonts: &'a mut Vec<PathBuf>,
    used: &'a mut HashSet<String>,
    stats: &'a mut Stats,
}

impl Sink<'_> {
    /// Streams one entry to disk, never reading more than the limit still allows.
    fn write_font(&mut self, name: &str, source: &mut dyn Read) -> Result<(), Error> {
        if self.stats.entries >= MAX_FONT_ENTRIES {
            return Err(Error::LimitExceeded(format!("more than {MAX_FONT_ENTRIES} font entries")));
        }
        let path = self.temp.join(unique_name(name, self.used));
        let mut file = fs::File::create(&path).map_err(|e| Error::Io(path.clone(), e))?;
        let left = MAX_UNPACKED_BYTES - self.stats.bytes;
        let written =
            std::io::copy(&mut source.take(left + 1), &mut file).map_err(|e| Error::Io(path.clone(), e))?;
        if written > left {
            return Err(too_big());
        }
        self.stats.entries += 1;
        self.stats.bytes += written;
        self.fonts.push(path);
        Ok(())
    }
}

fn too_big() -> Error {
    Error::LimitExceeded(format!("more than {MAX_UNPACKED_BYTES} bytes unpacked"))
}

/// The name an entry is written under: base name only, made safe for every file system.
/// Directory parts, drive letters and `..` are dropped; Windows reserved names (`CON`, `NUL`,
/// `COM1` …) get a `_` prefix. Collisions are numbered by [`unique_name`].
fn safe_name(entry: &str) -> String {
    let base = entry
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .unwrap_or("")
        .trim_end_matches(|c| c == '.' || c == ' ');
    // `:` would make `C:x.ttf` leave the output folder on Windows, or write a hidden stream.
    let base: String =
        base.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let base = base.as_str();
    if base.is_empty() {
        return "font.ttf".to_owned();
    }
    let (stem, ext) = match base.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, Some(ext)),
        _ => (base, None),
    };
    let stem = if is_windows_reserved(stem) {
        format!("_{stem}")
    } else {
        stem.to_owned()
    };
    match ext {
        Some(ext) => format!("{stem}.{ext}"),
        None => stem,
    }
}

/// True for the DOS device names that can't be used as file names on Windows (any extension).
fn is_windows_reserved(stem: &str) -> bool {
    let upper = stem.split('.').next().unwrap_or(stem).trim_end().to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if upper.len() == 4 {
        if let Some(digit) = upper.get(3..) {
            if upper.starts_with("COM") || upper.starts_with("LPT") {
                if let Ok(n) = digit.parse::<u32>() {
                    return (1..=9).contains(&n);
                }
            }
        }
    }
    false
}

/// `name` unless it was already used; otherwise `stem-1.ext`, `stem-2.ext` … until unused.
/// The uniqueness key ignores case on Windows, where `FOO.TTF` and `foo.ttf` are the same file.
fn unique_name(name: &str, used: &mut HashSet<String>) -> String {
    let key = key_of(name);
    if used.insert(key.clone()) {
        return name.to_owned();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, Some(ext)),
        _ => (name, None),
    };
    let mut n = 1u64;
    loop {
        let candidate = match &ext {
            Some(ext) => format!("{stem}-{n}.{ext}"),
            None => format!("{stem}-{n}"),
        };
        if used.insert(key_of(&candidate)) {
            return candidate;
        }
        n += 1;
    }
}

#[cfg(windows)]
fn key_of(name: &str) -> String {
    name.to_ascii_lowercase()
}
#[cfg(not(windows))]
fn key_of(name: &str) -> String {
    name.to_owned()
}

fn read_zip(archive: &Path, sink: &mut Sink<'_>) -> Result<(), Error> {
    let file = File::open(archive).map_err(|e| Error::Io(archive.to_path_buf(), e))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| Error::Damaged(archive.to_path_buf(), e.to_string()))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| zip_error(archive, e))?;
        if entry.encrypted() {
            return Err(Error::PasswordProtected(archive.to_path_buf()));
        }
        let name = entry
            .name()
            .map_err(|e| Error::Damaged(archive.to_path_buf(), e.to_string()))?;
        let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
        if entry.is_dir() || !scan::is_font_file(Path::new(&name)) {
            continue;
        }
        sink.write_font(&safe_name(&name), &mut entry)?;
    }
    Ok(())
}

/// A zip error on an entry we can't decrypt is a password-protected archive; anything else is
/// damage. Entry names that aren't valid UTF-8 are read lossily, so a name error means damage.
fn zip_error(archive: &Path, e: zip::result::ZipError) -> Error {
    let msg = e.to_string();
    if msg.to_ascii_lowercase().contains("password") {
        Error::PasswordProtected(archive.to_path_buf())
    } else {
        Error::Damaged(archive.to_path_buf(), msg)
    }
}

fn read_rar(archive: &Path, sink: &mut Sink<'_>) -> Result<(), Error> {
    let mut rar = unrar::Archive::new(archive)
        .open_for_processing()
        .map_err(|e| rar_error(archive, e))?;
    loop {
        let entry = match rar.read_header().map_err(|e| rar_error(archive, e))? {
            Some(entry) => entry,
            None => break,
        };
        let header = entry.entry();
        if header.is_directory() {
            rar = entry.skip().map_err(|e| rar_error(archive, e))?;
            continue;
        }
        let name = header
            .filename
            .to_string_lossy()
            .chars()
            .filter(|c| *c != '\u{0}')
            .collect::<String>();
        if !scan::is_font_file(Path::new(&name)) {
            rar = entry.skip().map_err(|e| rar_error(archive, e))?;
            continue;
        }
        if header.is_encrypted() {
            return Err(Error::PasswordProtected(archive.to_path_buf()));
        }
        // shortcut: unrar returns a whole entry in memory, so the size is checked from the header
        // first; switch to unrar's chunked callback if a lying header ever matters.
        if header.unpacked_size > MAX_UNPACKED_BYTES - sink.stats.bytes {
            return Err(too_big());
        }
        let (bytes, next) = entry.read().map_err(|e| rar_error(archive, e))?;
        rar = next;
        sink.write_font(&safe_name(&name), &mut bytes.as_slice())?;
    }
    Ok(())
}

fn rar_error(archive: &Path, e: unrar::error::UnrarError) -> Error {
    if matches!(
        e.code,
        unrar::error::Code::MissingPassword | unrar::error::Code::BadPassword
    ) {
        return Error::PasswordProtected(archive.to_path_buf());
    }
    Error::Damaged(archive.to_path_buf(), e.to_string())
}

fn read_seven_z(archive: &Path, sink: &mut Sink<'_>) -> Result<(), Error> {
    let mut seven_z = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty())
        .map_err(|e| seven_z_error(archive, e))?;
    let mut refused = None;
    seven_z
        .for_each_entries(|entry, reader| {
            let name = entry.name();
            if !entry.is_directory() && scan::is_font_file(Path::new(name)) {
                if let Err(e) = sink.write_font(&safe_name(name), reader) {
                    refused = Some(e);
                    return Ok(false);
                }
            }
            // Solid archives share one stream: whatever is left must be read before the next entry.
            std::io::copy(reader, &mut std::io::sink())
                .map_err(|e| sevenz_rust2::Error::Io(e, "read".into()))?;
            Ok(true)
        })
        .map_err(|e| seven_z_error(archive, e))?;
    refused.map_or(Ok(()), Err)
}

fn seven_z_error(archive: &Path, e: sevenz_rust2::Error) -> Error {
    if matches!(e, sevenz_rust2::Error::PasswordRequired) {
        return Error::PasswordProtected(archive.to_path_buf());
    }
    Error::Damaged(archive.to_path_buf(), e.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
    }

    /// A temp data folder, pointed at by APPDATA on Windows so `extract_fonts` writes there.
    /// A fresh temp data folder per test thread (tests run in parallel).
    fn temp_data_dir() -> PathBuf {
        let thread = format!("{:?}", std::thread::current().id());
        let dir = std::env::temp_dir().join(format!("fontcraft-archive-test-{}-{}", std::process::id(), thread));
        let _ = fs::remove_dir_all(&dir);
        dir.join("FontCraft")
    }

    fn font_names(extraction: &Extraction) -> Vec<String> {
        let mut names: Vec<String> = extraction
            .fonts
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn content_of(path: &Path) -> Vec<u8> {
        fs::read(path).unwrap()
    }

    #[test]
    fn safe_name_drops_the_path_and_keeps_the_base_name() {
        assert_eq!(safe_name("folder/نص.ttf"), "نص.ttf");
        assert_eq!(safe_name("d:\\..\\evil.ttf"), "evil.ttf");
        assert_eq!(safe_name("../CON.ttf"), "_CON.ttf");
        assert_eq!(safe_name("AUX.ttf"), "_AUX.ttf");
        assert_eq!(safe_name("notes.ttf."), "notes.ttf");
        assert_eq!(safe_name("plain.ttf"), "plain.ttf");
        assert_eq!(safe_name("C:evil.ttf"), "C_evil.ttf");
        assert_eq!(safe_name("a.ttf:b.ttf"), "a.ttf_b.ttf");
        assert_eq!(safe_name("con.x.ttf"), "_con.x.ttf");
    }

    #[test]
    fn collisions_are_numbered() {
        let mut used = HashSet::new();
        assert_eq!(unique_name("a.ttf", &mut used), "a.ttf");
        assert_eq!(unique_name("a.ttf", &mut used), "a-1.ttf");
        assert_eq!(unique_name("a-1.ttf", &mut used), "a-1-1.ttf");
        assert_eq!(unique_name("noextension", &mut used), "noextension");
        assert_eq!(unique_name("noextension", &mut used), "noextension-1");
    }

    #[test]
    fn zip_extracts_only_fonts_with_base_names() {
        let _data = temp_data_dir();
        let archive = fixtures().join("fonts.zip");
        let before = fs::read(&archive).unwrap();
        let extraction = extract_fonts_into(&archive, &_data).unwrap();
        assert!(!extraction.already_done);
        assert_eq!(
            font_names(&extraction),
            [
                "A.ttf", "B.ttf", "_AUX.ttf", "_CON.ttf", "alpha-1.ttf", "alpha.ttf", "evil.ttf",
                "نص عربي.ttf", "نص.ttf",
            ]
        );
        // Every extracted file holds what the archive held, under the output folder only.
        for path in &extraction.fonts {
            assert!(path.starts_with(&_data.join("extracted")));
            assert_eq!(content_of(path), b"font content");
        }
        // The archive itself is untouched.
        assert_eq!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn seven_z_extracts_only_fonts_with_base_names() {
        let _data = temp_data_dir();
        let archive = fixtures().join("fonts.7z");
        let extraction = extract_fonts_into(&archive, &_data).unwrap();
        assert!(!extraction.already_done);
        assert_eq!(
            font_names(&extraction),
            ["x-1.ttf", "x.ttf", "نص-1.ttf", "نص.ttf"]
        );
        assert!(extraction.fonts.iter().all(|p| !content_of(p).is_empty()));
    }

    #[test]
    fn rar_without_fonts_extracts_nothing() {
        let _data = temp_data_dir();
        let extraction = extract_fonts_into(&fixtures().join("version.rar"), &_data).unwrap();
        assert!(extraction.fonts.is_empty());
        assert!(extraction.folder.parent().unwrap().ends_with("extracted"));
    }

    #[test]
    fn dotdot_entries_stay_inside_the_output_folder() {
        let _data = temp_data_dir();
        let extraction = extract_fonts_into(&fixtures().join("fonts.zip"), &_data).unwrap();
        let evil = extraction
            .fonts
            .iter()
            .find(|p| p.file_name().unwrap() == "evil.ttf")
            .expect("evil.ttf must be written under its base name only");
        assert!(!evil.as_os_str().to_string_lossy().contains(".."));
        assert!(evil.starts_with(&_data.join("extracted")));
    }

    #[test]
    fn reserved_names_get_an_underscore() {
        let _data = temp_data_dir();
        let extraction = extract_fonts_into(&fixtures().join("fonts.zip"), &_data).unwrap();
        assert!(extraction.fonts.iter().any(|p| p.file_name().unwrap() == "_CON.ttf"));
        assert!(extraction.fonts.iter().any(|p| p.file_name().unwrap() == "_AUX.ttf"));
    }

    #[test]
    fn too_many_font_entries_is_refused_after_the_limit() {
        let _data = temp_data_dir();
        let dir = std::env::temp_dir().join(format!("fontcraft-many-{}-{}", std::process::id(), 1));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("many.zip");
        make_zip(&archive, (0..2001).map(|i| format!("f{i:04}.ttf")), b"x");
        let err = extract_fonts_into(&archive, &_data).unwrap_err();
        assert!(matches!(err, Error::LimitExceeded(_)));
        assert!(err.to_string().contains("2000"), "{err}");
        let extracted = _data.join("extracted");
        assert!(!extracted.is_dir() || fs::read_dir(&extracted).unwrap().next().is_none());
    }

    #[test]
    fn more_than_500_mb_unpacked_is_refused_on_actual_bytes() {
        let _data = temp_data_dir();
        let dir = std::env::temp_dir().join(format!("fontcraft-big-{}-{}", std::process::id(), 2));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("big.zip");
        // Deflates to almost nothing, but unpacks past the 500 MB limit.
        make_zip(&archive, ["huge.ttf".to_owned()], &vec![0u8; (MAX_UNPACKED_BYTES + 1) as usize]);
        let err = extract_fonts_into(&archive, &_data).unwrap_err();
        assert!(matches!(err, Error::LimitExceeded(_)));
        assert!(err.to_string().contains("bytes unpacked"), "{err}");
        let extracted = _data.join("extracted");
        assert!(!extracted.is_dir() || fs::read_dir(&extracted).unwrap().next().is_none());
    }

    #[test]
    fn damaged_archive_is_an_error_not_a_panic() {
        let _data = temp_data_dir();
        let mut bytes = fs::read(&fixtures().join("fonts.zip")).unwrap();
        bytes.truncate(bytes.len() / 2);
        let dir = std::env::temp_dir().join(format!("fontcraft-damaged-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("damaged.zip");
        fs::write(&archive, &bytes).unwrap();
        let err = extract_fonts_into(&archive, &_data).unwrap_err();
        assert!(matches!(err, Error::Damaged(..)), "{err}");
    }

    #[test]
    fn password_protected_zip_is_an_error_not_a_panic() {
        let _data = temp_data_dir();
        let err = extract_fonts_into(&fixtures().join("password.zip"), &_data).unwrap_err();
        assert!(matches!(err, Error::PasswordProtected(..)), "{err}");
        // Nothing was left behind in the extracted folder.
        let extracted = _data.join("extracted");
        assert!(!extracted.is_dir() || fs::read_dir(&extracted).unwrap().next().is_none());
    }

    #[test]
    fn an_extracted_folder_is_not_extracted_a_second_time() {
        let _data = temp_data_dir();
        let archive = fixtures().join("fonts.zip");
        let first = extract_fonts_into(&archive, &_data).unwrap();
        assert!(!first.already_done);
        let second = extract_fonts_into(&archive, &_data).unwrap();
        assert!(second.already_done);
        assert_eq!(font_names(&first), font_names(&second));
    }

    #[test]
    fn different_mtime_gets_a_different_folder() {
        let _data = temp_data_dir();
        let dir = std::env::temp_dir().join(format!("fontcraft-mtime-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let original = fixtures().join("fonts.zip");
        let copy = dir.join("fonts copy.zip");
        fs::copy(&original, &copy).unwrap();
        let first = extract_fonts_into(&copy, &_data).unwrap();
        // Set the time by hand: the folder key counts whole seconds, and a rewrite can land in the same one.
        let later = fs::metadata(&copy).unwrap().modified().unwrap() + std::time::Duration::from_secs(2);
        fs::File::options().write(true).open(&copy).unwrap().set_modified(later).unwrap();
        let second = extract_fonts_into(&copy, &_data).unwrap();
        assert_ne!(first.folder, second.folder);
        // Same path, size and mtime means "already extracted".
        let third = extract_fonts_into(&copy, &_data).unwrap();
        assert!(third.already_done);
        assert_eq!(second.folder, third.folder);
    }

    fn make_zip(archive: &Path, names: impl IntoIterator<Item = String>, content: &[u8]) {
        let mut writer = zip::write::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::FileOptions::<()>::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for name in names {
            writer.start_file(name, options).unwrap();
            writer.write_all(content).unwrap();
        }
        let bytes = writer.finish().unwrap().into_inner();
        fs::write(archive, &bytes).unwrap();
    }
}
