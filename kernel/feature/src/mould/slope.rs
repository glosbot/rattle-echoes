// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far the faces of a part lean, seen from the direction in which the mould opens.

use crate::checks::{finite, known, missing};
use body::measure::Patch;
use body::{Body, Shapes, Topology};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// The angle between a face and the pull, in radians, as `Draft` counts it: 0 stands along the pull, above 0 the face looks
/// along it, π/2 lies across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slope {
    /// The smallest angle on the face.
    pub least: f64,
    /// The largest one.
    pub most: f64,
}

/// Places that are looked at along each edge, before the best ones are made better.
const PLACES: usize = 48;

/// Rows and columns of places on a spline surface.
const GRID: usize = 40;

/// The slope of every face, in the order of `Topology::faces`. A face comes out of the front half of a mould if its smallest
/// angle is not below 0, and out of the back half if its largest one is not above 0; [`undercuts`](super::undercuts) says what
/// is in the way of it.
///
/// The angles are those of the exact surfaces, right to about 1e-7. Of spline surfaces a bend that is smaller than 1/40 of the
/// face can be missed. Missing: a spline surface with a tip inside a face.
pub fn slopes(shapes: &Shapes, body: &Body, topology: &Topology, pull: Vec3) -> Result<Vec<Slope>> {
    known(shapes, Some(body), Some(topology))?;
    let pull = pull.unit().filter(|pull| finite(*pull));
    let pull = pull.ok_or_else(|| Error::refused("a slope needs a pull with a direction"))?;
    (0..topology.faces.len()).map(|face| slope(shapes, body, topology, face, pull)).collect()
}

fn slope(shapes: &Shapes, body: &Body, topology: &Topology, number: usize, pull: Vec3) -> Result<Slope> {
    let patch = Patch::new(shapes, &body.mesh, topology, number)?;
    let face = &topology.faces[number];
    let side = if face.reversed { -1.0 } else { 1.0 };
    let surface = patch.surface();
    let at = |u: f64, v: f64| surface.normal(u, v).map(|normal| side * normal.dot(pull));
    let mut range = Range { least: 1.0, most: -1.0 };
    if let Surface::Plane { frame } = surface {
        range.put(side * frame.z.dot(pull));
        return Ok(range.angles());
    }
    for (edge, _) in face.loops.iter().flat_map(|border| &border.edges) {
        let curve = &topology.edges[*edge as usize].curve;
        along(curve, &mut range, |p| {
            let foot = surface.nearest(p);
            at(foot.u, foot.v)
        });
    }
    // Inside of its borders a face has its extremes where its normal is the pull itself, or the other way round
    let frame = match surface {
        Surface::Sphere { frame, .. } | Surface::Torus { frame, .. } => frame,
        Surface::Spline(_) => {
            inside(&patch, &mut range, at)?;
            return Ok(range.angles());
        }
        // The normal of these is the same all along v, so the borders have every value; there are borders
        _ => return Ok(range.angles()),
    };
    let level = pull.dot(frame.x).hypot(pull.dot(frame.y));
    let u = if level < 1e-12 { None } else { Some(pull.dot(frame.y).atan2(pull.dot(frame.x))) };
    let v = pull.dot(frame.z).atan2(level);
    let turned = |v: f64| if v > 0.0 { PI - v } else { -PI - v };
    // Places with the same value of which one on the face is enough, each with a row of them
    let places: Vec<(f64, f64, u32)> = match (surface, u) {
        (Surface::Torus { .. }, Some(u)) => {
            vec![(u, v, 1), (u + PI, -v, 1), (u + PI, turned(v), 1), (u, turned(-v), 1)]
        }
        (_, Some(u)) => vec![(u, v, 1), (u + PI, -v, 1)],
        // The highest and the lowest place all around, of which a face can have any part. On a sphere they are one point
        (surface, None) => {
            let round = if matches!(surface, Surface::Torus { .. }) { 360 } else { 1 };
            vec![(0.0, FRAC_PI_2, round), (0.0, -FRAC_PI_2, round)]
        }
    };
    // Asking whether a face has a place costs as many steps as the face has triangles
    for (u, v, round) in places {
        let turned = (0..round).map(|i| u + f64::from(i) * PI / 180.0).find(|u| patch.has(*u, v));
        if let Some(value) = turned.and_then(|u| at(u, v)) {
            range.put(value);
        }
    }
    Ok(range.angles())
}

