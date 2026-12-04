//! The person's own collections: named sets of font families, saved in a TSV file.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::platform;

/// A named group of font families (stored lowercased).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub families: BTreeSet<String>,
}

/// The person's collections file and its in-memory state.
pub struct Mine {
    pub groups: Vec<Group>,
    #[allow(dead_code)] // used by task 3/4/5
    path: PathBuf,
    #[allow(dead_code)] // used by task 3/4/5
    read_only: bool,
}

impl Mine {
    /// Loads collections from `path`. A missing file yields an empty `Mine`.
    /// An unreadable file yields an empty `Mine` with `read_only = true`.
    pub fn load(path: PathBuf) -> Self {
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Self {
                    groups: Vec::new(),
                    path,
                    read_only: false,
                };
            }
            Err(_) => {
                return Self {
                    groups: Vec::new(),
                    path,
                    read_only: true,
                };
            }
        };

        let mut groups: Vec<Group> = Vec::new();
        for line in content.lines() {
            let Some((coll, fam)) = line.split_once('\t') else {
                continue;
            };
            let coll = sanitize_name(coll);
            if coll.is_empty() {
                continue;
            }
            // Names that differ only in case are one collection, so nothing is lost on the next save.
            let i = position(&groups, &coll).unwrap_or_else(|| {
                groups.push(Group { name: coll, families: BTreeSet::new() });
                groups.len() - 1
            });
            if !fam.is_empty() {
                groups[i].families.insert(fam.to_lowercase());
            }
        }

        Self {
            groups,
            path,
            read_only: false,
        }
    }

    /// Saves collections to `path` via a temp file. Returns an error if `read_only` or write fails.
    /// An empty path (used in tests) saves nothing and returns Ok.
    #[allow(dead_code)] // used by task 3/4/5
    pub fn save(&self) -> Result<(), String> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        if self.read_only {
            return Err("collections.tsv can't be read, so it was left untouched".into());
        }

        let mut lines: Vec<String> = Vec::new();
        for group in &self.groups {
            if group.families.is_empty() {
                lines.push(format!("{}\t", group.name));
            } else {
                for fam in &group.families {
                    lines.push(format!("{}\t{}", group.name, fam));
                }
            }
        }
        let text = lines.join("\n");

        let tmp_path = self.path.with_extension("tsv.tmp");
        std::fs::create_dir_all(self.path.parent().unwrap_or_else(|| Path::new("")))
            .map_err(|e| format!("could not create folder: {e}"))?;
        std::fs::write(&tmp_path, text).map_err(|e| format!("could not write collections: {e}"))?;
        std::fs::rename(&tmp_path, &self.path).map_err(|e| format!("could not save collections: {e}"))?;

        Ok(())
    }

    /// Creates a new collection with `name`. Returns the index on success, or an error message.
    #[allow(dead_code)] // used by task 3/4/5
    pub fn create(&mut self, name: &str) -> Result<usize, String> {
        let name = sanitize_name(name);
        if name.is_empty() {
            return Err("A collection name can't be empty".into());
        }
        if position(&self.groups, &name).is_some() {
            return Err("A collection with this name already exists".into());
        }
        let idx = self.groups.len();
        self.groups.push(Group {
            name,
            families: BTreeSet::new(),
        });
        Ok(idx)
    }

    /// Renames the collection at index `i` to `name`.
    #[allow(dead_code)] // used by task 3/4/5
    pub fn rename(&mut self, i: usize, name: &str) -> Result<(), String> {
        if i >= self.groups.len() {
            return Err("Collection not found".into());
        }
        let name = sanitize_name(name);
        if name.is_empty() {
            return Err("A collection name can't be empty".into());
        }
        if position(&self.groups, &name).is_some_and(|j| j != i) {
            return Err("A collection with this name already exists".into());
        }
        self.groups[i].name = name;
        Ok(())
    }

    /// Deletes the collection at index `i`.
    #[allow(dead_code)] // used by task 3/4/5
    pub fn delete(&mut self, i: usize) {
        if i < self.groups.len() {
            self.groups.remove(i);
        }
    }

    /// Toggles `family` (lowercased) in the collection at index `i`.
    #[allow(dead_code)] // used by task 3/4/5
    pub fn toggle_member(&mut self, i: usize, family: &str) {
        if i >= self.groups.len() {
            return;
        }
        let family = family.to_lowercase();
        let group = &mut self.groups[i];
        if group.families.contains(&family) {
            group.families.remove(&family);
        } else {
            group.families.insert(family);
        }
    }

    /// Returns true if `family` (case-insensitive) is in the collection at index `i`.
    pub fn contains(&self, i: usize, family: &str) -> bool {
        if i >= self.groups.len() {
            return false;
        }
        self.groups[i].families.contains(&family.to_lowercase())
    }

    /// Returns the default path for the collections file.
    #[allow(dead_code)] // used by task 3
    pub fn default_path() -> PathBuf {
        platform::app_data_dir()
            .map(|d| d.join("collections.tsv"))
            .unwrap_or_default()
    }
}

