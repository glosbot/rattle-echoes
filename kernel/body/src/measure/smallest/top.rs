// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outermost place of one edge or one curved face in a direction.

use crate::{Body, Shapes, Topology};
use geom::{Curve, Segment, SplineSurface, Surface};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};

/// At most so many steps of a climb on a spline surface or curve.
const STEPS: usize = 100;

/// What of a surface can reach beyond its edges, and the directions it suggests.
pub(super) trait Curved {
    fn is_curved(&self) -> bool;
    fn axis(&self) -> Option<Vec3>;
}

impl Curved for Surface {
    fn is_curved(&self) -> bool {
        // A straight line of a plane or cylinder runs through every place of it, and one of its ends lies as high.
        !matches!(self, Surface::Plane { .. } | Surface::Cylinder { .. })
    }

    fn axis(&self) -> Option<Vec3> {
        match self {
            Surface::Plane { frame } | Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => Some(frame.z),
            Surface::Torus { frame, .. } => Some(frame.z),
            Surface::Sphere { .. } | Surface::Spline(_) => None,
        }
    }
}

/// The outermost point of an edge along `up`. `samples` are the first places of a spline edge.
pub(super) fn edge_top(segment: &Segment, samples: &[f64], up: Vec3) -> Vec3 {
    let height = |t: f64| up.dot(segment.curve.point(t));
    let mut best = segment.start;
    let consider = |t: f64, best: &mut f64| {
        if height(t) > height(*best) {
            *best = t;
        }
    };
    consider(segment.end, &mut best);
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    match &segment.curve {
        Curve::Line { .. } => {}
        Curve::Circle { frame, radius } => {
            let t = (radius * up.dot(frame.y)).atan2(radius * up.dot(frame.x));
            let t = low + (t - low).rem_euclid(TAU);
            if t < high {
                consider(t, &mut best);
            }
        }
        Curve::Ellipse { frame, major, minor } => {
            let t = (minor * up.dot(frame.y)).atan2(major * up.dot(frame.x));
            let t = low + (t - low).rem_euclid(TAU);
            if t < high {
                consider(t, &mut best);
            }
        }
        Curve::Spline(_) => {
            let most = samples.iter().map(|&t| height(t)).fold(f64::NEG_INFINITY, f64::max);
            for (i, &t) in samples.iter().enumerate() {
                let (before, after) = (samples[i.saturating_sub(1)], samples[(i + 1).min(samples.len() - 1)]);
                let here = height(t);
                if here >= height(before) && here >= height(after) && here >= most - 0.01 {
                    consider(t, &mut best);
                    consider(hill(&height, before, after), &mut best);
                }
            }
        }
    }
    segment.curve.point(best)
}

/// The place of the highest value between two parameters, by golden sections.
fn hill(height: &dyn Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    let golden = 0.618_033_988_749_894_9;
    let (mut a, mut b) = (high - golden * (high - low), low + golden * (high - low));
    let (mut at_a, mut at_b) = (height(a), height(b));
    for _ in 0..STEPS {
        if at_a < at_b {
            (low, a, at_a) = (a, b, at_b);
            b = low + golden * (high - low);
            at_b = height(b);
        } else {
            (high, b, at_b) = (b, a, at_a);
            a = high - golden * (high - low);
            at_a = height(a);
        }
    }
    (low + high) / 2.0
}

/// Places of a spline surface in a regular net of its parameters, sampled once: the starts of every climb.
pub(super) struct Grid {
    us: Vec<f64>,
    vs: Vec<f64>,
    /// `points[i * vs.len() + j]` is the place at `us[i]` and `vs[j]`.
    points: Vec<Vec3>,
    /// By how much the surface may stand out between its samples, in mm.
    slack: f64,
    /// The face covers the whole surface: every place of it is one of the face.
    whole: bool,
}

/// At most so many samples along one parameter.
const ALONG: usize = 160;

/// Parameters from the first knot to the last, with several in each step of the knots, finer the higher the degree.
fn parameters(knots: &[f64], (first, last): (f64, f64), degree: usize) -> Vec<f64> {
    let mut ends: Vec<f64> = knots.iter().copied().filter(|&k| first < k && k < last).collect();
    ends.insert(0, first);
    ends.push(last);
    ends.dedup();
    let parts = (2 * degree + 2).max(16 / (ends.len() - 1).max(1)).min((ALONG / (ends.len() - 1).max(1)).max(2));
    let mut result: Vec<f64> =
        ends.windows(2).flat_map(|w| (0..parts).map(move |i| w[0] + (w[1] - w[0]) * i as f64 / parts as f64)).collect();
    result.push(last);
    result
}

