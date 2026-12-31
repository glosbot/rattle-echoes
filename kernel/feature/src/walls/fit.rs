// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve through places that belong to the parameters of an edge.

use super::{Rail, SAME, missing};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use std::sync::Arc;

/// Places that lie this close to a line or circle, in millimetres, lie on it: rounding, no more.
const EXACT: f64 = 1e-9;
/// How far a spline may run beside the places, in millimetres; a tenth of what counts as one place.
const CLOSE: f64 = 1e-7;
/// The largest jump that is taken for rounding, in millimetres. A bend that would show stays an error.
pub(super) const JUMP: f64 = 1e-5;
/// So many parts of an edge tell whether the new one is a line or a circle.
const FIRST: usize = 8;

/// What a new edge runs through.
pub(super) trait Trace {
    /// The old edge.
    fn rail(&self) -> Rail<'_>;

    /// The new place for a parameter of the old edge.
    fn place(&self, t: f64) -> Result<Vec3>;

    /// How far the new places jump where the old edge bends by a hair, in millimetres: along the new edge, as they lie
    /// square to the old one, and not away from the surfaces.
    fn jump(&self) -> f64 {
        0.0
    }
}

/// The curve between two parameters of an edge. `ends` are its first and its last place.
pub(super) fn curve(trace: &dyn Trace, [from, to]: [f64; 2], ends: [Vec3; 2], closed: bool) -> Result<Segment> {
    let mut places = vec![ends[0]];
    for i in 1..FIRST {
        places.push(trace.place(from + (to - from) * i as f64 / FIRST as f64)?);
    }
    places.push(ends[1]);
    if !closed && let Some(line) = line(&places) {
        return Ok(line);
    }
    if let Some(circle) = circle(trace, from, to, &places) {
        return Ok(circle);
    }
    // Its parameter grows from 0 as that of the old edge goes from the first place to the last one
    let (last, sign) = ((to - from).abs(), (to - from).signum());
    // A corner lies up to `SAME` beside the edge, as smooth faces agree no better there. The curve goes to it evenly: a
    // step at its end would be a jump that no spline follows
    let off = [(from, ends[0]), (to, ends[1])].map(|(t, end)| {
        let off = trace.place(t).map_or(Vec3::ZERO, |place| end - place);
        if off.length() <= 2.0 * SAME { off } else { Vec3::ZERO }
    });
    let place = |s: f64| match s {
        s if s <= 0.0 => Ok(ends[0]),
        s if s >= last => Ok(ends[1]),
        s => Ok(trace.place(from + sign * s)? + off[0] * (1.0 - s / last) + off[1] * (s / last)),
    };
    let stops: Vec<f64> = match &trace.rail().curve.curve {
        Curve::Spline(spline) => spline.knots.iter().map(|knot| (knot - from) * sign).collect(),
        _ => Vec::new(),
    };
    let spline =
        Spline::along(last, &stops, CLOSE + trace.jump().min(JUMP), &place).map_err(|error| match error.fault {
            Fault::Refused => {
                missing(&format!("an edge beside one that is not smooth, near {}", super::at(places[FIRST / 2])))
            }
            _ => error,
        })?;
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: last })
}

fn line(places: &[Vec3]) -> Option<Segment> {
    let (first, last) = (*places.first()?, *places.last()?);
    let direction = (last - first).unit()?;
    let beside = |p: &Vec3| (*p - first).cross(direction).length();
    let line = Curve::Line { origin: first, direction };
    places.iter().all(|p| beside(p) < EXACT).then(|| Segment { curve: line, start: 0.0, end: (last - first).length() })
}

/// A circle around the axis of the one that the edge was, with the same angles.
fn circle(trace: &dyn Trace, from: f64, to: f64, places: &[Vec3]) -> Option<Segment> {
    let Curve::Circle { frame, .. } = &trace.rail().curve.curve else { return None };
    let first = frame.local(places[0]);
    let frame = Frame { origin: frame.origin + frame.z * first.z, ..*frame };
    let radius = first.x.hypot(first.y);
    let on = |p: &Vec3| {
        let local = frame.local(*p);
        (local.x.hypot(local.y) - radius).abs() < EXACT && local.z.abs() < EXACT
    };
    let circle = Curve::Circle { frame, radius };
    let parts = places.len() as f64 - 1.0;
    let fits = |(i, p): (usize, &Vec3)| (circle.point(from + (to - from) * i as f64 / parts) - *p).length() < CLOSE;
    let holds = places.iter().all(on) && places.iter().enumerate().all(fits);
    holds.then_some(Segment { curve: circle, start: from, end: to })
}