struct Range {
    least: f64,
    most: f64,
}

impl Range {
    fn put(&mut self, value: f64) {
        (self.least, self.most) = (self.least.min(value), self.most.max(value));
    }

    fn angles(&self) -> Slope {
        let angle = |sine: f64| sine.clamp(-1.0, 1.0).asin();
        Slope { least: angle(self.least), most: angle(self.most) }
    }
}

/// The extremes along a curve: the best of several places, then the best between their neighbours.
fn along(curve: &Segment, range: &mut Range, value: impl Fn(Vec3) -> Option<f64>) {
    let step = (curve.end - curve.start) / PLACES as f64;
    let at = |t: f64| value(curve.curve.point(t));
    let found: Vec<(f64, f64)> = (0..=PLACES)
        .filter_map(|i| {
            let t = curve.start + step * i as f64;
            Some((t, at(t)?))
        })
        .collect();
    for sign in [1.0, -1.0] {
        let best = found.iter().max_by(|a, b| (sign * a.1).total_cmp(&(sign * b.1)));
        let Some(&(t, value)) = best else { continue };
        range.put(value);
        let (first, last) = (curve.start.min(curve.end), curve.start.max(curve.end));
        let (mut low, mut high) = ((t - step.abs()).max(first), (t + step.abs()).min(last));
        for _ in 0..60 {
            let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
            let (Some(x), Some(y)) = (at(a), at(b)) else { break };
            range.put(x);
            range.put(y);
            if sign * x < sign * y { low = a } else { high = b }
        }
    }
}

/// The extremes inside of a face on a spline surface.
fn inside(patch: &Patch, range: &mut Range, value: impl Fn(f64, f64) -> Option<f64>) -> Result<()> {
    let [u, v] = patch.range()?;
    let place = |i: f64, j: f64| (u.0 + (u.1 - u.0) * i / GRID as f64, v.0 + (v.1 - v.0) * j / GRID as f64);
    let at = |i: f64, j: f64| {
        let (u, v) = place(i, j);
        if patch.has(u, v) { value(u, v) } else { None }
    };
    let mut best: [Option<(f64, f64, f64)>; 2] = [None; 2];
    for i in 0..=GRID {
        for j in 0..=GRID {
            let (i, j) = (i as f64, j as f64);
            let (u, v) = place(i, j);
            if !patch.has(u, v) {
                continue;
            }
            let value = value(u, v).ok_or_else(|| missing("the slope of a face with a tip"))?;
            for (best, sign) in best.iter_mut().zip([1.0, -1.0]) {
                if best.is_none_or(|(most, _, _)| sign * value > sign * most) {
                    *best = Some((value, i, j));
                }
            }
        }
    }
    for (best, sign) in best.into_iter().zip([1.0, -1.0]) {
        let Some((mut most, mut i, mut j)) = best else { continue };
        let mut step = 0.5;
        while step > 1e-9 {
            let ways =
                [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)];
            let next = ways.iter().filter_map(|(a, b)| {
                let (i, j) = (i + a * step, j + b * step);
                Some((at(i, j)?, i, j))
            });
            match next.max_by(|a, b| (sign * a.0).total_cmp(&(sign * b.0))) {
                Some((value, a, b)) if sign * value > sign * most => (most, i, j) = (value, a, b),
                _ => step /= 2.0,
            }
        }
        range.put(most);
    }
    Ok(())
}
