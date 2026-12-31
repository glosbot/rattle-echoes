// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Blocks between two rectangles that are turned to each other.

use super::{Wedge, wedge};
use crate::outline::SAME;
use area2d::triangulate;
use body::{Body, Mesh, Shapes};
use geom::{DISTANCE, Frame, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::PI;
use std::sync::Arc;

/// The fewest and the most steps along each edge. With fewer, the measures of a tiny body are rough; with more, it has
/// over four million triangles.
const STEPS: (usize, usize) = (8, 700);

/// `wedge` with its upper end turned by `turn` around its own middle, in radians, right-handed around z. Straight lines
/// join the corners and the points between them, so the sides are twisted: exact spline surfaces of degree 1 x 1. The two
/// sides that end in a corner of a ridge stay flat. Without a turn, and with a tip, it is `wedge`.
///
/// Refused is what `wedge` refuses, a turn of half a turn and more, and one after which the sides would run through each
/// other: that happens beyond a quarter turn when one end is long where the other one is narrow. A `Limit` for sides
/// that are twisted by more than some 4 m.
pub fn twisted_wedge(shapes: &mut Shapes, place: &Frame, size: &Wedge, turn: f64) -> Result<Body> {
    size.check("a twisted wedge", place)?;
    if turn == 0.0 || size.top == [0.0; 2] {
        return wedge(shapes, place, size);
    }
    let Wedge { bottom: [a, b], top: [c, d], shift: [x, y], height } = *size;
    // Every cross-section is a parallelogram of the area (1-t)² ab + t² cd + t(1-t) (ad + bc) cos(turn).
    let mixed = (a * d + b * c) * turn.cos();
    if turn.is_nan() || turn.abs() >= PI || mixed <= -2.0 * (a * b * c * d).sqrt() * (1.0 - 1e-9) {
        return Err(Error::refused(format!("a wedge twisted by {turn} radians, whose sides run through each other")));
    }
    let (sin, cos) = turn.sin_cos();
    let above = Frame {
        origin: place.point(Vec3::new(x, y, height)),
        x: place.x * cos + place.y * sin,
        y: place.y * cos - place.x * sin,
        z: place.z,
    };
    Twist { ends: [(*place, [a, b]), (above, [c, d])], steps: 0 }.body(shapes)
}

/// Both ends with their frames and sizes, and the number of steps along each edge.
struct Twist {
    ends: [(Frame, [f64; 2]); 2],
    steps: usize,
}

impl Twist {
    /// A corner in the frame of its end, counter-clockwise from the one with the lowest x and y.
    fn flat(&self, end: usize, corner: usize) -> Vec2 {
        let (x, y) = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)][corner % 4];
        let [a, b] = self.ends[end].1;
        Vec2::new(x * a, y * b)
    }

    fn corner(&self, end: usize, corner: usize) -> Vec3 {
        let p = self.flat(end, corner);
        self.ends[end].0.point(Vec3::new(p.x, p.y, 0.0))
    }

    /// How far a side is from a parallelogram: the change of its way up from one corner to the next.
    fn skew(&self, side: usize) -> Vec3 {
        self.corner(1, side + 1) - self.corner(1, side) - self.corner(0, side + 1) + self.corner(0, side)
    }

    /// Does the side end in a corner of the ridge?
    fn is_flat(&self, side: usize) -> bool {
        self.ends[1].1[side % 2] == 0.0
    }

    /// The place on the skin of a ring of points, counted from the first corner. Where the upper end is a ridge, its
    /// points are used from both sides.
    fn number(&self, level: usize, along: usize) -> u32 {
        let (n, along) = (self.steps, along % (4 * self.steps));
        let (side, i) = (along / n, along % n);
        let own = match self.ends[1].1 {
            _ if level < n => along,
            [_, 0.0] => [i, n, n - i, 0][side],
            [0.0, _] => [0, i, n, n - i][side],
            _ => along,
        };
        (4 * n * level + own) as u32
    }

    fn body(mut self, shapes: &mut Shapes) -> Result<Body> {
        // The middle of a cell lies a quarter of its skew beside both diagonals.
        let skew = (0..4).filter(|side| !self.is_flat(*side)).map(|side| self.skew(side).length()).fold(0.0, f64::max);
        let steps = (skew / (4.0 * DISTANCE)).sqrt().ceil();
        if steps > STEPS.1 as f64 {
            return Err(Error::limit(format!("a wedge whose sides are twisted by {skew} mm needs too many facets")));
        }
        self.steps = (steps as usize).max(STEPS.0);
        let n = self.steps;
        let part = |i: usize| i as f64 / n as f64;

        let mut mesh = Mesh::default();
        for level in 0..=n {
            // As many as the numbers on this level: a ridge has the points of one side.
            let ridge = level == n && (self.is_flat(0) || self.is_flat(1));
            let sides = if ridge { usize::from(self.is_flat(0))..usize::from(self.is_flat(0)) + 1 } else { 0..4 };
            for side in sides {
                for i in 0..n + usize::from(ridge) {
                    let [low, high] = [0, 1]
                        .map(|end| self.corner(end, side) * (1.0 - part(i)) + self.corner(end, side + 1) * part(i));
                    mesh.points.push(low * (1.0 - part(level)) + high * part(level));
                }
            }
        }
        for side in 0..4 {
            let surface = shapes.number(self.surface(side)?);
            for (level, i) in (0..n).flat_map(|level| (0..n).map(move |i| (level, side * n + i))) {
                let [a, b, c, d] = [(level, i), (level, i + 1), (level + 1, i + 1), (level + 1, i)]
                    .map(|(level, along)| self.number(level, along));
                for t in [[a, b, c], [a, c, d]] {
                    if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                        mesh.triangles.push(t);
                        mesh.surfaces.push(surface);
                    }
                }
            }
        }
        self.end(shapes, &mut mesh, 0)?;
        if self.ends[1].1.iter().all(|side| *side > 0.0) {
            self.end(shapes, &mut mesh, 1)?;
        }
        mesh.check().map_err(|why| Error::broken(format!("a twisted wedge: {why}")))?;
        Ok(Body { mesh, solid: true })
    }

    /// u runs along the lower edge and v upwards, so the normal points outwards.
    fn surface(&self, side: usize) -> Result<Surface> {
        let [a, b] = [side, side + 1].map(|corner| self.corner(0, corner));
        let [c, d] = [side, side + 1].map(|corner| self.corner(1, corner));
        if self.is_flat(side) {
            let frame = Frame::new(a, (b - a).cross(c - a), b - a);
            let frame = frame.ok_or_else(|| Error::broken("a twisted wedge: a flat side has no area"))?;
            return Ok(Surface::Plane { frame });
        }
        let knots = || vec![0.0, 0.0, 1.0, 1.0];
        Ok(Surface::Spline(Arc::new(SplineSurface {
            degree_u: 1,
            degree_v: 1,
            knots_u: knots(),
            knots_v: knots(),
            points: vec![a, c, b, d],
            weights: Vec::new(),
        })))
    }

    /// The flat face at one end, between the points of the sides.
    fn end(&self, shapes: &mut Shapes, mesh: &mut Mesh, end: usize) -> Result<()> {
        let n = self.steps;
        let point = |along: usize| {
            let (side, t) = (along / n, (along % n) as f64 / n as f64);
            self.flat(end, side) * (1.0 - t) + self.flat(end, side + 1) * t
        };
        let points: Vec<Vec2> = (0..4 * n).map(point).collect();
        let filled = triangulate(&points, &[(0..4 * n as u32).collect()])?;
        if filled.fault > SAME {
            return Err(Error::broken(format!("a twisted wedge: its end crosses itself by {} mm", filled.fault)));
        }
        let surface = shapes.number(Surface::Plane { frame: self.ends[end].0 });
        for t in &filled.triangles {
            let [a, b, c] = t.map(|along| self.number(end * n, along as usize));
            mesh.triangles.push(if end == 1 { [a, b, c] } else { [a, c, b] });
            mesh.surfaces.push(surface);
        }
        Ok(())
    }
}
