// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A part in one turn as convex pieces, and the small helpers of the search about shapes.

use super::convex::{self, Convex};
use super::outline::Outline;
use super::{placement, simpler};
use num::{Error, Result, Vec2};

/// One part in one turn.
pub struct Shape {
    pub angle: f64,
    pub mirrored: bool,
    /// Its convex pieces, around the origin of the part.
    pub pieces: Vec<Vec<Vec2>>,
    pub low: Vec2,
    pub high: Vec2,
    /// A point inside its material.
    pub inside: Vec2,
    /// How far the true outline may reach beyond the box of the polygons.
    pub beyond: f64,
}

pub fn shape(outline: &Outline, angle: f64, mirrored: bool, (tolerance, room): (f64, f64)) -> Result<Shape> {
    let matrix = placement(angle, mirrored, Vec2::new(0.0, 0.0));
    // The directions of the part that end up along the axes of the plate.
    let ways: Vec<Vec2> = [Vec2::new(matrix.x.x, matrix.y.x), Vec2::new(matrix.x.y, matrix.y.y)]
        .iter()
        .flat_map(|&w| [w, Vec2::new(-w.x, -w.y)])
        .collect();
    let turned = |p: &Vec2| Vec2::new(matrix.x.x * p.x + matrix.y.x * p.y, matrix.x.y * p.x + matrix.y.y * p.y);
    let mut loops: Vec<Vec<Vec2>> =
        outline.polygons(tolerance, &ways)?.iter().map(|ring| ring.iter().map(turned).collect()).collect();
    if mirrored {
        loops.iter_mut().for_each(|ring| ring.reverse());
    }
    simpler::fill(&mut loops, room);
    let (low, high) = box_of(loops[0].iter());
    let pieces = convex::pieces(&loops)?;
    let Some(first) = pieces.first() else { return Err(Error::argument("an outline has no area")) };
    let inside = first.iter().fold(Vec2::new(0.0, 0.0), |sum, p| sum + *p) * (1.0 / first.len() as f64);
    Ok(Shape { angle, mirrored, pieces, low, high, inside, beyond: 0.0 })
}

/// Do two turns give the same outline, moved? Then one of them is enough.
pub fn same(a: &Shape, b: &Shape) -> bool {
    let key = |s: &Shape| {
        let mut points: Vec<(i64, i64)> = s
            .pieces
            .iter()
            .flatten()
            .map(|p| (((p.x - s.low.x) * 1e6).round() as i64, ((p.y - s.low.y) * 1e6).round() as i64))
            .collect();
        points.sort_unstable();
        points.dedup();
        points
    };
    (a.high.x - a.low.x - (b.high.x - b.low.x)).abs() < 1e-6
        && (a.high.y - a.low.y - (b.high.y - b.low.y)).abs() < 1e-6
        && key(a) == key(b)
}
pub fn sums(a: &[Vec<Vec2>], b: &[Vec<Vec2>], distance: f64) -> Vec<Convex> {
    let disc = convex::disc(distance);
    let mut pieces = Vec::with_capacity(a.len() * b.len());
    for one in b {
        let turned: Vec<Vec2> = one.iter().map(|p| Vec2::new(-p.x, -p.y)).collect();
        for other in a {
            let mut points = convex::sum(other, &turned);
            if distance > 0.0 {
                points = convex::sum(&points, &disc);
            }
            if points.len() > 1 {
                pieces.push(Convex::new(points));
            }
        }
    }
    pieces
}

pub fn box_of<'a>(points: impl Iterator<Item = &'a Vec2>) -> (Vec2, Vec2) {
    points.fold((Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)), |(l, h), p| {
        (Vec2::new(l.x.min(p.x), l.y.min(p.y)), Vec2::new(h.x.max(p.x), h.y.max(p.y)))
    })
}

/// Whether a point lies in the area between the loops, counted by the crossings of a ray.
pub fn lies_in(loops: &[Vec<Vec2>], p: Vec2) -> bool {
    let mut odd = false;
    for ring in loops {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * ((p.y - a.y) / (b.y - a.y)) {
                odd = !odd;
            }
        }
    }
    odd
}
