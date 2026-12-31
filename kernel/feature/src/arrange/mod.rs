// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts laid out on plates by their true outlines: nesting, as laser, water jet and leather cutting need it. `boxes`
//! packs boxes into containers and rectangles on plates.
//!
//! The method. Every outline is replaced by a polygon whose chords are at most [`Nesting::tolerance`] from the true
//! curves, and the polygon is cut into convex pieces (Hertel and Mehlhorn, "Fast triangulation of simple polygons",
//! 1983). The places where a part B may not stand beside a part A are the sums A ⊕ (−B) ⊕ disc of their pieces, the
//! no-fit polygon (Ghosh, "A unified computational framework for Minkowski operations", 1991; Bennell and Oliveira, "A
//! tutorial in irregular shape packing problems", 2009). The disc has the radius of the gap, plus the tolerance of each
//! outline with curves, so nothing can come too close. Each part, the large ones first, takes the free place with the
//! smallest x, then the smallest y, over all its allowed turns (bottom-left fill; Gomes and Oliveira, "A 2-exchange
//! heuristic for nesting problems", 2002). Such a place is a corner of the forbidden region, so holes and bays are
//! found too. Holes and bays that are too narrow for every part are filled beforehand. Then the order of the parts is
//! changed again and again and the best layout is kept (as Burke, Hellier, Kendall and Whitwell, "A new
//! bottom-left-fill heuristic algorithm for the two-dimensional irregular packing problem", 2006, do with a tabu
//! search; here the random numbers have a fixed seed).
//!
//! At the end the layout is checked on the exact curves ([`check_layout`]).

mod boxes;
mod check;
mod convex;
mod improve;
mod outline;
mod pack;
mod shape;
mod simpler;

pub use boxes::{
    Arrangement, Board, Box3, Container, Filled, Packing, PlacedBox, Pose, Poses, Rect, arrange_boxes,
    arrange_rectangles,
};
pub use check::{check_layout, clearance};

use area2d::{Area, Border};
use geom::Segment;
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// The most placed copies that one call takes.
pub const MOST_COPIES: usize = 1000;
/// The most plates that one call takes.
pub const MOST_PLATES: usize = 100;
/// The most turns that one part may have.
pub const MOST_TURNS: usize = 360;

/// A part to lay out.
#[derive(Clone, Debug)]
pub struct Part {
    /// The outline with its holes, in the plane z = 0, in millimetres.
    pub outline: Area,
    /// How many copies are wanted.
    pub count: usize,
    /// The angles by which a copy may be turned, counter-clockwise in radians. Not empty.
    pub turns: Vec<f64>,
    /// Whether a copy may also be turned over: mirrored at the y axis before it is turned.
    pub mirror: bool,
}

impl Part {
    /// One copy that stays as it lies.
    pub fn new(outline: Area) -> Part {
        Part { outline, count: 1, turns: vec![0.0], mirror: false }
    }
}

/// A plate to lay parts on: a rectangle, a disc, a hide with holes where it has faults.
#[derive(Clone, Debug)]
pub struct Plate {
    /// The outline of the plate. Its holes are places that no part may cover.
    pub outline: Area,
    /// How many such plates there are.
    pub count: usize,
}

/// How to lay the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nesting {
    /// The least distance between two parts, in millimetres, 0 or more.
    pub gap: f64,
    /// The least distance between a part and the border of its plate, in millimetres, 0 or more.
    pub margin: f64,
    /// How many changed orders are tried after the first ones, at most 10,000. The search also ends when it has done
    /// its largest number of steps, so a hard task may try fewer.
    pub rounds: usize,
    /// How far a chord of the polygons may be from its curve, in millimetres, at least 0.001. Beside curves the
    /// distance between parts is up to twice this larger than the gap.
    pub tolerance: f64,
    /// Whether it is an error when a copy finds no place.
    pub all: bool,
}

impl Default for Nesting {
    fn default() -> Nesting {
        Nesting { gap: 0.0, margin: 0.0, rounds: 30, tolerance: 0.05, all: false }
    }
}

/// One copy at its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The number of the part in the list that was given.
    pub part: usize,
    /// The number of this copy of it, from 0.
    pub copy: usize,
    /// The number of the opened plate, from 0: an index into [`Layout::plates`].
    pub plate: usize,
    /// The turn, counter-clockwise in radians, one of the part's.
    pub angle: f64,
    /// Whether it was mirrored at the y axis before it was turned.
    pub mirrored: bool,
    /// The shift after mirror and turn, in millimetres.
    pub shift: Vec2,
    /// Mirror, turn and shift in one: from the coordinates of the part to those of the plate.
    pub matrix: Matrix,
}

impl Placed {
    /// The borders of the part where this copy lies.
    pub fn borders(&self, outline: &Area) -> Result<Vec<Border>> {
        moved_borders(&outline.borders, &self.matrix)
    }
}

/// What lies on one opened plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateUse {
    /// The number of the plate in the list that was given.
    pub kind: usize,
    /// The area of the plate without its holes, in square millimetres.
    pub area: f64,
    /// The area of the parts on it without their holes, in square millimetres.
    pub used: f64,
    /// From the left side of the plate to the rightmost part, plus the margin: the length of the strip that is used,
    /// in millimetres.
    pub length: f64,
    /// The same from the lower side to the highest part.
    pub height: f64,
}

