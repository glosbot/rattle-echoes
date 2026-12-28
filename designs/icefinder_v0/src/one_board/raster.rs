// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The board as a picture of cells of 0.1 mm, to find free places for small parts.

use crate::flat::{Span, Xy, radius_of, sides};
use num::functions::sin_cos;
use std::array::from_fn;

/// Size of a cell.
const STEP: f64 = 0.1;
/// The picture: from where to where to the right, and up.
const PICTURE: [Span; 2] = [[-34.6, 3.2], [-18.6, 34.8]];

/// Yes or no for each cell of the picture, row by row from below.
#[derive(Clone, Debug, PartialEq)]
pub struct Cells {
    cells: Vec<bool>,
}

fn columns_and_rows() -> [usize; 2] {
    PICTURE.map(|[from, to]| ((to - from) / STEP).ceil() as usize)
}

fn middle(axis: usize, i: usize) -> f64 {
    PICTURE[axis][0] + (i as f64 + 0.5) * STEP
}

impl Cells {
    /// None of them.
    pub fn none() -> Cells {
        let [columns, rows] = columns_and_rows();
        Cells { cells: vec![false; columns * rows] }
    }

    /// Those whose middle lies inside an outline.
    pub fn inside(outline: &[Xy]) -> Cells {
        let [columns, rows] = columns_and_rows();
        let mut cells = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            let y = middle(1, row);
            let mut crossings: Vec<f64> = sides(outline)
                .filter(|(a, b)| (a[1] > y) != (b[1] > y))
                .map(|(a, b)| a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
                .collect();
            crossings.sort_by(f64::total_cmp);
            let mut passed = 0;
            cells.extend((0..columns).map(|column| {
                let x = middle(0, column);
                while crossings.get(passed).is_some_and(|crossing| *crossing <= x) {
                    passed += 1;
                }
                // Inside, an odd number of sides lies to the right.
                (crossings.len() - passed) % 2 == 1
            }));
        }
        Cells { cells }
    }

    /// Those that are at least so far from the axis.
    pub fn beyond(radius: f64) -> Cells {
        let [columns, rows] = columns_and_rows();
        let is_beyond = |i: usize| radius_of([middle(0, i % columns), middle(1, i / columns)]) >= radius;
        Cells { cells: (0..columns * rows).map(is_beyond).collect() }
    }

    /// These, and all whose middle is at most `distance` from one of them. The distance is rounded to whole cells, a
    /// half to the even number: 0.25 are two cells, 0.05 are none.
    pub fn grown(&self, distance: f64) -> Cells {
        let reach = (distance / STEP).round_ties_even() as i64;
        let [columns, rows] = columns_and_rows().map(|count| count as i64);
        let steps = || (-reach..=reach).flat_map(|up| (-reach..=reach).map(move |right| (right, up)));
        let around: Vec<(i64, i64)> = steps().filter(|(x, y)| x * x + y * y <= reach * reach).collect();
        let mut grown = self.clone();
        for i in (0..self.cells.len()).filter(|i| self.cells[*i]) {
            let (column, row) = (i as i64 % columns, i as i64 / columns);
            for (right, up) in &around {
                let (x, y) = (column + right, row + up);
                if (0..columns).contains(&x) && (0..rows).contains(&y) {
                    grown.cells[(y * columns + x) as usize] = true;
                }
            }
        }
        grown
    }

    /// Those that are not in the other one.
    pub fn without(&self, other: &Cells) -> Cells {
        self.with(other, |one, other| one && !other)
    }

    /// Adds those of the other one.
    pub fn add(&mut self, other: &Cells) {
        *self = self.with(other, |one, other| one || other);
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.cells.iter().filter(|cell| **cell).count()
    }

    /// Their area.
    pub fn area(&self) -> f64 {
        self.count() as f64 * STEP * STEP
    }

    /// Yes or no for each, row by row.
    pub fn iter(&self) -> impl Iterator<Item = bool> + '_ {
        self.cells.iter().copied()
    }

    /// Keeps only those for which something is true, by their number.
    pub fn only(&self, is_true: impl Fn(usize) -> bool) -> Cells {
        Cells { cells: self.cells.iter().enumerate().map(|(i, cell)| *cell && is_true(i)).collect() }
    }

    fn with(&self, other: &Cells, both: impl Fn(bool, bool) -> bool) -> Cells {
        Cells { cells: self.cells.iter().zip(&other.cells).map(|(one, other)| both(*one, *other)).collect() }
    }
}

/// A second picture that lies turned over the first. In it, a turned rectangle lies straight.
#[derive(Clone, Debug)]
pub struct Turned {
    /// The angle by which it is turned.
    pub degrees: f64,
    sin: f64,
    cos: f64,
    /// The cell of the first picture under each of its cells, row by row.
    under: Vec<Option<usize>>,
}

impl Turned {
    /// Its middle in the first picture.
    const MIDDLE: Xy = [-17.0, 10.0];
    /// Half of its side.
    const HALF: f64 = 26.0;