impl Grid {
    /// `area` is that of the face on this surface, `whole` the area of all of the surface.
    pub(super) fn new(spline: &SplineSurface, area: f64, whole: f64) -> Grid {
        let us = parameters(&spline.knots_u, spline.domain_u(), spline.degree_u);
        let vs = parameters(&spline.knots_v, spline.domain_v(), spline.degree_v);
        let points: Vec<Vec3> = us.iter().flat_map(|&u| vs.iter().map(move |&v| spline.point(u, v))).collect();
        // A surface between samples stands out by about an eighth of their second differences.
        let n = vs.len();
        let bend = |a: usize, b: usize, c: usize| (points[a] + points[c] - points[b] * 2.0).length();
        let mut slack = 0.0f64;
        for i in 0..us.len() {
            for j in 1..n - 1 {
                slack = slack.max(bend(i * n + j - 1, i * n + j, i * n + j + 1));
            }
        }
        for i in 1..us.len() - 1 {
            for j in 0..n {
                slack = slack.max(bend((i - 1) * n + j, i * n + j, (i + 1) * n + j));
            }
        }
        Grid { us, vs, points, slack, whole: (area - whole).abs() <= 1e-7 * whole }
    }

    /// Where a climb can begin: a sample in a tip of the surface, where all of one line of parameters meet, leads
    /// only along its own line, so then the highest sample of the line beside it.
    fn off_tip(&self, i: usize, j: usize, up: Vec3) -> (usize, usize) {
        let (m, n) = (self.us.len(), self.vs.len());
        let at = |i: usize, j: usize| self.points[i * n + j];
        let same = |a: Vec3, b: Vec3| (a - b).length() <= 1e-9;
        let other = |k: usize, count: usize| if k + 1 < count { k + 1 } else { k - 1 };
        let highest = |line: &mut dyn Iterator<Item = (usize, usize)>| {
            line.max_by(|&(a, b), &(c, d)| up.dot(at(a, b)).total_cmp(&up.dot(at(c, d)))).unwrap_or((i, j))
        };
        // The line of samples at u_i shrinks to a point, or the one at v_j.
        if (0..n).all(|b| same(at(i, b), at(i, j))) {
            let beside = other(i, m);
            highest(&mut (0..n).map(|b| (beside, b)))
        } else if (0..m).all(|a| same(at(a, j), at(i, j))) {
            let beside = other(j, n);
            highest(&mut (0..m).map(|a| (a, beside)))
        } else {
            (i, j)
        }
    }

    /// The samples from which no neighbouring sample leads higher along `up`, the highest first.
    fn hills(&self, up: Vec3) -> Vec<(f64, usize, usize)> {
        let (m, n) = (self.us.len(), self.vs.len());
        let heights: Vec<f64> = self.points.iter().map(|&p| up.dot(p)).collect();
        let mut hills = Vec::new();
        for i in 0..m {
            for j in 0..n {
                let here = heights[i * n + j];
                let around = (i.saturating_sub(1)..(i + 2).min(m))
                    .flat_map(|a| (j.saturating_sub(1)..(j + 2).min(n)).map(move |b| (a, b)));
                if around.into_iter().all(|(a, b)| heights[a * n + b] <= here) {
                    hills.push((here, i, j));
                }
            }
        }
        hills.sort_by(|a, b| b.0.total_cmp(&a.0));
        hills
    }
}

/// At most so many hills of a grid are climbed.
const HILLS: usize = 24;

