// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Grilles: many equal openings that lie wholly inside an outline.

use super::bands::{circle, grown, ring};
use super::fill::{least, raised, removed, size, solid};
use crate::checks::near;
use crate::extrude::straight;
use body::measure::bounds;
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

/// More openings than this are refused: then the step between them is most likely a mistake.
const MOST: usize = 10_000;
/// Marks the border of the outline among those of the openings.
const OUTLINE: u32 = u32::MAX;

/// The shape of one opening. Lengths are in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Opening {
    /// A circle with this diameter.
    Round(f64),
    /// A square with this side.
    Square(f64),
    /// Six equal sides, two of them along y of the grid; the distance between opposite sides.
    Hexagon(f64),
    /// A slot along x of the grid with round ends.
    Slot {
        /// From end to end, larger than the width.
        length: f64,
        /// Twice the radius of its ends.
        width: f64,
    },
}

/// Where the openings lie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// The middle of one opening, in the coordinates of the outline.
    pub start: Vec3,
    /// From one opening to the next in a row, and from one row to the next.
    pub step: [f64; 2],
    /// Every second row is shifted by half a step. With rows √3/2 steps apart each opening has six equal neighbours.
    pub shifted: bool,
    /// How far the rows are turned, in radians, counter-clockwise from x of the plane.
    pub turn: f64,
}

/// A field of openings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grille {
    /// The shape of each opening.
    pub opening: Opening,
    /// Their places.
    pub grid: Grid,
    /// Between the openings and the outline, in millimetres, at least. Measured to the outline moved inwards, whose
    /// corners stay sharp.
    pub margin: f64,
    /// Down from the plane, in millimetres. None goes through all.
    pub depth: Option<f64>,
}

impl Opening {
    fn border(&self, centre: Vec3, turn: f64) -> Result<Border> {
        let at = |x: f64, y: f64| {
            let (sin, cos) = turn.sin_cos();
            centre + Vec3::new(x * cos - y * sin, x * sin + y * cos, 0.0)
        };
        match *self {
            Opening::Round(diameter) => Ok(circle(centre, size("the diameter of an opening", diameter)? / 2.0)),
            Opening::Square(side) => {
                let half = size("the side of an opening", side)? / 2.0;
                ring(&[at(-half, -half), at(half, -half), at(half, half), at(-half, half)])
            }
            Opening::Hexagon(across) => {
                let half = size("the width of an opening", across)? / 2.0;
                let side = half * 2.0 / 3f64.sqrt();
                let corners = [(0.0, -side), (half, -side / 2.0), (half, side / 2.0)];
                let all = corners.into_iter().chain(corners.into_iter().map(|(x, y)| (-x, -y)));
                ring(&all.map(|(x, y)| at(x, y)).collect::<Vec<_>>())
            }
            Opening::Slot { length, width } => {
                let radius = size("the width of an opening", width)? / 2.0;
                let half = size("how much longer than wide a slot is", length - width)? / 2.0;
                let arc = |x: f64, start: f64| {
                    let frame = Frame { origin: at(x, 0.0), ..Frame::WORLD };
                    Segment { curve: Curve::Circle { frame, radius }, start: start + turn, end: start + turn + PI }
                };
                let (right, left) = (arc(half, -FRAC_PI_2), arc(-half, FRAC_PI_2));
                let above = straight([right.end_point(), left.start_point()])?;
                let below = straight([left.end_point(), right.start_point()])?;
                Ok(vec![(0, right), (1, above), (2, left), (3, below)])
            }
        }
    }
}

