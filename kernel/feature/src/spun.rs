// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outline of a body that turns around an axis.

mod half;
mod trace;
mod turns;
mod upper;

use crate::Axis;
use crate::checks::known;
use body::{Body, Shapes, Topology};
use geom::{Curve, Segment};
use half::{Half, half};
use num::{Error, Result, Vec3};
use std::sync::Arc;
use turns::turns;
use upper::{Upper, upper};

/// Heights closer than this are one, in millimetres, and a step that is no higher is none.
const STEP: f64 = 1e-6;
/// Ends of two curves of the outline that are this close, in millimetres, are one place.
const JOINT: f64 = 1e-5;
/// A piece shorter than this, in millimetres, between a flat end and the rest is left out and the end moved by as much:
/// where a farthest line meets a round edge right beside the end of that, such pieces come into being.
const CRUMB: f64 = 1e-3;
/// The points of a mesh may lie some thousandths of a millimetre beside the exact edges, and no farther beyond the outline.
const ROOM: f64 = 0.01;
/// The finest limit that a curve can be followed to, in millimetres.
const FINEST: f64 = 1e-8;
/// No curve is followed more coarsely than this, in millimetres, so that the pieces of an outline meet.
const COARSEST: f64 = 1e-6;

/// The outline of a body that turns around an axis: at every height along the axis the largest distance from it. That is
/// the shape of the smallest turned blank around the body, what a lathe needs, or the room that a turning part sweeps.
///
/// The curves lie in the plane z = 0 of a sketch: x is the height along the axis from its origin, y the distance from it,
/// both in millimetres. Each list is one outline that leaves the axis at its lowest height, follows the body and comes back
/// to the axis at its greatest one, so that a line along the axis closes it. A body whose parts lie one behind the other,
/// with nothing between them at some height, gives one outline for each part, in rising order.
///
/// To turn an outline back into a body, take the frame with the origin of the axis, its direction as x, and any direction
/// square to it as y, and give `revolve` the outline with a line from its end to its start.
///
/// Every curve is what the body has there: a flat end or shoulder is a line square to the axis, a straight edge at a slant
/// a piece of a hyperbola, an edge or a wall in a plane through the axis the same curve again, and a cylinder, a cone, a
/// ball or a ring around the axis or beside it a line or an arc. These are exact. All other curves are splines of degree 5 at
/// most `limit` millimetres from the true one, and never more than 0.000001 mm, so that the pieces meet.
///
/// A piece shorter than 0.001 mm beside a flat end is left out, and the end moved by as much.
///
/// Holes and hollows do not count: what lies behind something larger is not seen. The largest distance on a face lies on its
/// edges, or where the axis, the way to the axis and the normal of the face lie in one plane; such lines are looked for
/// between the points of the mesh, so that one that differs from its surroundings by less than 0.002 mm can be missed.
///
/// Refused: a body without faces, an axis without direction, and a surface body that has a flat place square to the axis
/// where nothing else reaches as far, because an outline has no thickness there. A limit has to be between 1e-8 and 1 mm.
/// `broken` when a point of the body lies outside of the outline that was found.
pub fn spun_profile(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    axis: &Axis,
    limit: f64,
) -> Result<Vec<Vec<Segment>>> {
    if !(FINEST..=1.0).contains(&limit) {
        return Err(Error::argument(format!("the outline cannot be right to {limit} mm; that has to be 1e-8 to 1 mm")));
    }
    known(shapes, Some(body), Some(topology))?;
    let direction = axis.direction.unit().filter(|_| axis.origin.is_finite());
    let direction = direction.ok_or_else(|| Error::argument("the axis has no direction or no place"))?;
    if topology.faces.is_empty() {
        return Err(Error::refused("a body without faces has no outline"));
    }
    let around = Half { origin: axis.origin, along: direction };
    let limit = limit.min(COARSEST);
    let mut curves = Vec::new();
    for edge in &topology.edges {
        curves.extend(half(&around, &edge.curve, limit)?);
    }
    curves.extend(turns(shapes, body, topology, &around, limit)?);
    let found = upper(curves.iter().flat_map(Upper::rising).collect())?;
    let flat =
        || Error::refused("a surface body that lies flat across the axis has no outline there: give it a thickness");
    if found.is_empty() {
        return Err(if body.solid { Error::broken("no outline was found around the body") } else { flat() });
    }
    // Nothing of the body may stick out
    let quick = Quick::new(&found);
    for &p in &body.mesh.points {
        let place = around.place(p);
        if !quick.holds(place) && found.iter().all(|piece| piece.is_short_of(place, ROOM)) {
            if !body.solid {
                return Err(flat());
            }
            let Vec3 { x, y, z } = p;
            return Err(Error::broken(format!("the body lies outside of its outline at ({x:.4}, {y:.4}, {z:.4})")));
        }
    }
    outlines(found)
}

/// The upper edge at even heights: what is lower than both of its neighbours there needs no closer look.
struct Quick {
    low: f64,
    step: f64,
    above: Vec<f64>,
}

impl Quick {
    fn new(found: &[Upper]) -> Quick {
        const COUNT: usize = 4096;
        let (low, high) = (found[0].ends()[0].x, found[found.len() - 1].ends()[1].x);
        let step = (high - low) / COUNT as f64;
        let mut of = 0;
        let above = (0..=COUNT).map(|i| {
            let height = low + step * i as f64;
            while of + 1 < found.len() && found[of].ends()[1].x < height {
                of += 1;
            }
            // In a gap there is nothing
            if found[of].ends()[0].x > height { 0.0 } else { found[of].above(height) }
        });
        Quick { low, step, above: above.collect() }
    }

