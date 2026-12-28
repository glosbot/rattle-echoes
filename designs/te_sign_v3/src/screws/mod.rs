// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The screws that hold the sign together, and the places where they go.
//!
//! None of them is seen from the front, and each ends in a threaded insert in the wood:
//!
//! * A top screw, 1", holds the panels base and the top design together. Its head is sunk into the back of the panels base
//!   and its insert is in the back of the top design. It does not touch the wall.
//! * A base screw holds the back panel, the wall and the panels base together. Its head is sunk into the back of the back
//!   panel, it goes through every board of the wall but the lip, and its insert is in the back of the panels base. It is as
//!   long as the wall needs, 4" with five boards.
//!
//! Both stand in the border of the panels base, a ring that follows the outline.

mod base;
mod check;
mod top;

pub use check::{Widths, check};

use crate::plane::{Line, Point, contains, distance, distance_to_border, foot};
use crate::rings::inset;
use crate::stack::WALL_WIDTH;
use cad::Result;

/// The hole through which a 1/4" screw goes without its thread.
pub const CLEARANCE: f64 = 7.5;
/// The round recess for the head of a top screw, in the back of the panels base.
pub const TOP_HEAD: f64 = 14.0;
/// How deep the head of a top screw is sunk.
pub const TOP_HEAD_DEPTH: f64 = 4.0;
/// How deep the head of a base screw is sunk into the back panel, so that it is not seen.
pub const BASE_HEAD_DEPTH: f64 = 6.35;
/// The outer diameter of an insert, which has a 1/4"-20 thread inside.
pub const INSERT: f64 = 12.7;
/// How deep the blind hole for an insert is: 1 mm more than the insert is long.
pub const INSERT_POCKET: f64 = 12.7 + 1.0;
/// The least wood of the top design in front of an insert.
pub const TOP_WEB: f64 = 5.0;

/// How far from the outline the top screws stand.
const TOP_INSET: f64 = 27.85;
/// How far from the outline the base screws stand: the insert is then clear of the rebate for the panels.
const BASE_INSET: f64 = 24.9;
/// Two screws, or a screw and a dowel, are at least this far apart: two inserts.
const APART: f64 = 2.0 * INSERT;
/// The least distance to the seam.
const FROM_SEAM: f64 = 40.0;
/// The least distance to a light.
const FROM_LIGHT: f64 = 15.0;

/// What the screws have to keep away from, and where they may stand.
#[derive(Clone, Copy, Debug)]
pub struct Site<'a> {
    /// The outline of the sign.
    pub outline: &'a [Point],
    /// The seam between the halves.
    pub seam: &'a [Point],
    /// The outlines of half A and half B.
    pub halves: &'a [Vec<Point>; 2],
    /// The dowels in each half.
    pub dowels: &'a [Vec<Point>; 2],
    /// All lights.
    pub lights: &'a [Point],
    /// The middle lines of the strips of the panels base. A base screw under a strip has wood on both sides.
    pub strips: &'a [Line],
}

/// The places of all screws, in half A and in half B.
#[derive(Clone, Debug, PartialEq)]
pub struct Screws {
    /// The screws that hold the top design.
    pub top: [Vec<Point>; 2],
    /// The screws that hold the panels base.
    pub base: [Vec<Point>; 2],
}

impl Screws {
    /// Finds the places. The original does it once per layer and always gets the same ones; here all layers share them.
    pub fn place(site: &Site) -> Result<Screws> {
        let keep_out = KeepOut::of(site)?;
        let nodes = base::nodes(site)?;
        let top = top::places(site, &keep_out, &nodes)?;
        let base = base::places(site, &keep_out, &nodes, &top)?;
        Ok(Screws { top, base })
    }
}

/// Where no screw may stand.
struct KeepOut<'a> {
    site: &'a Site<'a>,
    /// Inside of the wall, where the light is.
    cavity: Vec<Point>,
}

impl<'a> KeepOut<'a> {
    fn of(site: &'a Site<'a>) -> Result<KeepOut<'a>> {
        Ok(KeepOut { site, cavity: inset(site.outline, WALL_WIDTH)? })
    }

    /// What a screw at this place in this half would come too close to.
    fn reason(&self, half: usize, place: Point) -> Option<&'static str> {
        let to_seam = self.site.seam.windows(2).map(|part| foot(place, (part[0], part[1])).distance);
        if to_seam.fold(f64::INFINITY, f64::min) < FROM_SEAM {
            Some("seam")
        } else if !clear_of(place, &self.site.dowels[half], APART) {
            Some("dowel")
        } else if !clear_of(place, self.site.lights, FROM_LIGHT) {
            Some("led")
        } else if contains(&self.cavity, place) || distance_to_border(place, &self.cavity) < INSERT / 2.0 {
            Some("cavity")
        } else {
            None
        }
    }
}

