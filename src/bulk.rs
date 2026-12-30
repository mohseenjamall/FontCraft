//! Turning every font shown on or off at once: what would change, the question before a big run,
//! and the way back.
use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use crate::activate;
use crate::app::{FontApp, all_active};
use crate::groups::Group;
use crate::theme::{color, space};
use crate::toast::{Toast, Undo};
use crate::widgets;

/// More families than this ask first.
const CONFIRM: usize = 50;

/// A run over many families.
#[derive(Clone)]
pub struct Pending {
    pub on: bool,
    /// The families, as indexes.
    pub shown: Vec<usize>,
    /// The sidebar group it was asked for; `None` for the fonts on screen.
    pub group: Option<Group>,
}

/// "1 font", "12 fonts".
pub fn fonts(n: usize) -> String {
    if n == 1 { "1 font".into() } else { format!("{n} fonts") }
}

fn on_or_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl FontApp {
    /// Files to change, families that change and locked families skipped, for a bulk run over
    /// `shown` (indexes into `families`). Families already in the wanted state are left out;
    /// a file shared by several families appears once.
    pub(crate) fn bulk_plan(&self, shown: &[usize], on: bool) -> (Vec<PathBuf>, usize, usize) {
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
    pub(crate) fn bulk_counts(&mut self, shown: &[usize]) -> [usize; 3] {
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

    /// Does it, asking first when it is a lot.
    pub(crate) fn bulk(&mut self, run: Pending) {
        let [to_on, to_off, _] = self.bulk_counts(&run.shown);
        if (if run.on { to_on } else { to_off }) > CONFIRM {
            self.pending_bulk = Some(run);
        } else {
            let store = self.store.clone();
            self.bulk_in(&run.shown, run.on, &activate::key(), &store);
        }
    }

    /// Forgets a pending bulk run when its families are no longer the ones it was asked for:
    /// those `shown`, or those of its group.
    pub(crate) fn drop_stale_bulk(&mut self, shown: &[usize]) {
        let Some(run) = &self.pending_bulk else { return };
        let same = match run.group {
            Some(group) => self.members(group) == run.shown,
            None => shown == run.shown,
        };
        if !same {
            self.pending_bulk = None;
        }
    }

    /// Turns every family in `shown` on (or off) in one call, so Windows is told once. Locked
    /// families are skipped. Errors go to `notice`; a success to the toast, with an Undo.
    pub(crate) fn bulk_in(&mut self, shown: &[usize], on: bool, key: &str, store: &Path) {
        self.pending_bulk = None;
        let (files, changed, _) = self.bulk_plan(shown, on);
        if changed == 0 {
            return;
        }
        // Undo touches only what this run changes: a family can be on in part already.
        let changing: Vec<PathBuf> = files.iter().filter(|f| self.file_on(f) != on).cloned().collect();
        let turning_on: Vec<String> = if on { self.off_names(shown) } else { Vec::new() };
        self.notice = self.set_files(&files, on, key, store).err();
        if self.notice.is_none() {
            self.count_turned_on(&turning_on);
            let text = format!("{} turned {}", fonts(changed), on_or_off(on));
            self.toast = Some(Toast::with_undo(text, Undo::Bulk { files: changing, on }));
        }
    }

    /// The families in `shown` that turning on would change.
    fn off_names(&self, shown: &[usize]) -> Vec<String> {
        let off = |f: &&crate::app::Family| self.can_toggle(f) && !all_active(&self.active, &self.disabled, f);
        shown.iter().map(|&i| &self.families[i]).filter(off).map(|f| f.name.clone()).collect()
    }

    pub(crate) fn undo_bulk(&mut self, files: &[PathBuf], on: bool) {
        let store = self.store.clone();
        self.undo_bulk_in(files, on, &activate::key(), &store);
    }

    fn undo_bulk_in(&mut self, files: &[PathBuf], on: bool, key: &str, store: &Path) {
        self.notice = self.set_files(files, !on, key, store).err();
    }

    fn set_files(&mut self, files: &[PathBuf], on: bool, key: &str, store: &Path) -> Result<(), crate::notice::Notice> {
        let result = if on { activate::turn_on_in(key, store, files) } else { activate::turn_off_in(key, store, files) };
        // Re-read even on error: a batch can fail after some files already changed.
        self.active = activate::read_active(key);
        self.disabled = activate::read_disabled(store);
        self.refresh_counts();
        result.map(|_| ())
    }

    /// The question before a big run.
    pub(crate) fn bulk_dialog(&mut self, ctx: &egui::Context) {
        let Some(Pending { on, shown, group }) = self.pending_bulk.clone() else { return };
        let [to_on, to_off, _] = self.bulk_counts(&shown);
        let n = if on { to_on } else { to_off };
        let word = on_or_off(on);
        let (mut yes, mut no) = (false, false);
        let what = match group {
            Some(group) => format!("All the fonts in {}", self.group_label(group)),
            None if self.my.is_some() || self.source.is_some() => format!("All the fonts shown in {}", self.group_name()),
            None => "All the fonts shown".to_owned(),
        };
        let text = format!("{what} will be {word} in every app. You can undo this right after.");
        no |= widgets::dialog(ctx, "bulk", &format!("Turn {word} {}?", fonts(n)), 380.0, |ui| {
            ui.label(RichText::new(text).color(color::ink_dim()));
            ui.add_space(space::L);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                yes = widgets::primary_button(ui, &format!("Turn {word} {n}")).clicked();
                no |= widgets::paper_button(ui, "Cancel").clicked();
            });
        });
        if yes {
            let store = self.store.clone();
            self.bulk_in(&shown, on, &activate::key(), &store);
        } else if no {
            self.pending_bulk = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::*;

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
        app.pending_bulk = Some(Pending { on: true, shown: vec![0, 1], group: None });
        app.drop_stale_bulk(&[0, 1]);
        assert!(app.pending_bulk.is_some());
        app.drop_stale_bulk(&[0]);
        assert!(app.pending_bulk.is_none());
    }

    #[test]
    fn a_big_run_asks_first() {
        let faces = (0..=CONFIRM).map(|i| sourced(format!("{i}.ttf").as_ref(), &format!("F{i:03}"), 3)).collect();
        let mut app = FontApp::for_test(3, faces);
        let all: Vec<usize> = (0..app.families.len()).collect();
        app.bulk(Pending { on: true, shown: all, group: None });
        assert!(app.pending_bulk.is_some() && app.toast.is_none() && app.active.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn undo_leaves_alone_what_was_on_before() {
        let dir = std::env::temp_dir().join(format!("fontcraft_bulk_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<PathBuf> = ["a", "b", "c"].iter().map(|n| dir.join(format!("{n}.ttf"))).collect();
        for f in &files {
            std::fs::write(f, b"x").unwrap();
        }
        let (links, store) = (dir.join("links"), dir.join("fonts.conf"));
        let key = links.to_str().unwrap();
        // One family has two files and only one of them is on.
        let bold = crate::scan::Face { style: "Bold".into(), weight: 700, ..sourced(&files[1], "A", 3) };
        let mut app = FontApp::for_test(3, vec![sourced(&files[0], "A", 3), bold, sourced(&files[2], "C", 3)]);
        app.set_files(&files[..1], true, key, &store).unwrap();
        app.bulk_in(&[0, 1], true, key, &store);
        let on = app.active.len();
        let undo = app.toast.take().and_then(|t| t.undo);
        if let Some(Undo::Bulk { files, on }) = &undo {
            app.undo_bulk_in(files, *on, key, &store);
        }
        let left = app.active.clone();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((app.notice, on), (None, 3));
        assert!(undo.is_some());
        assert_eq!(left, std::collections::HashSet::from([activate::norm(&files[0])]));
    }
}