/// The middles of all openings that fit into an outline, row by row. `outline` holds the borders of one flat area, the
/// outer one counter-clockwise and holes clockwise. Refused when none fits and when the openings overlap.
pub fn openings(outline: &[Border], grille: &Grille) -> Result<Vec<Vec3>> {
    let Grid { start, step, shifted, turn } = grille.grid;
    let margin = least("the margin of a grille", grille.margin)?;
    let step = [size("the step of a grille", step[0])?, size("the step of a grille", step[1])?];
    if !(near(start) && start.z.abs() <= crate::outline::SAME && turn.is_finite()) {
        return Err(Error::argument("a grille needs a place and a turn in the plane of its outline"));
    }
    // A margin below the smallest length is none: the outline moved by it would have edges without length
    let field = grown(outline, if margin > crate::outline::SAME { -margin } else { 0.0 })?;
    let (sin, cos) = turn.sin_cos();
    let (along, across) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
    // The rows and places that can lie in the box around the outline
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for (_, piece) in outline.iter().flatten() {
        let (a, b) = piece.bounds();
        for corner in [a, b, Vec3::new(a.x, b.y, 0.0), Vec3::new(b.x, a.y, 0.0)] {
            for (i, v) in
                [(corner - start).dot(along) / step[0], (corner - start).dot(across) / step[1]].into_iter().enumerate()
            {
                low[i] = low[i].min(v);
                high[i] = high[i].max(v);
            }
        }
    }
    let count = (0..2).map(|i| high[i] - low[i] + 2.0).product::<f64>();
    if !(count <= MOST as f64 && low.iter().chain(&high).all(|v| v.abs() < 1e12)) {
        return Err(Error::refused(format!("a grille of about {count:.0} openings")));
    }
    let mut centres = Vec::new();
    for row in low[1].floor() as i64..=high[1].ceil() as i64 {
        let shift = if shifted && row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        for place in low[0].floor() as i64 - 1..=high[0].ceil() as i64 {
            centres.push(start + along * ((place as f64 + shift) * step[0]) + across * (row as f64 * step[1]));
        }
    }

    // Two openings beside each other and those of the rows above tell whether any overlap.
    let near = |[x, y]: [f64; 2]| along * (x * step[0]) + across * (y * step[1]);
    let half = if shifted { 0.5 } else { 0.0 };
    let one = grille.opening.border(Vec3::ZERO, turn)?;
    for other in [[1.0, 0.0], [half, 1.0], [half - 1.0, 1.0], [half + 1.0, 1.0], [0.0, 2.0]] {
        let other = grille.opening.border(near(other), turn)?;
        if !area2d::common(std::slice::from_ref(&one), &[other])?.is_empty() {
            return Err(Error::refused("the openings of the grille overlap"));
        }
    }

    // What of an opening lies outside of the field carries its number.
    let mut all = Vec::new();
    for (i, centre) in centres.iter().enumerate() {
        all.push(
            grille.opening.border(*centre, turn)?.into_iter().map(|(_, piece)| (i as u32, piece)).collect::<Border>(),
        );
    }
    let marked = |border: &Border| border.iter().map(|(_, piece)| (OUTLINE, piece.clone())).collect::<Border>();
    let field: Vec<Border> = field.iter().flat_map(|area| area.borders.iter().map(marked)).collect();
    let mut fits = vec![!field.is_empty(); centres.len()];
    if !field.is_empty() {
        for area in area2d::cut(&all, &field)? {
            for (number, _) in area.borders.iter().flatten().filter(|(number, _)| *number != OUTLINE) {
                fits[*number as usize] = false;
            }
        }
    }
    let kept: Vec<Vec3> = centres.into_iter().zip(fits).filter(|(_, fits)| *fits).map(|(centre, _)| centre).collect();
    if kept.is_empty() { Err(Error::refused("no opening of the grille fits into its outline")) } else { Ok(kept) }
}

/// The body with a grille. `place` is the plane of the outline, with its normal out of the body. Refused when no opening
/// meets the body, and as in [`openings`].
pub fn grille(shapes: &mut Shapes, body: &Body, place: &Frame, outline: &[Border], grille: &Grille) -> Result<Body> {
    solid("grille", body)?;
    let end = match grille.depth {
        Some(depth) => -size("the depth of a grille", depth)?,
        None => bounds(&body.mesh, place)?.min.z - 1.0,
    };
    if end >= 0.0 {
        return Err(Error::refused("the grille lies below the body"));
    }
    let mut tools = Vec::new();
    for centre in openings(outline, grille)? {
        let border = grille.opening.border(centre, grille.grid.turn)?;
        tools.push(raised(shapes, place, &[border], [end, 0.0], [0.0; 2])?);
    }
    removed(shapes, body, "grille", &tools)
}
