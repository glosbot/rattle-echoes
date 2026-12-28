// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges as short to write as they can be.
//!
//! `body::topology` puts a short piece of a spline between every two places of an edge that is no line, circle or
//! ellipse. That is hundreds or thousands of points. Other programs take minutes to read such a border, and find places
//! where it meets itself that are none. Here an edge gets the first of these that is right for it:
//! - Between a plane and a cone, the hyperbola or parabola that it is: a spline of degree 2 with weights, exact with
//!   three points or a few more.
//! - Along a line of a spline surface, that line, see `own`.
//! - Elsewhere a spline of degree 5 with as few pieces as go, see `thin`.

use super::scene::Pieces;
use super::{own, thin};
use crate::exact::Loop;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use std::sync::Arc;

/// So far, in millimetres, may an edge be from the curve that takes its place. `body::topology` is no more exact between
/// the places through which it puts a curve.
const NEAR: f64 = 2e-6;
/// Where plane and cone meet in a flatter angle than this, as its sine, their conic is not looked for.
const FLAT: f64 = 1e-3;
/// A piece of a conic with a middle weight above this becomes two, so that places on it are not much closer together at
/// one end than at the other.
const HEAVY: f64 = 1.5;
/// An edge with so few points is not looked for on its surfaces.
const SHORT: usize = 16;

/// Gives every edge the shortest curve that is known for it.
pub fn shorten(pieces: &mut Pieces) {
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); pieces.edges.len()];
    let mut uses = vec![0; pieces.corners.len()];
    for (number, face) in pieces.faces.iter().enumerate() {
        for border in &face.loops {
            match border {
                Loop::Edges(sides) => sides.iter().for_each(|side| around[side.edge as usize].push(number)),
                Loop::Corner(corner) => uses[*corner as usize] += 1,
            }
        }
    }
    for edge in &pieces.edges {
        [edge.start, edge.end].into_iter().for_each(|corner| uses[corner as usize] += 1);
    }
    for (edge, faces) in pieces.edges.iter_mut().zip(around) {
        let Curve::Spline(old) = &edge.curve.curve else { continue };
        let surfaces = || faces.iter().map(|&face| &pieces.faces[face].surface);
        let alone = edge.start == edge.end && uses[edge.start as usize] == 2;
        let own = |surface: &Surface| match surface {
            Surface::Spline(surface) if old.points.len() > SHORT => own::line(surface, &edge.curve, alone),
            _ => None,
        };
        // The curve of an edge can be longer than the edge
        let (first, last) = old.domain();
        let part = || match (edge.curve.start, edge.curve.end) {
            (start, end) if first <= start && start < end && end <= last => Some(old.piece(start, end)),
            (start, end) if first <= end && end < start && start <= last => Some(old.piece(end, start).reversed()),
            _ => None,
        };
        let found = conic(surfaces().collect(), &edge.curve)
            .or_else(|| surfaces().find_map(own))
            .filter(|line| line.points.len() < old.points.len())
            .or_else(|| thin::thinner(&part()?));
        if let Some(spline) = found {
            let (start, end) = spline.domain();
            edge.curve = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
            if alone {
                pieces.corners[edge.start as usize] = edge.curve.start_point();
            }
        }
    }
}

/// The exact curve of an edge between a plane and a cone.
fn conic(surfaces: Vec<&Surface>, edge: &Segment) -> Option<Spline> {
    match surfaces[..] {
        [Surface::Plane { frame: plane }, Surface::Cone { frame, radius, half_angle }]
        | [Surface::Cone { frame, radius, half_angle }, Surface::Plane { frame: plane }] => {
            Cone { frame, radius: *radius, slope: half_angle.tan() }.cut(plane, edge)
        }
        _ => None,
    }
}

struct Cone<'a> {
    frame: &'a Frame,
    radius: f64,
    slope: f64,
}

/// Three points of a piece of a conic. The outer ones have the weight 1.
#[derive(Clone, Copy)]
struct Arch {
    points: [Vec3; 3],
    weight: f64,
}