/// Whether a place is at least this far from all others.
fn clear_of(place: Point, others: &[Point], apart: f64) -> bool {
    others.iter().all(|other| distance(place, *other) >= apart)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::rings::inset;
    use crate::stack::{PANELS_BASE, POLYCARBONATE, TOP_DESIGN};

    /// A square of two metres, cut in the middle, with one light in the middle of each half, one dowel in each lip and two
    /// strips.
    pub struct Square {
        outline: Vec<Point>,
        seam: [Point; 2],
        halves: [Vec<Point>; 2],
        dowels: [Vec<Point>; 2],
        strips: [Line; 2],
    }

    pub const SQUARE: fn() -> Square = || Square {
        outline: vec![(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)],
        seam: [(1000.0, 2010.0), (1000.0, -10.0)],
        halves: [
            vec![(0.0, 0.0), (1000.0, 0.0), (1000.0, 2000.0), (0.0, 2000.0)],
            vec![(1000.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (1000.0, 2000.0)],
        ],
        dowels: [vec![(8.8, 1000.0)], vec![(1991.2, 1000.0)]],
        // One crosses both sides, the other ends 40 mm short of the lower side.
        strips: [((0.0, 500.0), (2000.0, 500.0)), ((400.0, 65.0), (400.0, 500.0))],
    };

    impl Square {
        pub fn site(&self) -> Site<'_> {
            Site {
                outline: &self.outline,
                seam: &self.seam,
                halves: &self.halves,
                dowels: &self.dowels,
                lights: &[(500.0, 1000.0), (1500.0, 1000.0)],
                strips: &self.strips,
            }
        }
    }

    #[test]
    fn six_and_four_screws_stand_in_each_half() {
        let square = SQUARE();
        let site = square.site();
        let screws = Screws::place(&site).unwrap();
        let cavity = inset(site.outline, WALL_WIDTH).unwrap();
        for half in 0..2 {
            assert_eq!((screws.top[half].len(), screws.base[half].len()), (6, 4));
            let all: Vec<Point> = screws.top[half].iter().chain(&screws.base[half]).copied().collect();
            for (index, place) in all.iter().enumerate() {
                assert!(contains(&site.halves[half], *place) && !contains(&cavity, *place), "{place:?}");
                assert!((place.0 - 1000.0).abs() >= FROM_SEAM && clear_of(*place, &site.dowels[half], APART));
                assert!(clear_of(*place, &all[index + 1..], APART - 0.002), "{place:?}");
            }
        }
        // A strip that ends short of the ring still has a screw under it.
        assert!(screws.base[0].contains(&(24.9, 500.0)) && screws.base[0].contains(&(400.0, 24.9)));
        assert!(screws.base[1].contains(&(1975.1, 500.0)));
    }

    #[test]
    fn a_half_full_of_dowels_has_no_place() {
        let mut square = SQUARE();
        square.dowels[1] = (0..400).map(|step| (1972.0, 5.0 * step as f64)).collect();
        square.dowels[1].extend(
            (0..200).flat_map(|step| [(1000.0 + 5.0 * step as f64, 27.0), (1000.0 + 5.0 * step as f64, 1973.0)]),
        );
        let stop = Screws::place(&square.site()).unwrap_err();
        assert!(stop.text.starts_with("place_fasteners: half B could only seat 0 of 6"), "{}", stop.text);
    }

    /// The rows of the original's table of checks that compare only fixed numbers: 1, 3, 8 and 13.
    #[test]
    fn the_fixed_measures_go_together() {
        // A 1" screw goes through the panels base and 10.35 mm into the insert, which is 12.7 mm long.
        let held = 25.4 + TOP_HEAD_DEPTH - PANELS_BASE;
        assert!((held - 10.35).abs() < 1e-9 && held >= 0.6 * 12.7);
        assert!(6.35 < CLEARANCE && CLEARANCE <= 8.35 && INSERT >= 10.35);
        // At least 4 mm of the panels base and 5 mm of the top design stay in front of an insert.
        assert!(PANELS_BASE - INSERT_POCKET >= 4.0 && TOP_DESIGN - INSERT_POCKET >= TOP_WEB);
        assert!(PANELS_BASE - POLYCARBONATE - TOP_HEAD_DEPTH >= 8.0);
        // A 3/16" rebate leaves the insert of a base screw under full wood.
        assert!(BASE_INSET + INSERT / 2.0 <= WALL_WIDTH - 4.7625);
    }
}