/// Gives the places of a curved face, inside its edges, where its normal runs along `up` or where it ends in a point,
/// if they lie higher than `floor`.
#[allow(clippy::too_many_arguments)]
pub(super) fn face_top(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    number: usize,
    grid: Option<&Grid>,
    up: Vec3,
    floor: f64,
    consider: &mut dyn FnMut(Vec3),
) -> Result<()> {
    let face = &topology.faces[number];
    // A face without a border is its whole surface: nothing has to be asked about its facets. A ball or a ring has its
    // outermost place among those below.
    if face.loops.is_empty()
        && let Some(surface @ (Surface::Sphere { .. } | Surface::Torus { .. })) =
            shapes.surfaces.get(face.surface as usize)
    {
        for (u, v) in tops(surface, up) {
            consider(surface.point(u, v));
        }
        return Ok(());
    }
    let patch = super::super::Patch::new(shapes, &body.mesh, topology, number)?;
    let surface = patch.surface;
    let whole = grid.is_some_and(|grid| grid.whole);
    for pole in patch.poles() {
        if whole || patch.has(pole.at[0], pole.at[1]) {
            consider(pole.place);
        }
    }
    let mut at = |u: f64, v: f64| {
        if patch.has(u, v) {
            consider(surface.point(u, v));
        }
    };
    match surface {
        Surface::Sphere { .. } | Surface::Torus { .. } => tops(surface, up).into_iter().for_each(|(u, v)| at(u, v)),
        Surface::Spline(spline) => {
            let Some(grid) = grid else { return Ok(()) };
            let mut high = floor;
            let mut tried = f64::INFINITY;
            let mut left = HILLS;
            let mut places: Vec<Vec3> = Vec::new();
            for (height, i, j) in grid.hills(up) {
                if height + grid.slack * up.length() <= high || left == 0 {
                    break;
                }
                // Hills of one height are places of one level ridge, which ends on an edge; the samples at a tip
                // are one place.
                let start = grid.points[i * grid.vs.len() + j];
                if (tried - height).abs() <= 1e-12 || places.iter().any(|&p| (p - start).length() <= 1e-9) {
                    continue;
                }
                places.push(start);
                let (i, j) = grid.off_tip(i, j, up);
                let start = grid.points[i * grid.vs.len() + j];
                let (u, v) = climb(&patch, spline, up, (grid.us[i], grid.vs[j]));
                let place = spline.point(u, v);
                let reached = up.dot(place);
                left -= 1;
                if (place - start).length() <= 1e-9 {
                    tried = height;
                }
                if reached > high && (whole || patch.has(u, v)) {
                    consider(place);
                    high = reached;
                }
            }
        }
        Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. } => {}
    }
    Ok(())
}

/// The parameters of the places of a ball or a ring where its normal runs along `up`, either way.
fn tops(surface: &Surface, up: Vec3) -> Vec<(f64, f64)> {
    let (Surface::Sphere { frame, .. } | Surface::Torus { frame, .. }) = surface else { return Vec::new() };
    let (x, y, z) = (up.dot(frame.x), up.dot(frame.y), up.dot(frame.z));
    let (u, out) = (y.atan2(x), x.hypot(y));
    if let Surface::Torus { .. } = surface {
        // With the side of the tube that looks to the axis, and the far side of the ring.
        let v = z.atan2(out);
        vec![(u, v), (u, v + PI), (u + PI, z.atan2(-out)), (u + PI, z.atan2(-out) + PI)]
    } else {
        vec![(u, z.atan2(out)), (u + PI, (-z).atan2(out))]
    }
}

/// Walks from a place of a spline surface to the top of the hill on which it lies, or to a border of the surface.
fn climb(patch: &super::super::Patch, spline: &SplineSurface, up: Vec3, from: (f64, f64)) -> (f64, f64) {
    let (domains, closed) = ([spline.domain_u(), spline.domain_v()], patch.is_closed());
    let on = |value: f64, way: usize| {
        let (first, last) = domains[way];
        if closed[way] { first + (value - first).rem_euclid(last - first) } else { value.clamp(first, last) }
    };
    let mut at = from;
    let mut height = up.dot(spline.point(at.0, at.1));
    for _ in 0..STEPS {
        let here = spline.derivatives(at.0, at.1);
        let [du, dv, uu, uv, vv] = [here.u, here.v, here.uu, here.uv, here.vv].map(|d| up.dot(d));
        let bend = uu * vv - uv * uv;
        let mut step = if uu < 0.0 && bend > 0.0 {
            ((uv * dv - vv * du) / bend, (uv * du - uu * dv) / bend)
        } else {
            let along = |slope: f64, side: Vec3| if side.dot(side) > 0.0 { slope / side.dot(side) } else { 0.0 };
            (along(du, here.u), along(dv, here.v))
        };
        let mut higher = None;
        for _ in 0..40 {
            let next = (on(at.0 + step.0, 0), on(at.1 + step.1, 1));
            let reached = up.dot(spline.point(next.0, next.1));
            if reached > height {
                higher = Some((next, reached));
                break;
            }
            step = (0.5 * step.0, 0.5 * step.1);
            if step.0.abs() <= 1e-11 * (domains[0].1 - domains[0].0)
                && step.1.abs() <= 1e-11 * (domains[1].1 - domains[1].0)
            {
                break;
            }
        }
        let Some((next, reached)) = higher else { break };
        let gain = reached - height;
        (at, height) = (next, reached);
        if gain < 1e-15 {
            break;
        }
    }
    at
}
