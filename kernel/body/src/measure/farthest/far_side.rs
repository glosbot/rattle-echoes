// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The farthest place of one exact thing from a given point, among what lies near a place of it.

use crate::measure::apart::Thing;
use crate::measure::patch::Patch;
use geom::{Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::cell::OnceCell;

/// The faces of a body whose facets come this close to the place are looked at, in mm.
const AROUND: f64 = 0.05;
/// An edge is looked at in so many places; four times as many on a spline.
const SAMPLES: usize = 96;
/// Far more than golden section needs for the last digits.
const HALVINGS: usize = 80;
/// Newton's method on a spline surface takes mostly less than ten steps.
const STEPS: usize = 60;

/// One of the two things, and where it stands.
pub(super) struct Side<'a> {
    thing: &'a Thing<'a>,
    place: Matrix,
    back: Matrix,
    /// For each triangle of a body the number of its face, made once.
    faces: OnceCell<Vec<u32>>,
}

/// The farthest place that was met.
struct Best {
    to: Vec3,
    square: f64,
    point: Option<Vec3>,
}

impl Best {
    fn offer(&mut self, p: Vec3) {
        let square = (p - self.to).dot(p - self.to);
        if square > self.square {
            (self.square, self.point) = (square, Some(p));
        }
    }
}

impl<'a> Side<'a> {
    pub fn new(thing: &'a Thing<'a>, place: Matrix, back: Matrix) -> Side<'a> {
        Side { thing, place, back, faces: OnceCell::new() }
    }

    /// The place of the thing farthest from `to`, among its parts near `near`; both in the coordinates in which the
    /// distance is measured, as is the answer. `near` itself when nothing there is as far away.
    pub fn farthest_from(&self, to: Vec3, near: Vec3) -> Result<Vec3> {
        let (to, near) = (self.back.point(to), self.back.point(near));
        let mut best = Best { to, square: -1.0, point: None };
        match self.thing {
            Thing::Point(p) => best.offer(*p),
            Thing::Edge(edge) => on_edge(edge, &mut best),
            Thing::Body { shapes, mesh, topology, tree } => {
                let of = self.faces.get_or_init(|| {
                    let mut of = vec![u32::MAX; mesh.triangles.len()];
                    for (number, face) in topology.faces.iter().enumerate() {
                        face.triangles.iter().for_each(|&t| of[t as usize] = number as u32);
                    }
                    of
                });
                let close = tree.near(near, AROUND);
                let mut numbers: Vec<u32> = close.iter().filter_map(|&t| of.get(t as usize).copied()).collect();
                numbers.sort_unstable();
                numbers.dedup();
                for number in numbers.into_iter().filter(|&n| n != u32::MAX) {
                    on_face(&Patch::new(shapes, mesh, topology, number as usize)?, near, &mut best);
                }
            }
            Thing::Face { shapes, mesh, topology, face } => {
                on_face(&Patch::new(shapes, mesh, topology, *face)?, near, &mut best);
            }
            Thing::Axis { .. } => return Err(Error::refused("an axis has no end")),
        }
        let found = best.point.ok_or_else(|| Error::limit("the facets lie too far from their surface to measure"))?;
        Ok(self.place.point(found))
    }
}

/// The farthest places of a face: of its edges, the tips of a cone, and the middle of a round face.
fn on_face(patch: &Patch, near: Vec3, best: &mut Best) {
    for step in patch.loops.iter().flatten() {
        on_edge(step.segment, best);
    }
    for v in patch.tips() {
        if patch.has(0.0, v) {
            best.offer(patch.surface.point(0.0, v));
        }
    }
    let to = best.to;
    let mut within = |p: Vec3| {
        let foot = patch.ground().nearest(p);
        // A face without a border is a whole ball or ring, and every place of it is on it.
        if patch.loops.is_empty() || patch.has(foot.u, foot.v) {
            best.offer(patch.surface.point(foot.u, foot.v));
        }
    };
    match patch.surface {
        // A straight line is farthest at an end, so a plane, a cylinder and a cone have their farthest places on
        // their edges and tips.
        Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. } => {}
        Surface::Sphere { frame, radius } => {
            let way = (frame.origin - to).unit().or_else(|| (near - frame.origin).unit()).unwrap_or(frame.z);
            within(frame.origin + way * *radius);
        }
        // A torus is made of balls of its tube around a circle: the ball that is farthest, and its far side.
        Surface::Torus { frame, major, minor } => {
            let flat = |p: Vec3| {
                let from = p - frame.origin;
                (from - frame.z * from.dot(frame.z)).unit()
            };
            let way = flat(to).map(|w| -w).or_else(|| flat(near)).unwrap_or(frame.x);
            let middle = frame.origin + way * *major;
            let out = (middle - to).unit().unwrap_or(way);
            within(middle + out * *minor);
        }
        Surface::Spline(_) => uphill(patch, near, best),
    }
}

