//! Single font files the person added: the saved list, the built-in "Added files" source,
//! and taking a family off that list again. Files themselves are never copied or deleted.
//! Zip, rar and 7z archives are unpacked on a background thread and their font files are added
//! the same way. Archives and font files are never modified or deleted.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::app::{Family, FontApp, group};

/// The built-in source for font files added one by one.
pub const LABEL: &str = "Added files";
/// Shown when a picked or dropped path is neither a font file nor an archive.
pub const NON_FONT_NOTICE: &str = "Only .ttf, .otf, .ttc and .otc files and .zip, .rar and .7z archives can be added";

/// What one background archive extraction delivers back to the window.
pub(crate) enum ArchiveImport {
    Done(PathBuf, Vec<PathBuf>),
    Failed(PathBuf, String),
}

pub(crate) type ArchiveChannel = (Sender<ArchiveImport>, Receiver<ArchiveImport>);

/// True when the two paths name the same file, using FontCraft's key rules.
fn same(a: &Path, b: &Path) -> bool {
    crate::activate::norm(a) == crate::activate::norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_extraction_results_update_added_files_and_notice() {
        let mut app = crate::app::FontApp::for_test(1, Vec::new());
        let (tx, rx) = channel();
        tx.send(ArchiveImport::Done(
            PathBuf::from("whatever.zip"),
            vec![PathBuf::from("a.ttf"), PathBuf::from("b.ttf")],
        ))
        .unwrap();
        app.archive_import = Some((tx, rx));
        app.receive_archives();
        assert_eq!(
            app.added_files,
            vec![PathBuf::from("a.ttf"), PathBuf::from("b.ttf")]
        );
        assert!(app.notice.is_none());

        let (tx, rx) = channel();
        tx.send(ArchiveImport::Failed(
            PathBuf::from("locked.zip"),
            "is password-protected and was skipped".into(),
        ))
        .unwrap();
        app.archive_import = Some((tx, rx));
        app.receive_archives();
        assert!(app
            .notice
            .is_some_and(|n| n.contains("locked.zip") && n.contains("password-protected")));
    }
}

impl FontApp {
    /// Adds font files without adding their folder. Archives are unpacked on a background thread
    /// and their fonts arrive through [`FontApp::receive_archives`]. Non-font, non-archive paths
    /// are skipped and reported; repeats are ignored. Saves the list and scans only the new files.
    pub(crate) fn add_files(&mut self, paths: Vec<PathBuf>) {
        let mut rejected = false;
        let mut new: Vec<PathBuf> = Vec::new();
        let mut retry = Vec::new();
        let mut archives = Vec::new();
        let unreadable = self.unreadable_added();
        for path in paths {
            if crate::archive::format_of(&path).is_some() {
                archives.push(path);
            } else if !crate::scan::is_font_file(&path) {
                rejected = true;
            } else if unreadable.iter().any(|saved| same(saved, &path)) {
                retry.push(path); // picked again, e.g. the drive is back: read it again
            } else if !self.added_files.iter().any(|saved| same(saved, &path))
                && !new.iter().any(|saved: &PathBuf| same(saved, &path))
            {
                new.push(path);
            }
        }
        self.notice = rejected.then(|| NON_FONT_NOTICE.to_owned());
        if !new.is_empty() {
            self.added_files.extend(new.iter().cloned());
            crate::store::write_files(&self.added_store, &self.added_files);
        }
        new.extend(retry);
        if !new.is_empty() {
            self.scan.start(new.into_iter().map(|p| (self.added_source, p)).collect());
            self.scan_done = false;
        }
        if !archives.is_empty() {
            self.extract_archives(archives);
        }
        // Select the source only when it has something to show (an invalid drop keeps the view).
        if !self.added_files.is_empty() {
            self.set_source(Some(self.added_source));
        }
    }