impl PlateUse {
    /// The area of the parts over the area of the plate.
    pub fn density(&self) -> f64 {
        self.used / self.area
    }
}

/// What [`arrange`] found.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The copies that found a place, in the order of the parts and copies.
    pub placed: Vec<Placed>,
    /// Part and copy of those that found none.
    pub left: Vec<(usize, usize)>,
    /// The plates that were opened.
    pub plates: Vec<PlateUse>,
}

/// The turns 0, `step`, 2 `step`, ... below a whole turn, in radians. A step that divides a whole turn gives an even
/// set. At most [`MOST_TURNS`].
pub fn turns_every(step: f64) -> Result<Vec<f64>> {
    if !(step.is_finite() && step > 0.0) {
        return Err(Error::argument("the step between turns has to be above 0"));
    }
    let count = (TAU / step - 1e-9).ceil().max(1.0);
    if count > MOST_TURNS as f64 {
        return Err(Error::limit(format!("more than {MOST_TURNS} turns")));
    }
    Ok((0..count as usize).map(|k| k as f64 * step).collect())
}

/// Lays copies of the parts on the plates, so that no two come nearer to each other than the gap and none comes nearer
/// to the border of its plate, or to a hole in it, than the margin.
///
/// The plates are used in the order of the list; a new one is opened only when a copy fits on none of those that are
/// open. A plate on which the copy does not fit stays unused for now. Copies that fit nowhere come back in
/// [`Layout::left`], or are an error when [`Nesting::all`] is set. The same input gives the same layout.
///
/// Errors: `Argument` for no parts, no plates, no turns, an open or crossing outline, or a number that is no number;
/// `Limit` above [`MOST_COPIES`], [`MOST_PLATES`] or [`MOST_TURNS`], or when one layout takes too many steps;
/// `Refused` for [`Nesting::all`] when something is left; `Broken` when the check of the result fails.
pub fn arrange(parts: &[Part], plates: &[Plate], nesting: &Nesting) -> Result<Layout> {
    check_input(parts, plates, nesting)?;
    let layout = improve::search(parts, plates, nesting)?;
    if nesting.all && !layout.left.is_empty() {
        let (part, copy) = layout.left[0];
        return Err(Error::refused(format!(
            "{} copies found no place, the first one copy {copy} of part {part}",
            layout.left.len()
        )));
    }
    check_layout(parts, plates, nesting, &layout)?;
    Ok(layout)
}

fn check_input(parts: &[Part], plates: &[Plate], nesting: &Nesting) -> Result<()> {
    let Nesting { gap, margin, rounds, tolerance, .. } = *nesting;
    let ordinary = |x: f64| x.is_finite() && (0.0..=1e6).contains(&x);
    if !ordinary(gap) || !ordinary(margin) {
        return Err(Error::argument("gap and margin have to be between 0 and 1,000,000 mm"));
    }
    if !(tolerance.is_finite() && tolerance >= 0.001) {
        return Err(Error::argument("the tolerance has to be at least 0.001 mm"));
    }
    if rounds > 10_000 {
        return Err(Error::limit("more than 10,000 rounds"));
    }
    if parts.is_empty() {
        return Err(Error::argument("no parts to lay out"));
    }
    if plates.iter().all(|plate| plate.count == 0) {
        return Err(Error::argument("no plates"));
    }
    let total = |counts: &mut dyn Iterator<Item = usize>| counts.fold(0, usize::saturating_add);
    if total(&mut parts.iter().map(|p| p.count)) > MOST_COPIES || parts.len() > MOST_COPIES {
        return Err(Error::limit(format!("more than {MOST_COPIES} copies")));
    }
    if total(&mut plates.iter().map(|p| p.count)) > MOST_PLATES || plates.len() > MOST_PLATES {
        return Err(Error::limit(format!("more than {MOST_PLATES} plates")));
    }
    for part in parts {
        if part.turns.is_empty() {
            return Err(Error::argument("a part has no allowed turn"));
        }
        if part.turns.len() > MOST_TURNS {
            return Err(Error::limit(format!("more than {MOST_TURNS} turns")));
        }
        if part.turns.iter().any(|t| !t.is_finite()) {
            return Err(Error::argument("a turn is not a number"));
        }
    }
    Ok(())
}

/// Mirrored, turned and shifted: the matrix of a placement. Turns by quarters are exact.
fn placement(angle: f64, mirrored: bool, shift: Vec2) -> Matrix {
    let quarters = angle / (TAU / 4.0);
    let (sin, cos) = if (quarters - quarters.round()).abs() < 1e-12 {
        [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][quarters.round().rem_euclid(4.0) as usize]
    } else {
        angle.sin_cos()
    };
    let side = if mirrored { -1.0 } else { 1.0 };
    Matrix {
        x: Vec3::new(cos * side, sin * side, 0.0),
        y: Vec3::new(-sin, cos, 0.0),
        z: Vec3::Z,
        origin: Vec3::new(shift.x, shift.y, 0.0),
    }
}

fn moved_borders(borders: &[Border], matrix: &Matrix) -> Result<Vec<Border>> {
    let moved = |(name, segment): &(u32, Segment)| {
        let segment = segment.moved(matrix).ok_or_else(|| Error::broken("a placement does not keep shapes"))?;
        Ok((*name, segment))
    };
    borders.iter().map(|border| border.iter().map(moved).collect()).collect()
}