/// Newton's method, or a step uphill where it does not lead up, from the nearest place of `near`.
fn uphill(patch: &Patch, near: Vec3, best: &mut Best) {
    let to = best.to;
    let foot = patch.ground().nearest(near);
    let (mut u, mut v) = (foot.u, foot.v);
    let square = |p: Vec3| (p - to).dot(p - to);
    if !patch.has(u, v) {
        return;
    }
    let mut here = square(patch.surface.point(u, v));
    for _ in 0..STEPS {
        let d = patch.surface.derivatives(u, v);
        let from = d.point - to;
        let slope = [from.dot(d.u), from.dot(d.v)];
        let [a, b, c] = [d.u.dot(d.u) + from.dot(d.uu), d.u.dot(d.v) + from.dot(d.uv), d.v.dot(d.v) + from.dot(d.vv)];
        let det = a * c - b * b;
        let mut way = if a < 0.0 && det > 0.0 {
            [(b * slope[1] - c * slope[0]) / det, (b * slope[0] - a * slope[1]) / det]
        } else {
            let size = d.u.dot(d.u).max(d.v.dot(d.v)).max(f64::MIN_POSITIVE);
            [slope[0] / size, slope[1] / size]
        };
        let mut gained = false;
        for _ in 0..40 {
            let (s, t) = (u + way[0], v + way[1]);
            if patch.has(s, t) {
                let next = square(patch.surface.point(s, t));
                if next > here {
                    (u, v, here, gained) = (s, t, next, true);
                    break;
                }
            }
            way = way.map(|w| w / 2.0);
        }
        if !gained {
            break;
        }
    }
    best.offer(patch.surface.point(u, v));
}

/// The farthest places of an edge: at its ends, and around every place where it is farther than beside it.
fn on_edge(edge: &Segment, best: &mut Best) {
    let count = if matches!(edge.curve, geom::Curve::Spline(_)) { 4 * SAMPLES } else { SAMPLES };
    let to = best.to;
    let square = |t: f64| {
        let p = edge.curve.point(t);
        (p - to).dot(p - to)
    };
    let at = |i: usize| {
        if i == count { edge.end } else { edge.start + (edge.end - edge.start) * i as f64 / count as f64 }
    };
    let values: Vec<f64> = (0..=count).map(|i| square(at(i))).collect();
    let mut tops: Vec<usize> = (0..=count)
        .filter(|&i| values[i] >= values[i.saturating_sub(1)] && values[i] >= values[(i + 1).min(count)])
        .collect();
    tops.sort_by(|&a, &b| values[b].total_cmp(&values[a]).then(a.cmp(&b)));
    for &i in tops.iter().take(4) {
        best.offer(edge.curve.point(at(i)));
        let (mut low, mut high) = (at(i.saturating_sub(1)), at((i + 1).min(count)));
        let golden = 0.618_033_988_749_894_9;
        let (mut c, mut d) = (high - (high - low) * golden, low + (high - low) * golden);
        let (mut fc, mut fd) = (square(c), square(d));
        for _ in 0..HALVINGS {
            if fc > fd {
                (high, d, fd) = (d, c, fc);
                c = high - (high - low) * golden;
                fc = square(c);
            } else {
                (low, c, fc) = (c, d, fd);
                d = low + (high - low) * golden;
                fd = square(d);
            }
        }
        best.offer(edge.curve.point((low + high) / 2.0));
    }
}
