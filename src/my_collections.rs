//! The person's own collections: named sets of font families, saved in a TSV file, with the
//! sidebar rows that name them and the menu that puts a family in one.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use crate::app::FontApp;
use crate::platform;
use crate::notice::{Fix, Notice};
use crate::theme::{self, color, space};
use crate::widgets;

/// A named group of font families (stored lowercased).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub families: BTreeSet<String>,
}

/// The person's collections file and its in-memory state.
pub struct Mine {
    pub groups: Vec<Group>,
    path: PathBuf,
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
    pub fn save(&self) -> Result<(), Notice> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        if self.read_only {
            return Err("Your collections file couldn’t be read, so this change wasn’t saved.".into());
        }

        let failed = |e: &std::io::Error| Notice::with("Your collections couldn’t be saved.", Fix::Details(format!("can't save {}: {e}", self.path.display())));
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
            .map_err(|e| failed(&e))?;
        std::fs::write(&tmp_path, text).map_err(|e| failed(&e))?;
        std::fs::rename(&tmp_path, &self.path).map_err(|e| failed(&e))?;

        Ok(())
    }

    /// Creates a new collection with `name`. Returns the index on success, or an error message.
    pub fn create(&mut self, name: &str) -> Result<usize, String> {
        let name = sanitize_name(name);
        if name.is_empty() {
            return Err("Type a name for the collection".into());
        }
        if let Some(i) = position(&self.groups, &name) {
            return Err(taken(&self.groups[i].name));
        }
        let idx = self.groups.len();
        self.groups.push(Group {
            name,
            families: BTreeSet::new(),
        });
        Ok(idx)
    }

    /// Renames the collection at index `i` to `name`.
    pub fn rename(&mut self, i: usize, name: &str) -> Result<(), String> {
        if i >= self.groups.len() {
            return Err("Collection not found".into());
        }
        let name = sanitize_name(name);
        if name.is_empty() {
            return Err("Type a name for the collection".into());
        }
        if let Some(j) = position(&self.groups, &name).filter(|&j| j != i) {
            return Err(taken(&self.groups[j].name));
        }
        self.groups[i].name = name;
        Ok(())
    }

    /// Deletes the collection at index `i`.
    pub fn delete(&mut self, i: usize) -> Option<Group> {
        (i < self.groups.len()).then(|| self.groups.remove(i))
    }

    /// Toggles `family` (lowercased) in the collection at index `i`.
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

    /// How many of `families` the collection called `name` lacks; `None` when there is no such one.
    pub fn missing(&self, name: &str, families: &[String]) -> Option<usize> {
        let i = position(&self.groups, &sanitize_name(name))?;
        Some(families.iter().filter(|f| !self.contains(i, f)).count())
    }

    /// Adds `families` to the collection called `name`, creating it when needed. Nothing is removed.
    pub fn merge(&mut self, name: &str, families: &[String]) {
        let name = sanitize_name(name);
        let Some(i) = position(&self.groups, &name).or_else(|| self.create(&name).ok()) else { return };
        self.groups[i].families.extend(families.iter().map(|f| f.to_lowercase()));
    }

    /// Returns the default path for the collections file.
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

fn taken(name: &str) -> String {
    format!("You already have a collection called {name}")
}

/// Strips control characters and trims whitespace.
fn sanitize_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

pub(crate) const MENU_WIDTH: f32 = 220.0;

/// UI state for the "My collections" sidebar section.
#[derive(Default)]
pub struct MyCollectionsUi {
    /// The one open name field, if any.
    naming: Option<Naming>,
}

#[derive(Default)]
struct Naming {
    /// The collection being renamed; `None` creates a new one.
    rename: Option<usize>,
    /// A family to put in the new collection right away.
    add: Option<String>,
    text: String,
    error: Option<String>,
    focused: bool,
}

impl FontApp {
    /// Asks for the name of a new collection, holding `add` if given.
    pub(crate) fn name_new(&mut self, add: Option<String>) {
        self.my_ui.naming = Some(Naming { add, ..Naming::default() });
    }

