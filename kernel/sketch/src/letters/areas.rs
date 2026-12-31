// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the outline of a letter to areas of a sketch.

use super::curves::{Curves, Natural};
use super::outline::{Contour, Outline, Piece};
use super::parts::parts;
use crate::area::in_space;
use crate::plane::REACH;
use crate::{Area, Border};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec2, Vec3};
use std::sync::Arc;

/// Where a letter stands, how large it is and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Where the origin of the letter lies, in millimetres.
    pub origin: Vec2,
    /// What a step of one font unit to the right becomes, in millimetres. Its length is the size of the letter.
    pub right: Vec2,
    /// What a step of one font unit upwards becomes. When it points to the right side of `right`, the letter is
    /// mirrored.
    pub up: Vec2,
}

/// The areas of a letter in its place, with the curves of the font: [`areas_in`] with [`Curves::Font`].
pub fn areas(outline: &Outline, spot: Spot, next: &mut u32) -> Result<Vec<Area>> {
    areas_in(outline, spot, Curves::Font, next)
}

/// The areas of a letter in its place, one for each part that doesn't hang together with the others. Every line and every
/// curve of the font is one segment, with a number of its own from `next` on. `curves` says which curves these are.
///
/// A point belongs to the letter unless as many of its loops go around it one way as the other. Loops that cross or touch
/// are joined: where another loop covers a piece of a border, the piece is left out, and the rest keeps its number.
pub fn areas_in(outline: &Outline, spot: Spot, curves: Curves, next: &mut u32) -> Result<Vec<Area>> {
    let near = |p: Vec2| p.x.abs() <= REACH && p.y.abs() <= REACH;
    let flat_spot = spot.right.cross(spot.up) == 0.0;
    if flat_spot || ![spot.origin, spot.right, spot.up].into_iter().all(near) {
        return Err(Error::refused(
            "a letter has no place: its axes have no size, or a number is none or beyond reach",
        ));
    }
    let placed = |p: Vec2| near(spot.origin + spot.right * p.x + spot.up * p.y);
    let fits = |contour: &Contour| {
        placed(contour.start)
            && contour.pieces.iter().all(|piece| match *piece {
                Piece::Line(end) => placed(end),
                Piece::Quadratic(one, end) => placed(one) && placed(end),
                Piece::Cubic(one, two, end) => placed(one) && placed(two) && placed(end),
            })
    };
    if !outline.contours.iter().all(fits) {
        return Err(Error::refused(format!("a letter has a number that is none, or reaches beyond {REACH:e} mm")));
    }
    let mirrored = spot.right.cross(spot.up) < 0.0;
    let place = |contour: &Contour| {
        let contour = contour.moved(spot.origin, spot.right, spot.up);
        if mirrored { contour.reversed() } else { contour }
    };
    // Contours that are apart in the font could meet with other curves.
    let apart = |_: &Vec<Vec<Contour>>| curves == Curves::Font || parts(&curves.outline(outline)).is_some();
    let Some(parts) = parts(outline).filter(apart) else {
        let placed = Outline { contours: outline.contours.iter().map(place).collect() };
        return Ok(area2d::join(&loops(&placed, curves, next))?.into_iter().map(in_space).collect());
    };
    let mut out = Vec::new();
    for part in parts {
        let part: Vec<Contour> = part.iter().map(place).collect();
        let drawn: Vec<Contour> = part.iter().map(|contour| curves.contour(contour)).collect();
        let size = drawn.iter().map(|contour| contour.area()).sum();
        let from = part[0].start;
        let moment = drawn.iter().fold(Vec2::ZERO, |sum, contour| sum + contour.moment(from));
        let centre = from + moment / size;
        let borders = part.iter().map(|contour| border(contour, curves, next)).collect();
        out.push(Area { place: Frame::WORLD, borders, size, centre: flat(centre) });
    }
    Ok(out)
}

fn flat(p: Vec2) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}

/// The borders of all contours. One that is a single point goes around nothing.
pub(super) fn loops(outline: &Outline, curves: Curves, next: &mut u32) -> Vec<Border> {
    outline.contours.iter().map(|contour| border(contour, curves, next)).filter(|border| !border.is_empty()).collect()
}

fn border(contour: &Contour, curves: Curves, next: &mut u32) -> Border {
    let mut out = Vec::new();
    for (start, piece) in contour.walk() {
        if let Some(segment) = segment(start, piece, curves) {
            out.push((*next, segment));
            *next += 1;
        }
    }
    out
}

/// A piece as a curve in the plane z = 0, `None` for a piece without a length.
fn segment(start: Vec2, piece: Piece, curves: Curves) -> Option<Segment> {
    if let Some(Natural { knot, points }) = curves.spline(start, piece) {
        let knots = vec![0.0, 0.0, 0.0, 0.0, knot, 1.0, 1.0, 1.0, 1.0];
        return Some(spline(3, knots, &points));
    }
    let points = match piece {
        Piece::Line(end) => {
            let way = flat(end - start);
            let curve = Curve::Line { origin: flat(start), direction: way.unit()? };
            return Some(Segment { curve, start: 0.0, end: way.length() });
        }
        Piece::Quadratic(a, end) => vec![start, a, end],
        Piece::Cubic(a, b, end) => vec![start, a, b, end],
    };
    if points.iter().all(|&p| p == start) {
        return None;
    }
    let mut knots = vec![0.0; points.len()];
    knots.extend(vec![1.0; points.len()]);
    Some(spline(points.len() - 1, knots, &points))
}

fn spline(degree: usize, knots: Vec<f64>, points: &[Vec2]) -> Segment {
    let points = points.iter().copied().map(flat).collect();
    let curve = Curve::Spline(Arc::new(Spline { degree, knots, points, weights: Vec::new() }));
    Segment { curve, start: 0.0, end: 1.0 }
}