    fn holds(&self, place: Vec3) -> bool {
        let at = (place.x - self.low) / self.step;
        let near = |i: f64| self.above.get(i as usize).is_some_and(|&above| place.y <= above);
        at >= 0.0 && near(at.floor()) && near(at.ceil())
    }
}

/// The pieces of the upper edge as closed ways from the axis to the axis.
fn outlines(mut pieces: Vec<Upper>) -> Result<Vec<Vec<Segment>>> {
    let gap = |a: &Upper, b: &Upper| b.ends()[0].x - a.ends()[1].x > STEP;
    let mut i = 0;
    while i < pieces.len() {
        let is_first = i == 0 || gap(&pieces[i - 1], &pieces[i]);
        let is_last = i + 1 == pieces.len() || gap(&pieces[i], &pieces[i + 1]);
        if is_first != is_last && pieces[i].curve.length() < CRUMB {
            pieces.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    let mut all: Vec<Vec<Segment>> = Vec::new();
    let mut now: Vec<Segment> = Vec::new();
    let mut last: Option<Vec3> = None;
    let count = pieces.len();
    let heights: Vec<f64> = pieces.iter().map(|piece| piece.ends()[0].x).collect();
    for (i, mut piece) in pieces.into_iter().enumerate() {
        // Where the outline comes to the axis or goes on without a step, the ends are put onto each other
        let [mut start, mut end] = piece.ends();
        let goes_on = last.filter(|before| start.x - before.x <= STEP);
        if start.y <= JOINT && goes_on.is_none() {
            start.y = 0.0;
        } else if let Some(before) = goes_on.filter(|before| (start.y - before.y).abs() <= JOINT) {
            start = before;
        }
        if end.y <= JOINT && (i + 1 == count || heights[i + 1] - end.x > STEP) {
            end.y = 0.0;
        }
        piece.curve = pinned(piece.curve, [start, end]);
        match last {
            Some(before) if start.x - before.x <= STEP => step(&mut now, before, start.y),
            Some(before) => {
                step(&mut now, before, 0.0);
                all.push(std::mem::take(&mut now));
                step(&mut now, Vec3::new(start.x, 0.0, 0.0), start.y);
            }
            None => step(&mut now, Vec3::new(start.x, 0.0, 0.0), start.y),
        }
        put(&mut now, piece.curve);
        last = Some(end);
    }
    if let Some(before) = last {
        step(&mut now, before, 0.0);
        all.push(now);
    }
    Ok(all)
}

/// A curve whose ends are moved to places hardly beside them. An arc and an ellipse only end elsewhere.
fn pinned(piece: Segment, ends: [Vec3; 2]) -> Segment {
    if (piece.start_point() - ends[0]).length() + (piece.end_point() - ends[1]).length() <= 1e-10 {
        return piece;
    }
    match &piece.curve {
        Curve::Line { .. } => {
            let way = ends[1] - ends[0];
            let Some(direction) = way.unit() else { return piece };
            Segment { curve: Curve::Line { origin: ends[0], direction }, start: 0.0, end: way.length() }
        }
        Curve::Spline(spline) => {
            let forwards = piece.start < piece.end;
            let mut own = spline.piece(piece.start.min(piece.end), piece.start.max(piece.end));
            if !forwards {
                own = own.reversed();
            }
            let (start, end) = own.domain();
            let count = own.points.len();
            own.points[0] = ends[0];
            own.points[count - 1] = ends[1];
            Segment { curve: Curve::Spline(Arc::new(own)), start, end }
        }
        curve => {
            let near = |p: Vec3, t: f64| geom::angle_near(curve.nearest(p), t);
            Segment { start: near(ends[0], piece.start), end: near(ends[1], piece.end), curve: curve.clone() }
        }
    }
}

/// A line square to the axis, from a place to another distance.
fn step(way: &mut Vec<Segment>, from: Vec3, to: f64) {
    let length = (to - from.y).abs();
    if length > JOINT {
        let direction = if to > from.y { Vec3::Y } else { -Vec3::Y };
        way.push(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: length });
    }
}

/// Adds a curve, as one with the curve before it where both are parts of one line or circle.
fn put(way: &mut Vec<Segment>, next: Segment) {
    const SAME: f64 = 1e-7;
    if let Some(last) = way.last_mut() {
        let (start, end) = (last.start_point(), next.end_point());
        match (&last.curve, &next.curve) {
            (Curve::Line { direction: one, .. }, Curve::Line { direction: two, .. }) if one.dot(*two) > 0.0 => {
                let whole = end - start;
                let beside = |p: Vec3| whole.unit().is_none_or(|way| (p - start).cross(way).length() > SAME);
                if !beside(last.end_point()) && !beside(next.start_point()) {
                    if let Some(direction) = whole.unit() {
                        let curve = Curve::Line { origin: start, direction };
                        *last = Segment { curve, start: 0.0, end: whole.length() };
                    }
                    return;
                }
            }
            (Curve::Circle { frame, radius }, Curve::Circle { frame: other, radius: size })
                if (frame.origin - other.origin).length() <= SAME && (radius - size).abs() <= SAME =>
            {
                last.end = geom::angle_near(last.curve.nearest(end), last.end);
                return;
            }
            _ => {}
        }
    }
    way.push(next);
}
