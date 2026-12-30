//! The person's own groups in the sidebar, collections and folders: how many of their fonts are
//! on, and the switch that turns all of them on or off.
use crate::app::{FontApp, all_active};
use crate::bulk::Pending;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    /// An own collection.
    Mine(usize),
    /// An added folder, or the files added one by one.
    Folder(usize),
}

/// Counted when the fonts or their on/off state change, not every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub fonts: usize,
    /// How many can be switched, and how many of those are on.
    pub can: usize,
    pub on: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Switch {
    Off,
    Some,
    On,
}

impl Tally {
    fn add(&mut self, can: bool, on: bool) {
        self.fonts += 1;
        self.can += usize::from(can);
        self.on += usize::from(can && on);
    }

    /// `None` when there is nothing to switch.
    pub fn switch(self) -> Option<Switch> {
        match (self.can, self.on) {
            (0, _) => None,
            (_, 0) => Some(Switch::Off),
            (can, on) if can == on => Some(Switch::On),
            _ => Some(Switch::Some),
        }
    }
}

/// Up to two letters that stand for a name in the strip.
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().unwrap_or_default();
    match words.next() {
        Some(second) => first.chars().take(1).chain(second.chars().take(1)).collect(),
        None => first.chars().take(2).collect(),
    }
}

impl FontApp {
    /// Counts every group again: own collections, then sources.
    pub(crate) fn tally_groups(&mut self) {
        let mut mine = vec![Tally::default(); self.mine.groups.len()];
        let mut sources = vec![Tally::default(); self.sources.len().max(self.added_source + 1)];
        for fam in &self.families {
            let (can, on) = (self.can_toggle(fam), all_active(&self.active, &self.disabled, fam));
            for &s in &fam.sources {
                if let Some(t) = sources.get_mut(s) {
                    t.add(can, on);
                }
            }
            let name = fam.name.to_lowercase();
            for (group, t) in self.mine.groups.iter().zip(&mut mine) {
                if group.families.contains(&name) {
                    t.add(can, on);
                }
            }
        }
        (self.my_tally, self.source_tally) = (mine, sources);
    }

    pub(crate) fn tally(&self, group: Group) -> Tally {
        match group {
            Group::Mine(i) => self.my_tally.get(i),
            Group::Folder(i) => self.source_tally.get(i),
        }
        .copied()
        .unwrap_or_default()
    }

    pub(crate) fn group_label(&self, group: Group) -> String {
        match group {
            Group::Mine(i) => self.mine.groups.get(i).map(|g| g.name.clone()),
            Group::Folder(i) => self.sources.get(i).map(|s| s.0.clone()),
        }
        .unwrap_or_default()
    }

    /// Its fonts, as indexes into `families`.
    pub(crate) fn members(&self, group: Group) -> Vec<usize> {
        let has = |f: &crate::app::Family| match group {
            Group::Mine(i) => self.mine.contains(i, &f.name),
            Group::Folder(i) => f.sources.contains(&i),
        };
        (0..self.families.len()).filter(|&i| has(&self.families[i])).collect()
    }

    /// Turns the whole group on, or off when all of it is on already.
    pub(crate) fn switch_group(&mut self, group: Group) {
        let on = self.tally(group).switch() != Some(Switch::On);
        let shown = self.members(group);
        self.bulk(Pending { on, shown, group: Some(group) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::sourced;

    #[test]
    fn a_group_is_off_partly_on_or_on() {
        let t = |can, on| Tally { fonts: 9, can, on }.switch();
        assert_eq!([t(0, 0), t(3, 0), t(3, 1), t(3, 3)], [None, Some(Switch::Off), Some(Switch::Some), Some(Switch::On)]);
    }

    #[test]
    fn groups_are_counted_with_their_fonts() {
        let mut app = FontApp::for_test(3, vec![sourced("a.ttf".as_ref(), "A", 3), sourced("b.ttf".as_ref(), "B", 3), sourced("c.ttf".as_ref(), "C", 4)]);
        app.sources = (0..5).map(|i| (format!("S{i}"), Default::default())).collect();
        app.mine.create("Work").unwrap();
        app.mine.toggle_member(0, "A");
        app.mine.toggle_member(0, "C");
        app.mine.toggle_member(0, "Gone");
        app.active.insert(crate::activate::norm("a.ttf".as_ref()));
        app.refresh_counts();
        assert_eq!(app.tally(Group::Mine(0)), Tally { fonts: 2, can: 2, on: 1 });
        assert_eq!(app.tally(Group::Folder(3)), Tally { fonts: 2, can: 2, on: 1 });
        assert_eq!(app.tally(Group::Folder(4)), Tally { fonts: 1, can: 1, on: 0 });
        assert_eq!((app.members(Group::Mine(0)), app.members(Group::Folder(4))), (vec![0, 2], vec![2]));
        assert_eq!(app.tally(Group::Folder(9)), Tally::default());
    }

    #[test]
    fn initials_are_short() {
        assert_eq!(["Client work", "Posters", "ff", "خطوط عربي", ""].map(initials), ["Cw", "Po", "ff", "خع", ""]);
    }
}
