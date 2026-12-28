// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bold letters made of plain ones: the sum of a letter and a rectangle.
//!
//! The border of a sum is made of the border of the letter, each piece moved to the side of the rectangle that lies
//! farthest out there, with a straight line wherever that side changes. This is the convolution of two borders: Guibas,
//! Ramshaw and Stolfi, "A kinetic framework for computational geometry" (1983). A point belongs to the sum where the new
//! lines go around it, and all curves are moved ones of the font.

use super::areas::loops;
use super::curves::Curves;
use super::outline::{Contour, Outline, Piece};
use super::parts::{parts, split};
use geom::{Curve, Segment};
use num::{Error, Result, Vec2};

/// A letter that is wider by `size` to the right and higher by half of it on both sides.
pub(super) fn bold(outline: &Outline, size: f64) -> Result<Outline> {
    let clean = match parts(outline) {
        Some(parts) => parts.concat(),
        None => {
            let joined = area2d::join(&loops(outline, Curves::Font, &mut 0))?;
            let borders = joined.iter().flat_map(|area| &area.borders);
            borders.map(|border| contour(border.iter().map(|(_, segment)| segment))).collect::<Result<_>>()?
        }
    };
    let mut out = Outline::default();
    for contour in clean {
        // A hole in which the square finds no room is gone. The lines around it would not tell.
        let alone = Outline { contours: vec![contour] };
        let hole = alone.area() < 0.0;
        let within = alone.bounds().is_some_and(|(low, high)| (high.x - low.x).max(high.y - low.y) <= size);
        if hole && within {
            continue;
        }
        for contour in &alone.contours {
            let wide = swept(contour, Vec2::ZERO, Vec2::new(size, 0.0));
            out.contours.push(swept(&wide, Vec2::new(0.0, -size / 2.0), Vec2::new(0.0, size / 2.0)));
        }
    }
    Ok(out)
}

/// The border of everything that a contour covers on its way from `from` to `to`, a step along x or along y.
fn swept(contour: &Contour, from: Vec2, to: Vec2) -> Contour {
    let way = to - from;
    // The area lies on the left of the contour. Where the contour goes across the way with the way on its right side,
    // the end of the way is the outer one.
    let mut pieces: Vec<(Vec2, Piece, f64)> = Vec::new();
    for (start, piece) in contour.walk() {
        for (start, piece) in turning(start, piece, way) {
            pieces.push((start, piece, way.cross(piece.end() - start)));
        }
    }
    // Pieces along the way belong to either end of it: they stay with the one before.
    let Some(&(.., last)) = pieces.iter().rev().find(|(.., side)| *side != 0.0) else { return contour.clone() };
    let step = |side: f64| if side > 0.0 { to } else { from };
    let mut now = step(last);
    let begin = contour.start + now;
    let mut out = Contour { start: begin, pieces: Vec::new() };
    for (start, piece, side) in pieces {
        let next = if side == 0.0 { now } else { step(side) };
        if next != now {
            out.pieces.push(Piece::Line(start + next));
            now = next;
        }
        out.pieces.push(match piece {
            Piece::Line(a) => Piece::Line(a + now),
            Piece::Quadratic(a, b) => Piece::Quadratic(a + now, b + now),
            Piece::Cubic(a, b, c) => Piece::Cubic(a + now, b + now, c + now),
        });
    }
    out
}

/// The parts of a piece between the points where it runs along a direction.
fn turning(start: Vec2, piece: Piece, way: Vec2) -> Vec<(Vec2, Piece)> {
    let height = |a: Vec2, b: Vec2| way.cross(b - a);
    // The slope across the way, as a + b t + c t².
    let (a, b, c) = match piece {
        Piece::Line(_) => return vec![(start, piece)],
        Piece::Quadratic(p, q) => (height(start, p), height(p, q) - height(start, p), 0.0),
        Piece::Cubic(p, q, r) => {
            let (u, v, w) = (height(start, p), height(p, q), height(q, r));
            (u, 2.0 * (v - u), u - 2.0 * v + w)
        }
    };
    let root = (b * b - 4.0 * a * c).max(0.0).sqrt();
    let q = -0.5 * (b + if b < 0.0 { -root } else { root });
    let mut cuts: Vec<f64> = [a / q, q / c].into_iter().filter(|t| (1e-9..=1.0 - 1e-9).contains(t)).collect();
    cuts.sort_by(f64::total_cmp);
    let (mut out, mut rest, mut done) = (Vec::new(), (start, piece), 0.0);
    for t in cuts {
        if t > done {
            let [first, last] = split(rest.0, rest.1, (t - done) / (1.0 - done));
            out.push(first);
            (rest, done) = (last, t);
        }
    }
    out.push(rest);
    out
}

/// A border of lines and Bézier curves, or pieces of them, as a contour.
fn contour<'a>(border: impl Iterator<Item = &'a Segment>) -> Result<Contour> {
    let mut pieces = Vec::new();
    let mut start = None;
    for segment in border {
        let flat = |p: num::Vec3| Vec2::new(p.x, p.y);
        start.get_or_insert(flat(segment.start_point()));
        let end = flat(segment.end_point());
        pieces.push(match &segment.curve {
            Curve::Line { .. } => Piece::Line(end),
            Curve::Spline(spline) => {
                let points: Vec<Vec2> = spline.points.iter().map(|&p| flat(p)).collect();
                // The points of the piece from s to t are mixed ones: k steps with t, the others with s.
                let mixed = |turns: &[f64]| {
                    let mut points = points.clone();
                    for &t in turns {
                        for i in 1..points.len() {
                            points[i - 1] = points[i - 1] + (points[i] - points[i - 1]) * t;
                        }
                        points.pop();
                    }
                    points[0]
                };
                let (s, t) = (segment.start, segment.end);
                match points.len() {
                    3 => Piece::Quadratic(mixed(&[s, t]), end),
                    4 => Piece::Cubic(mixed(&[s, s, t]), mixed(&[s, t, t]), end),
                    _ => return Err(Error::broken("a letter with a curve that is no Bézier curve")),
                }
            }
            _ => return Err(Error::broken("a letter with a curve that is no Bézier curve")),
        });
    }
    let start = start.unwrap_or(Vec2::ZERO);
    match pieces.last_mut() {
        Some(Piece::Line(end) | Piece::Quadratic(_, end) | Piece::Cubic(_, _, end)) => *end = start,
        None => {}
    }
    Ok(Contour { start, pieces })
}