    /// Unpacks `archives` on background threads; results are delivered through `archive_import`.
    fn extract_archives(&mut self, archives: Vec<PathBuf>) {
        // One channel for the app's life, so a second drop does not lose the first one's results.
        let (tx, _) = self.archive_import.get_or_insert_with(channel);
        for archive in archives {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let item = match crate::archive::extract_fonts(&archive) {
                    Ok(extracted) => ArchiveImport::Done(archive, extracted.fonts),
                    Err(e) => ArchiveImport::Failed(archive, e.to_string()),
                };
                let _ = tx.send(item);
            });
        }
    }

    /// Fonts and errors delivered by the archive extraction threads. Replaces `notice` on failure
    /// so the person sees which archive could not be unpacked.
    pub(crate) fn receive_archives(&mut self) {
        let Some((_, rx)) = &self.archive_import else { return };
        let mut new: Vec<PathBuf> = Vec::new();
        for item in rx.try_iter().collect::<Vec<_>>() {
            match item {
                ArchiveImport::Done(archive, fonts) => {
                    if fonts.is_empty() {
                        self.notice = Some(format!("No fonts found in {}", archive.display()));
                    }
                    for font in fonts {
                        let duplicate = self
                            .added_files
                            .iter()
                            .any(|saved| same(saved, &font))
                            || new.iter().any(|saved| same(saved, &font));
                        if !duplicate {
                            new.push(font);
                        }
                    }
                }
                ArchiveImport::Failed(archive, message) => {
                    self.notice = Some(format!("{} couldn't be extracted: {message}", archive.display()));
                }
            }
        }
        if new.is_empty() {
            return;
        }
        self.added_files.extend(new.iter().cloned());
        crate::store::write_files(&self.added_store, &self.added_files);
        self.scan
            .start(new.into_iter().map(|p| (self.added_source, p)).collect());
        self.scan_done = false;
        if !self.added_files.is_empty() {
            self.set_source(Some(self.added_source));
        }
    }

    /// Paths behind `fam` that are saved as added files (even when the same file is also
    /// reached through a scanned folder).
    fn added_paths(&self, fam: &Family) -> Vec<PathBuf> {
        let name = fam.name.to_lowercase();
        let mut paths: Vec<PathBuf> = Vec::new();
        // `self.faces`, not `fam.faces`: grouping drops copies, and the added one may be among them.
        for f in self.faces.iter().filter(|f| f.family.to_lowercase() == name) {
            let added = f.source == self.added_source || self.added_files.iter().any(|saved| same(saved, &f.path));
            if added && !paths.iter().any(|p| same(p, &f.path)) {
                paths.push(f.path.clone());
            }
        }
        paths
    }

    /// Whether the details panel can offer "Remove from list" for this family.
    pub(crate) fn can_remove_added(&self, fam: &Family) -> bool {
        self.scan_done && !self.added_paths(fam).is_empty()
    }

    /// A folder source that also scans `path`, so the file can stay listed through it.
    fn folder_source(&self, path: &Path) -> Option<usize> {
        let path = crate::activate::norm(path);
        self.sources.iter().enumerate().find_map(|(i, (_, dir))| {
            (!dir.as_os_str().is_empty() && i != self.added_source && path.starts_with(crate::activate::norm(dir)))
                .then_some(i)
        })
    }

    /// Takes a family's added files off the saved list and out of view. Other sources keep
    /// showing the same file, and nothing on disk is touched.
    pub(crate) fn remove_added_family(&mut self, name: &str) {
        if !self.scan_done {
            return;
        }
        let Some(fam) = self.families.iter().find(|f| f.name == name) else { return };
        let paths = self.added_paths(fam);
        if paths.is_empty() {
            return;
        }
        // A file that also lives in a scanned folder stays listed through that folder, even
        // when the scan grouped the face under "Added files" first.
        let covered: Vec<(PathBuf, usize)> =
            paths.iter().filter_map(|path| self.folder_source(path).map(|source| (path.clone(), source))).collect();
        let mut from_folder = Vec::new();
        self.added_files.retain(|saved| !paths.iter().any(|path| same(saved, path)));
        self.faces.retain(|f| {
            let gone = f.source == self.added_source && paths.iter().any(|path| same(path, &f.path));
            if gone && let Some((_, source)) = covered.iter().find(|(path, _)| same(path, &f.path)) {
                let mut kept = f.clone();
                kept.source = *source;
                from_folder.push(kept);
            }
            !gone
        });
        self.faces.extend(from_folder);
        self.families = group(&self.faces);
        self.refresh_counts();
        crate::store::write_files(&self.added_store, &self.added_files);
        if self.source == Some(self.added_source) && self.added_files.is_empty() {
            self.source = None;
        }
        if self.selected.as_ref().is_some_and(|name| !self.families.iter().any(|f| &f.name == name)) {
            self.selected = None;
            self.selected_face = 0;
        }
    }

    /// Saved files with nothing in view (corrupt, or on a drive that is not there). They stay
    /// saved until the person removes them, so unplugging a drive forgets nothing.
    pub(crate) fn unreadable_added(&self) -> Vec<PathBuf> {
        if !self.scan_done {
            return Vec::new();
        }
        let seen: std::collections::HashSet<PathBuf> = self.faces.iter().map(|f| crate::activate::norm(&f.path)).collect();
        self.added_files.iter().filter(|path| !seen.contains(&crate::activate::norm(path))).cloned().collect()
    }

    /// Takes the unreadable files off the saved list, on the person's request.
    pub(crate) fn forget_unreadable_added(&mut self) {
        let gone = self.unreadable_added();
        self.added_files.retain(|saved| !gone.iter().any(|path| same(saved, path)));
        crate::store::write_files(&self.added_store, &self.added_files);
        if self.source == Some(self.added_source) && self.added_files.is_empty() {
            self.source = None;
        }
    }
}
