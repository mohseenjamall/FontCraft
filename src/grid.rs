//! Geometry and view choice for the grid of font cards.
use std::ops::Range;

use crate::theme::space;

/// Which way the families are shown; the grid is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// Side of a square card.
pub const CARD_SIZE: f32 = 136.0;
/// Height reserved under the card for the family name.
pub const NAME_H: f32 = 34.0;

/// Gap between cards, and the same gap above the name area.
const GAP: f32 = space::L;

/// How many cards fit in `avail_width`, counting the gaps; never less than one.
pub fn columns(avail_width: f32) -> usize {
    if !avail_width.is_finite() || avail_width < 0.0 {
        return 1;
    }
    let fit = ((avail_width + GAP) / (CARD_SIZE + GAP)).floor();
    (fit as usize).max(1)
}

/// Rows needed for `items` at `columns` per row; zero for an empty list.
pub fn row_count(items: usize, columns: usize) -> usize {
    items.div_ceil(columns.max(1))
}

/// Height of one tile: card, then the name area below it.
pub fn row_height() -> f32 {
    CARD_SIZE + space::S + NAME_H + space::L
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
        for w in [0.0, 1.0, 100.0, f32::NAN, f32::INFINITY, -5.0] {
            assert!(columns(w) >= 1, "{w}");
        }
        assert_eq!(columns(136.0), 1);
        assert_eq!(columns(136.0 * 2.0 + 16.0), 2);
        assert_eq!(columns(136.0 * 2.0 + 15.0), 1);
    }

    #[test]
    fn row_count_rounds_up() {
        assert_eq!(row_count(0, 4), 0);
        assert_eq!(row_count(9, 4), 3);
        assert_eq!(row_count(8, 4), 2);
    }
}