/// The collection with this name, ignoring case in any script.
fn position(groups: &[Group], name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    groups.iter().position(|g| g.name.to_lowercase() == name)
}

/// Strips control characters and trims whitespace.
fn sanitize_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("fontcraft_mine_{}_{}", name, std::process::id()))
    }

    #[test]
    fn round_trip_with_arabic_and_empty_collection() {
        let dir = temp_path("roundtrip");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("collections.tsv");

        let mut mine = Mine::load(path.clone());
        let idx = mine.create("مجموعة").unwrap();
        mine.toggle_member(idx, "Amiri");
        mine.toggle_member(idx, "Scheherazade");
        mine.save().unwrap();

        // Add an empty collection
        let _empty_idx = mine.create("Empty").unwrap();
        mine.save().unwrap();

        let loaded = Mine::load(path);
        assert_eq!(loaded.groups.len(), 2);
        assert_eq!(loaded.groups[0].name, "مجموعة");
        assert!(loaded.contains(0, "Amiri"));
        assert!(loaded.contains(0, "scheherazade"));
        assert!(!loaded.contains(0, "NotThere"));
        assert_eq!(loaded.groups[1].name, "Empty");
        assert!(loaded.groups[1].families.is_empty());
        assert!(!loaded.contains(1, "Anything"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_loads_empty() {
        let path = temp_path("missing").join("collections.tsv");
        let mine = Mine::load(path);
        assert!(mine.groups.is_empty());
        assert!(!mine.read_only);
    }

    #[test]
    fn invalid_utf8_file_stays_byte_for_byte_after_save_attempt() {
        let dir = temp_path("invalid_utf8");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("collections.tsv");

        // Write invalid UTF-8
        fs::write(&path, b"valid\tfamily\xff\xfe").unwrap();

        // Load should treat as unreadable and mark read_only
        let mine = Mine::load(path.clone());
        assert!(mine.read_only);
        assert!(mine.groups.is_empty());

        // Save attempt should fail and not overwrite the file
        let err = mine.save().unwrap_err();
        assert!(err.contains("can't be read"));

        // File should be unchanged
        let content = fs::read(&path).unwrap();
        assert_eq!(content, b"valid\tfamily\xff\xfe");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_and_empty_names_are_errors() {
        let mut mine = Mine::load(PathBuf::new());

        // Empty name
        assert!(mine.create("").is_err());
        assert!(mine.create("   ").is_err());
        assert!(mine.create("\t\n").is_err());

        // Valid name
        mine.create("First").unwrap();

        // Duplicate (case-insensitive)
        assert!(mine.create("first").is_err());
        assert!(mine.create("FIRST").is_err());
        assert!(mine.create("First ").is_err()); // trailing space trimmed

        // Another valid name
        mine.create("Second").unwrap();
        mine.create("Été").unwrap();
        assert!(mine.create("été").is_err());
        assert!(mine.rename(0, "ÉTÉ").is_err());
        mine.delete(2);
        assert_eq!(mine.groups.len(), 2);
    }

    #[test]
    fn tab_and_newline_stripped_from_name() {
        let mut mine = Mine::load(PathBuf::new());
        mine.create("Name\tWith\tTabs").unwrap();
        assert_eq!(mine.groups[0].name, "NameWithTabs");

        let mut mine2 = Mine::load(PathBuf::new());
        mine2.create("Name\nWith\nNewlines").unwrap();
        assert_eq!(mine2.groups[0].name, "NameWithNewlines");

        let mut mine3 = Mine::load(PathBuf::new());
        mine3.create("  Spaces  ").unwrap();
        assert_eq!(mine3.groups[0].name, "Spaces");
    }

    #[test]
    fn membership_ignores_case() {
        let mut mine = Mine::load(PathBuf::new());
        let idx = mine.create("Test").unwrap();
        mine.toggle_member(idx, "Roboto");
        mine.toggle_member(idx, "ROBOTO"); // Should remove (toggle)
        assert!(!mine.contains(idx, "roboto"));
        assert!(!mine.contains(idx, "ROBOTO"));
        assert!(!mine.contains(idx, "Roboto"));

        mine.toggle_member(idx, "Open Sans");
        assert!(mine.contains(idx, "open sans"));
        assert!(mine.contains(idx, "OPEN SANS"));
        assert!(mine.contains(idx, "Open Sans"));
    }

    #[test]
    fn save_empty_path_does_nothing() {
        let mut mine = Mine::load(PathBuf::new());
        mine.create("Test").unwrap();
        // Should not panic or error
        mine.save().unwrap();
    }

    #[test]
    fn read_only_prevents_save() {
        let dir = temp_path("readonly");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("collections.tsv");

        // Create an unreadable file (by removing read permissions on Windows this may not work,
        // but we simulate by creating a file and then making the parent dir read-only)
        // Instead, we test the read_only flag directly
        let mut mine = Mine::load(path);
        mine.read_only = true;
        let err = mine.save().unwrap_err();
        assert_eq!(err, "collections.tsv can't be read, so it was left untouched");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_repairs_index() {
        let mut mine = Mine::load(PathBuf::new());
        mine.create("A").unwrap();
        mine.create("B").unwrap();
        mine.create("C").unwrap();
        assert_eq!(mine.groups.len(), 3);

        mine.delete(1); // Delete B
        assert_eq!(mine.groups.len(), 2);
        assert_eq!(mine.groups[0].name, "A");
        assert_eq!(mine.groups[1].name, "C");

        // Delete out of bounds does nothing
        mine.delete(5);
        assert_eq!(mine.groups.len(), 2);
    }

    #[test]
    fn rename_preserves_families() {
        let mut mine = Mine::load(PathBuf::new());
        let idx = mine.create("Old").unwrap();
        mine.toggle_member(idx, "Family1");
        mine.toggle_member(idx, "Family2");
        mine.rename(idx, "New").unwrap();
        assert_eq!(mine.groups[idx].name, "New");
        assert!(mine.contains(idx, "Family1"));
        assert!(mine.contains(idx, "Family2"));
    }

    #[test]
    fn load_preserves_creation_order() {
        let dir = temp_path("order");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("collections.tsv");

        fs::write(&path, "Z\tfam1\nA\tfam2\nM\tfam3\n").unwrap();

        let mine = Mine::load(path);
        assert_eq!(mine.groups.len(), 3);
        assert_eq!(mine.groups[0].name, "Z");
        assert_eq!(mine.groups[1].name, "A");
        assert_eq!(mine.groups[2].name, "M");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_merges_names_that_differ_only_in_case() {
        let dir = temp_path("dup_load");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("collections.tsv");

        fs::write(&path, "First\tfam1\nfirst\tfam2\nSECOND\tfam3\n").unwrap();

        let mine = Mine::load(path);
        assert_eq!(mine.groups.len(), 2);
        assert_eq!(mine.groups[0].name, "First");
        // The first spelling wins and keeps both families
        assert!(mine.contains(0, "fam1"));
        assert!(mine.contains(0, "fam2"));
        assert_eq!(mine.groups[1].name, "SECOND");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_collection_line_keeps_empty_group() {
        let dir = temp_path("empty_line");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("collections.tsv");

        fs::write(&path, "Empty\t\nWithFamily\tfam1\n").unwrap();

        let mine = Mine::load(path);
        assert_eq!(mine.groups.len(), 2);
        assert_eq!(mine.groups[0].name, "Empty");
        assert!(mine.groups[0].families.is_empty());
        assert_eq!(mine.groups[1].name, "WithFamily");
        assert!(mine.contains(1, "fam1"));

        let _ = fs::remove_dir_all(&dir);
    }
}