impl Cone<'_> {
    /// How much farther than the cone a place is from the axis, and the way that leads from the cone.
    fn off(&self, p: Vec3) -> (f64, Vec3) {
        let (out, radius) = self.parts(p - self.frame.origin, self.radius);
        let way = out.unit().unwrap_or(self.frame.x);
        (out.length() - radius, way - self.frame.z * self.slope)
    }

    /// The part of a way across the axis, and how wide the cone is behind it when it is `radius` wide before.
    fn parts(&self, way: Vec3, radius: f64) -> (Vec3, f64) {
        let height = way.dot(self.frame.z);
        (way - self.frame.z * height, radius + height * self.slope)
    }

    /// The place on plane and cone beside `p`, and the direction of their cut there.
    fn meet(&self, plane: &Frame, p: Vec3) -> Option<(Vec3, Vec3)> {
        let mut place = p;
        let mut way = Vec3::ZERO;
        for _ in 0..8 {
            place = place - plane.z * (place - plane.origin).dot(plane.z);
            let (off, normal) = self.off(place);
            let along = normal - plane.z * normal.dot(plane.z);
            if along.length() < FLAT * normal.length() {
                return None;
            }
            place = place - along * (off / along.dot(along));
            way = plane.z.cross(along).unit()?;
        }
        ((place - p).length() <= NEAR).then_some((place, way))
    }

    /// The piece of the conic in a plane that runs along an edge.
    fn cut(&self, plane: &Frame, edge: &Segment) -> Option<Spline> {
        let at = |part: f64| edge.curve.point(edge.start + (edge.end - edge.start) * part);
        let ((a, from), (b, to)) = (self.meet(plane, at(0.0))?, self.meet(plane, at(1.0))?);
        // The middle corner is where the directions at both ends meet
        let step = b - a;
        let whole = from.cross(to).dot(plane.z);
        let far = step.cross(to).dot(plane.z) / whole;
        let corner = a + from * far;
        if !((corner - a).length() <= 1e3 * (step.length() + self.radius.abs())) {
            return None;
        }
        // The curve passes between it and the middle of the ends, where this is 0: c + b t + a t²
        let middle = (a + b) / 2.0;
        let (out, radius) = self.parts(middle - self.frame.origin, self.radius);
        let (way, wider) = self.parts(corner - middle, 0.0);
        let (two, one, zero) =
            (way.dot(way) - wider * wider, 2.0 * (out.dot(way) - radius * wider), out.dot(out) - radius * radius);
        let root = (one * one - 4.0 * two * zero).max(0.0).sqrt();
        let half = -(one + root.copysign(one)) / 2.0;
        let inside = [half / two, zero / half].into_iter().filter(|t| (0.0..1.0).contains(t) && *t > 0.0);
        let share = inside.reduce(f64::min)?;
        let spline = Arch { points: [a, corner, b], weight: share / (1.0 - share) }.spline();
        // The other branch, or the other way around, is not this edge
        let is_near = |i: u32| {
            let p = at(f64::from(i) / 8.0);
            (spline.point(spline.nearest(p)) - p).length() <= NEAR
        };
        (spline.check().is_ok() && (0..=8).all(is_near)).then_some(spline)
    }
}

impl Arch {
    /// Both sides of the place that is farthest from the line between the ends.
    fn halves(self) -> [Arch; 2] {
        let ([a, corner, b], w) = (self.points, self.weight);
        let [left, right] = [a, b].map(|end| (end + corner * w) / (1.0 + w));
        let (top, weight) = ((left + right) / 2.0, ((1.0 + w) / 2.0).sqrt());
        [[a, left, top], [top, right, b]].map(|points| Arch { points, weight })
    }

