//! Single font files the person added: the saved list, the built-in "Added files" source,
//! and taking a family off that list again. Files themselves are never copied or deleted.
use std::path::{Path, PathBuf};

use crate::app::{Family, FontApp, group};

/// The built-in source for font files added one by one.
pub const LABEL: &str = "Added files";
/// Shown when a picked or dropped path is not a font file.
pub const NON_FONT_NOTICE: &str = "Only .ttf, .otf, .ttc and .otc files can be added";

/// True when the two paths name the same file, using FontCraft's key rules.
fn same(a: &Path, b: &Path) -> bool {
    crate::activate::norm(a) == crate::activate::norm(b)
}

impl FontApp {
    /// Adds font files without adding their folder. Non-font paths are skipped and reported;
    /// repeats are ignored. Saves the list and scans only the new files.
    pub(crate) fn add_files(&mut self, paths: Vec<PathBuf>) {
        let mut rejected = false;
        let mut new = Vec::new();
        let mut retry = Vec::new();
        let unreadable = self.unreadable_added();
        for path in paths {
            if !crate::scan::is_font_file(&path) {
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
        // Select the source only when it has something to show (an invalid drop keeps the view).
        if !self.added_files.is_empty() {
            self.set_source(Some(self.added_source));
        }
    }

    /// Paths behind `fam` that are saved as added files (even when the same file is also
    /// reached through a scanned folder).
    fn added_paths(&self, fam: &Family) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> =
            fam.faces.iter().filter(|f| f.source == self.added_source).map(|f| f.path.clone()).collect();
        for path in fam.files() {
            if self.added_files.iter().any(|saved| same(saved, &path)) && !paths.iter().any(|p| same(p, &path)) {
                paths.push(path);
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