    /// Asks for a new name for collection `i`.
    pub(crate) fn name_again(&mut self, i: usize) {
        let text = self.mine.groups[i].name.clone();
        self.my_ui.naming = Some(Naming { rename: Some(i), text, ..Naming::default() });
    }

    pub(crate) fn naming(&self) -> bool {
        self.my_ui.naming.is_some()
    }

    pub(crate) fn naming_new(&self) -> bool {
        self.my_ui.naming.as_ref().is_some_and(|n| n.rename.is_none())
    }

    pub(crate) fn renaming(&self, i: usize) -> bool {
        self.my_ui.naming.as_ref().is_some_and(|n| n.rename == Some(i))
    }

    pub(crate) fn stop_naming(&mut self) {
        self.my_ui.naming = None;
    }

    /// The name field beside the strip, where it does not fit in.
    pub(crate) fn name_beside(&mut self, ctx: &egui::Context, at: egui::Pos2) {
        let frame = egui::Frame::NONE
            .fill(color::SIDEBAR)
            .stroke(egui::Stroke::new(1.0, color::POPUP_LINE))
            .corner_radius(theme::radius::CARD)
            .inner_margin(10.0);
        egui::Area::new(egui::Id::unique("collection name")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(200.0);
                widgets::in_chrome(ui, |ui| self.name_field(ui));
            });
        });
    }

    /// Enter saves, Escape or Cancel closes; an error shows under the field.
    pub(crate) fn name_field(&mut self, ui: &mut egui::Ui) {
        let Some(mut naming) = self.my_ui.naming.take() else { return };
        ui.add_space(space::XS);
        let id = egui::Id::unique("collection name field");
        let field = ui.add(
            egui::TextEdit::singleline(&mut naming.text)
                .id(id)
                .hint_text("Collection name")
                .desired_width(f32::INFINITY)
                .min_size(egui::vec2(0.0, 32.0))
                .align(egui::Align2::LEFT_CENTER)
                .background_color(color::CHROME_RAISED),
        );
        if !naming.focused {
            field.request_focus();
            field.scroll_to_me(None);
            naming.focused = true;
        }
        if let Some(error) = &naming.error {
            ui.add_space(space::XS);
            ui.add(egui::Label::new(RichText::new(error).size(theme::size::SECONDARY).color(color::CHROME_DANGER)).wrap());
        }
        ui.add_space(6.0);
        let (mut save, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            save = widgets::primary_button(ui, if naming.rename.is_some() { "Rename" } else { "Create" }).clicked();
            cancel = widgets::ghost_button(ui, "Cancel").clicked();
        });
        ui.add_space(6.0);
        let key = |k| field.lost_focus() && ui.input(|input| input.key_pressed(k));
        if cancel || key(egui::Key::Escape) {
            return;
        }
        if save || key(egui::Key::Enter) {
            match self.name_collection(naming.rename, &naming.text, naming.add.as_deref()) {
                Ok(()) => return,
                Err(error) => {
                    naming.error = Some(error);
                    naming.focused = false;
                }
            }
        }
        self.my_ui.naming = Some(naming);
    }

    /// Renames a collection, or creates one (holding `add`, if given) and shows it.
    fn name_collection(&mut self, rename: Option<usize>, name: &str, add: Option<&str>) -> Result<(), String> {
        match rename {
            Some(i) => self.mine.rename(i, name)?,
            None => {
                let i = self.mine.create(name)?;
                match add {
                    // Stay where the person is: they were adding a font, not browsing.
                    Some(family) => {
                        self.mine.toggle_member(i, family);
                        self.toast = Some(crate::toast::Toast::new(format!("{family} added to {}", self.mine.groups[i].name)));
                    }
                    None => self.set_my(Some(i)),
                }
            }
        }
        self.collections_changed();
        Ok(())
    }

    pub(crate) fn delete_collection(&mut self, i: usize) -> Option<Group> {
        let gone = self.mine.delete(i)?;
        // Indexes after `i` move down by one; anything that pointed at `i` is gone.
        self.my = self.my.filter(|&m| m != i).map(|m| if m > i { m - 1 } else { m });
        self.stop_naming();
        self.collections_changed();
        Some(gone)
    }

    /// Puts a deleted collection back where it was.
    pub(crate) fn undo_delete(&mut self, at: usize, group: Group, shown: bool) {
        // Its name may have been given to a new one since.
        if position(&self.mine.groups, &group.name).is_some() {
            self.notice = Some(taken(&group.name).into());
            return;
        }
        let at = at.min(self.mine.groups.len());
        self.mine.groups.insert(at, group);
        self.my = self.my.map(|m| if m >= at { m + 1 } else { m });
        if shown {
            self.set_my(Some(at));
        }
        self.stop_naming();
        self.collections_changed();
    }

    /// Saves, reporting a failure in `notice`, and recounts.
    fn collections_changed(&mut self) {
        if let Err(error) = self.mine.save() {
            self.notice = Some(error);
        }
        self.refresh_counts();
    }

    /// A checkbox per collection for `family`, then "New collection…".
    pub(crate) fn collection_menu(&mut self, ui: &mut egui::Ui, family: &str) {
        let mut toggled = None;
        ui.set_width(MENU_WIDTH);
        ui.spacing_mut().item_spacing.y = 2.0;
        // While one of them is shown, taking the font out of it is spelled out, not just an untick.
        if let Some(i) = self.my.filter(|&i| self.mine.contains(i, family)) {
            let label = format!("Remove from {}", self.mine.groups[i].name);
            if widgets::menu_row(ui, &label, None, color::danger()).clicked() {
                toggled = Some(i);
                ui.close();
            }
            ui.separator();
        }
        for (i, group) in self.mine.groups.iter().enumerate() {
            let on = self.mine.contains(i, family);
            if widgets::menu_row(ui, &group.name, Some(on), color::ink()).clicked() {
                toggled = Some(i);
            }
        }
        if let Some(i) = toggled {
            self.mine.toggle_member(i, family);
            self.collections_changed();
        }
        if !self.mine.groups.is_empty() {
            ui.separator();
        }
        if widgets::menu_row(ui, "New collection…", None, color::ink()).clicked() {
            // The name is typed in the sidebar's field.
            self.name_new(Some(family.to_owned()));
            ui.close();
        }
    }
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
        assert!(err.contains("couldn’t be read"));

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
        assert_eq!(err.text, "Your collections file couldn’t be read, so this change wasn’t saved.");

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

    #[test]
    fn naming_and_deleting_keep_the_shown_collection_right() {
        let mut app = FontApp::for_test(0, Vec::new());
        app.name_collection(None, "A", None).unwrap();
        app.name_collection(None, "B", Some("Inter")).unwrap();
        app.name_collection(None, "C", None).unwrap();
        assert!(app.mine.contains(1, "inter") && app.my == Some(2));
        assert!(app.name_collection(Some(0), "b", None).is_err());
        app.delete_collection(0);
        assert_eq!(app.my, Some(1), "C moved down");
        app.delete_collection(1);
        assert_eq!(app.my, None, "the shown one is gone");
        assert_eq!(app.mine.groups.len(), 1);
    }

    #[test]
    fn a_deleted_collection_comes_back_in_its_place() {
        let mut app = FontApp::for_test(0, Vec::new());
        for name in ["A", "B", "C"] {
            app.name_collection(None, name, Some("Inter")).unwrap();
        }
        app.set_my(Some(1));
        let gone = app.delete_collection(1).unwrap();
        app.set_my(Some(1));
        app.undo_delete(1, gone.clone(), false);
        let names: Vec<_> = app.mine.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!((names, app.my), (vec!["A", "B", "C"], Some(2)), "C is still the one on screen");
        assert!(app.mine.contains(1, "Inter"), "with its fonts");
        app.undo_delete(1, gone, true);
        assert_eq!(app.mine.groups.len(), 3, "a name is never there twice");
        assert_eq!(app.notice.as_deref(), Some("You already have a collection called B"));
    }
}