    /// Lays it over the first picture.
    pub fn at(degrees: f64) -> Turned {
        let (sin, cos) = sin_cos(degrees.to_radians());
        let mut turned = Turned { degrees, sin, cos, under: Vec::new() };
        let [columns, rows] = columns_and_rows();
        let count = Turned::count();
        let along = |i: usize| (i as f64 + 0.5) * STEP - Turned::HALF;
        turned.under = (0..count * count)
            .map(|i| {
                let place = turned.back([along(i % count), along(i / count)]);
                let cell: [f64; 2] = from_fn(|axis| ((place[axis] - PICTURE[axis][0]) / STEP).floor());
                let is_in = |axis: usize, count: usize| cell[axis] >= 0.0 && cell[axis] < count as f64;
                (is_in(0, columns) && is_in(1, rows)).then(|| cell[1] as usize * columns + cell[0] as usize)
            })
            .collect();
        turned
    }

    /// All places where a rectangle has room, by their middles. It is one cell larger than it has to be.
    pub fn places(&self, free: &Cells, [length, width]: Xy) -> Vec<Xy> {
        let count = Turned::count();
        let [long, wide] = [length, width].map(|size| (size / STEP).ceil() as usize + 1);
        if long >= count || wide >= count {
            return Vec::new();
        }
        let taken = self.taken(free);
        let row_length = count + 1;
        let mut places = Vec::new();
        for row in 0..=count - wide {
            for column in 0..=count - long {
                let corner = |up: usize, right: usize| taken[(row + up) * row_length + column + right];
                if corner(wide, long) + corner(0, 0) == corner(0, long) + corner(wide, 0) {
                    let along = (column as f64 + long as f64 / 2.0) * STEP - Turned::HALF;
                    let across = (row as f64 + wide as f64 / 2.0) * STEP - Turned::HALF;
                    places.push(self.back([along, across]));
                }
            }
        }
        places
    }

    /// For each corner of the cells, how many cells below and to the left of it are taken. From four of these numbers
    /// comes how many are taken in any rectangle.
    fn taken(&self, free: &Cells) -> Vec<u32> {
        let count = Turned::count();
        let row_length = count + 1;
        let mut taken = vec![0; row_length * row_length];
        for row in 0..count {
            let mut in_row = 0;
            for column in 0..count {
                let is_free = self.under[row * count + column].is_some_and(|cell| free.cells[cell]);
                in_row += u32::from(!is_free);
                let below = taken[row * row_length + column + 1];
                taken[(row + 1) * row_length + column + 1] = below + in_row;
            }
        }
        taken
    }

    /// How many cells one of its sides has.
    fn count() -> usize {
        (2.0 * Turned::HALF / STEP) as usize
    }

    /// From this picture to the first one.
    fn back(&self, [u, v]: Xy) -> Xy {
        let [x, y] = Turned::MIDDLE;
        [x + u * self.cos - v * self.sin, y + u * self.sin + v * self.cos]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clearance::contains;
    use crate::flat::{distance, rectangle};

    #[test]
    fn cells_know_their_outline() {
        let outline = rectangle([-15.0, 5.0], 10.0, 4.0, 30.0);
        let cells = Cells::inside(&outline);
        assert!((cells.area() - 40.0).abs() < 0.3, "{}", cells.area());
        let [columns, _] = columns_and_rows();
        for (i, cell) in cells.iter().enumerate().step_by(37) {
            assert_eq!(cell, contains(&outline, [middle(0, i % columns), middle(1, i / columns)]), "cell {i}");
        }
        assert_eq!(cells.without(&cells).count(), 0);
    }

    #[test]
    fn cells_grow_by_whole_cells() {
        let cells = Cells::inside(&rectangle([-15.0, 5.0], 4.0, 4.0, 0.0));
        assert_eq!(cells.grown(0.05), cells);
        assert_eq!(cells.grown(0.25), cells.grown(0.2));
        let wider = cells.grown(0.3);
        assert!(wider.count() > cells.count() && cells.without(&wider).count() == 0);
        // Four sides of 40 × 3 cells, and in each corner the four cells whose middles are within 0.3.
        assert_eq!(wider.count(), 40 * 40 + 4 * 40 * 3 + 4 * 4);
    }

    #[test]
    fn a_rectangle_fits_only_where_it_has_room() {
        let free = Cells::inside(&rectangle([-15.0, 5.0], 10.0, 4.0, 60.0));
        let turned = Turned::at(60.0);
        let places = turned.places(&free, [9.0, 3.0]);
        assert!(!places.is_empty());
        assert!(places.iter().all(|place| distance(*place, [-15.0, 5.0]) < 0.8), "{places:?}");
        assert!(turned.places(&free, [10.5, 3.0]).is_empty());
        assert!(Turned::at(150.0).places(&free, [9.0, 3.0]).is_empty());
    }
}