    /// As a curve that goes on evenly from piece to piece, about 1 mm for each step of its parameter.
    fn spline(self) -> Spline {
        let mut arches = vec![self];
        while arches[0].weight > HEAVY {
            arches = arches.into_iter().flat_map(Arch::halves).collect();
        }
        let [a, corner, b] = self.points;
        let step = ((corner - a).length() + (b - corner).length()) / arches.len() as f64;
        let mut knots = vec![0.0; 3];
        (1..arches.len()).for_each(|i| knots.extend([step * i as f64; 2]));
        knots.extend([step * arches.len() as f64; 3]);
        let points = [a].into_iter().chain(arches.iter().flat_map(|arch| [arch.points[1], arch.points[2]])).collect();
        let weights = [1.0].into_iter().chain(arches.iter().flat_map(|arch| [arch.weight, 1.0])).collect();
        Spline { degree: 2, knots, points, weights }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cone that is as wide as it is high, with its tip in the origin.
    const FRAME: Frame = Frame { origin: Vec3::Z, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    const CONE: Cone = Cone { frame: &FRAME, radius: 1.0, slope: 1.0 };

    /// A curve through places on a cut, as `body::topology` makes them.
    fn through(place: &dyn Fn(f64) -> Vec3, from: f64, to: f64) -> Segment {
        let count = 400;
        let points: Vec<Vec3> =
            (0..=count).map(|i| place(from + (to - from) * f64::from(i) / f64::from(count))).collect();
        let spline = Spline::through(&points, None, None).unwrap();
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    }

    fn check(plane: &Frame, place: &dyn Fn(f64) -> Vec3, from: f64, to: f64, points: usize) {
        for (from, to) in [(from, to), (to, from)] {
            let edge = through(place, from, to);
            let spline = CONE.cut(plane, &edge).unwrap();
            assert_eq!(spline.points.len(), points);
            let (low, high) = spline.domain();
            assert!((spline.point(low) - place(from)).length() < 1e-12, "{from}");
            assert!((spline.point(high) - place(to)).length() < 1e-12, "{to}");
            for i in 0..=1000 {
                let p = spline.point(low + (high - low) * f64::from(i) / 1000.0);
                let off = (p.x.hypot(p.y) - p.z).abs().max((p - plane.origin).dot(plane.z).abs());
                assert!(off < 1e-12 * p.length().max(1.0), "{i}: {off:e} at {p:?}");
            }
            // As fast behind a joint as before it
            for joint in spline.knots[3..spline.knots.len() - 3].chunks(2) {
                let ways = [-1e-9, 1e-9].map(|by| spline.derivatives(joint[0] + by)[1]);
                assert!((ways[0] - ways[1]).length() < 1e-6 * ways[0].length(), "{ways:?}");
            }
        }
    }

    #[test]
    fn a_plane_cuts_a_cone_in_exact_conics() {
        // Beside the axis: a hyperbola with x = 2 sinh t and z = 2 cosh t. The middle weight of a piece is cosh of half
        // the difference of t, and a half has that of a quarter.
        let beside = Frame { origin: Vec3::Y * 2.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let hyperbola = |t: f64| Vec3::new(2.0 * t.sinh(), 2.0, 2.0 * t.cosh());
        check(&beside, &hyperbola, 0.0, 1.5, 3);
        check(&beside, &hyperbola, -1.0, 1.5, 5);
        // 0.01 mm beside the axis, 4 mm high
        let near = Frame { origin: Vec3::Y * 0.01, ..beside };
        let steep = |t: f64| Vec3::new(0.01 * t.sinh(), 0.01, 0.01 * t.cosh());
        check(&near, &steep, -6.0, 6.0, 17);
        // Along a side of the cone: a parabola, with 2 as the distance of its top from the tip across
        let way = Vec3::new(0.0, 1.0, -1.0).unit().unwrap();
        let along = Frame { origin: Vec3::new(0.0, 1.0, 1.0), x: Vec3::X, y: way.cross(Vec3::X), z: way };
        let slanted = Frame { origin: Vec3::new(0.0, -1.0, 1.0), ..along };
        let parabola = |x: f64| Vec3::new(x, x * x / 4.0 - 1.0, x * x / 4.0 + 1.0);
        check(&slanted, &parabola, -3.0, 5.0, 3);
        // Along the side itself the cut is a line, and plane and cone only touch
        let side = |t: f64| Vec3::new(0.0, t, t);
        assert!(CONE.cut(&along, &through(&side, 1.0, 5.0)).is_none());
    }

    #[test]
    fn an_edge_that_is_no_conic_stays() {
        let beside = Frame { origin: Vec3::Y * 2.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        // It begins and ends on the hyperbola and leaves it by 1e-5 mm between
        let edge = |t: f64| Vec3::new(2.0 * t.sinh(), 2.0, 2.0 * t.cosh() + 1e-5 * (4.0 * t * (1.0 - t)));
        assert!(CONE.cut(&beside, &through(&edge, 0.0, 1.0)).is_none());
    }
}
