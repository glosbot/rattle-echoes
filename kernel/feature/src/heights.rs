// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body from a table of heights, as OpenSCAD's `surface()` makes one: a flat floor, upright walls and a top that goes
//! through the heights, in flat facets or as one smooth surface.

mod facets;
mod picture;
mod smooth;

pub use facets::heights_facets;
pub use picture::{Pixels, picture_heights};
pub use smooth::heights_smooth;

use num::{Error, Result};

/// The most cells a table may have, rows - 1 times columns - 1. A larger one makes a mesh of millions of triangles.
pub const MAX_CELLS: usize = 250_000;

/// The smallest floor thickness and cell size, in millimetres.
const THIN: f64 = 1e-3;

/// Where the flat floor of a body from heights lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Floor {
    /// This far below the lowest height, in millimetres.
    Below(f64),
    /// At this z, in millimetres; it has to lie below the lowest height.
    At(f64),
    /// As OpenSCAD's `surface()` has it: 1 mm below the lowest height, but at z = 0 when the lowest height is 1 or more.
    Openscad,
}

/// A table of heights and where it stands.
#[derive(Clone, Copy, Debug)]
pub struct Heights<'a> {
    /// The heights in millimetres, row by row. Row 0 lies at the smallest y; within a row x grows. All rows have the same
    /// length of at least two, and there are at least two rows.
    pub rows: &'a [Vec<f64>],
    /// The distance between two columns (x) and between two rows (y), in millimetres.
    pub cell: [f64; 2],
    /// Where the floor lies; at least 0.001 mm below the lowest height.
    pub floor: Floor,
    /// The middle of the rectangle stands on the z axis. Otherwise its corner is at the origin. z is never moved.
    pub centred: bool,
}

/// What a table comes to: its size, where its corner stands and the height of the floor.
pub(crate) struct Laid {
    /// Number of columns.
    pub nx: usize,
    /// Number of rows.
    pub ny: usize,
    /// x and y of the first column and row.
    pub corner: [f64; 2],
    /// The z of the floor.
    pub floor: f64,
}

impl Heights<'_> {
    /// Checks the table and says where it stands.
    pub(crate) fn laid(&self) -> Result<Laid> {
        let ny = self.rows.len();
        let nx = self.rows.first().map_or(0, Vec::len);
        if nx < 2 || ny < 2 {
            return Err(Error::refused("heights: a table needs at least two rows of at least two heights"));
        }
        if self.rows.iter().any(|row| row.len() != nx) {
            return Err(Error::refused("heights: the rows have different lengths"));
        }
        if (nx - 1).checked_mul(ny - 1).is_none_or(|cells| cells > MAX_CELLS) {
            return Err(Error::limit(format!("heights: more than {MAX_CELLS} cells")));
        }
        if self.rows.iter().flatten().any(|h| !h.is_finite() || h.abs() > 1e9) {
            return Err(Error::refused("heights: a height is not a number, or larger than 1e9 mm"));
        }
        if !self.cell.iter().all(|c| c.is_finite() && *c >= THIN && *c <= 1e9) {
            return Err(Error::refused("heights: a cell is at least 0.001 mm and at most 1e9 mm wide"));
        }
        let lowest = self.rows.iter().flatten().fold(f64::INFINITY, |a, &h| a.min(h));
        let floor = match self.floor {
            Floor::Below(by) => lowest - by,
            Floor::At(z) => z,
            Floor::Openscad => (lowest - 1.0).min(0.0),
        };
        if !(floor.is_finite() && floor.abs() <= 2e9 && lowest - floor >= THIN) {
            return Err(Error::refused("heights: the floor lies at least 0.001 mm below the lowest height"));
        }
        let span = |count: usize, cell: f64| cell * (count - 1) as f64;
        let corner =
            if self.centred { [-span(nx, self.cell[0]) / 2.0, -span(ny, self.cell[1]) / 2.0] } else { [0.0; 2] };
        Ok(Laid { nx, ny, corner, floor })
    }
}
