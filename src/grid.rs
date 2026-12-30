//! Geometry and view choice for the grid of font cards.
use std::ops::Range;

use crate::theme::space;

/// Which way the families are shown; the grid is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    List,
    Grid,
    Reel,
}

impl View {
    /// In the order the switch shows them.
    pub const ALL: [View; 3] = [View::Grid, View::List, View::Reel];

    /// A stored form in any case, trimmed; anything else is the grid.
    pub fn parse(s: &str) -> View {
        View::ALL.into_iter().find(|v| s.trim().eq_ignore_ascii_case(v.as_str())).unwrap_or(View::Grid)
    }

    /// Its name on the switch.
    pub fn label(self) -> &'static str {
        match self {
            View::List => "List",
            View::Grid => "Grid",
            View::Reel => "Reel",
        }
    }

    /// The stored form, also what `view.txt` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            View::List => "list",
            View::Grid => "grid",
            View::Reel => "reel",
        }
    }
}

/// Gap between cards.
pub const GAP: f32 = space::M;
/// The most cards beside each other, however wide the window.
const MOST: usize = 5;

/// How many cards fit in `width` at preview size `size`; never less than one.
pub fn columns(width: f32, size: f32) -> usize {
    let least = (size * 5.0).max(190.0);
    // A cast of NaN or a negative number gives 0.
    (((width + GAP) / (least + GAP)) as usize).clamp(1, MOST)
}

/// The cards share the width between them.
pub fn card_width(width: f32, columns: usize) -> f32 {
    ((width + GAP) / columns as f32 - GAP).max(1.0)
}

pub fn card_height(size: f32) -> f32 {
    (size * 1.7 + 54.0).round()
}

/// Height of one row of the list.
pub fn row_height(size: f32) -> f32 {
    (size * 1.7 + 38.0).round()
}

/// Rows needed for `items` at `columns` per row; zero for an empty list.
pub fn row_count(items: usize, columns: usize) -> usize {
    items.div_ceil(columns.max(1))
}

/// The family indexes covered by rows `first_row..last_row` (what `show_rows` reports),
/// clamped to `total`; never reaches past the families that exist.
pub fn visible_range(first_row: usize, last_row: usize, columns: usize, total: usize) -> Range<usize> {
    let columns = columns.max(1);
    let start = (first_row * columns).min(total);
    let end = (last_row * columns).min(total);
    start..end.max(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_is_forgiving() {
        assert_eq!(View::parse("grid"), View::Grid);
        assert_eq!(View::parse(" Grid\n"), View::Grid);
        assert_eq!(View::parse(" List\n"), View::List);
        for s in ["", "wide", "\u{0}"] {
            assert_eq!(View::parse(s), View::Grid);
        }
        for v in View::ALL {
            assert_eq!(View::parse(v.as_str()), v);
        }
    }

    #[test]
    fn columns_never_zero_and_fit() {
        for w in [0.0, 1.0, 100.0, f32::NAN, -5.0] {
            assert_eq!(columns(w, 42.0), 1, "{w}");
        }
        assert_eq!(columns(210.0 * 3.0 + GAP * 2.0, 42.0), 3);
        assert_eq!(columns(210.0 * 3.0 + GAP * 2.0 - 1.0, 42.0), 2);
        assert_eq!(columns(5000.0, 20.0), MOST);
        assert_eq!(card_width(210.0 * 3.0 + GAP * 2.0, 3), 210.0);
    }

    #[test]
    fn row_count_rounds_up() {
        assert_eq!(row_count(0, 4), 0);
        assert_eq!(row_count(9, 4), 3);
        assert_eq!(row_count(8, 4), 2);
    }
}
