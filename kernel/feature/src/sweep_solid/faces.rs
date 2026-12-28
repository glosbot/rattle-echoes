// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which part of each face goes forwards on a stretch, and what those parts sweep.

use super::clip::half;
use super::convex::room;
use super::motion::Motion;
use super::patch::{Patch, Side, along, swept as solid};
use crate::checks::missing;
use body::{Body, Face, Shapes, Topology, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// A direction that is this close to lying in a face does not go out of it: the cosine of the angle to its normal.
const LEVEL: f64 = 1e-9;
/// The same for a normal that is taken at a point of the mesh.
const CURVED: f64 = 1e-7;
const SAME: f64 = 1e-6;

/// The parameters at which a curved piece of the path has to be cut: where it starts or stops leaving a flat face, and
/// every half turn, so that no wall meets itself.
pub(super) fn breaks(shapes: &Shapes, faces: &Topology, piece: &Segment) -> Result<Vec<f64>> {
    let (start, end) = (piece.start, piece.end);
    let (low, high) = (start.min(end), start.max(end));
    let mut cuts = Vec::new();
    match &piece.curve {
        Curve::Line { .. } | Curve::Spline(_) => {}
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            let count = ((high - low) / PI - 1e-9).ceil().max(1.0) as usize;
            cuts.extend((1..count).map(|i| low + (high - low) * i as f64 / count as f64));
        }
    }
    if !matches!(piece.curve, Curve::Line { .. }) {
        for face in &faces.faces {
            let Some(Surface::Plane { frame }) = shapes.surfaces.get(face.surface as usize) else { continue };
            roots(&piece.curve, frame.z, low, high, &mut cuts);
        }
    }
    let least = (high - low) * 1e-7;
    cuts.retain(|t| *t > low + least && *t < high - least);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| *a - *b < least);
    let mut all = vec![low];
    all.extend(cuts);
    all.push(high);
    if start > end {
        all.reverse();
    }
    Ok(all)
}

/// Where the direction of a curve lies in the planes with the normal `n`.
fn roots(curve: &Curve, n: Vec3, low: f64, high: f64, out: &mut Vec<f64>) {
    let value = |t: f64| {
        let [_, way, turn] = curve.derivatives(t);
        (n.dot(way), n.dot(turn))
    };
    let count = match curve {
        Curve::Spline(spline) => 32 * spline.points.len(),
        _ => 16 * (((high - low) / PI).ceil().max(1.0) as usize),
    };
    // Only a change of sign counts: where the value stays 0, the face slides along itself all the way
    let mut before: Option<(f64, f64)> = None;
    for i in 0..=count {
        let t = low + (high - low) * i as f64 / count as f64;
        let [_, way, _] = curve.derivatives(t);
        let now = n.dot(way);
        if now.abs() <= LEVEL * way.length() {
            continue;
        }
        if let Some((last, _)) = before.filter(|(_, then)| then * now < 0.0) {
            out.push(num::root(value, last, t).unwrap_or((last + t) / 2.0));
        }
        before = Some((t, now));
    }
}

fn surface_of<'a>(shapes: &'a Shapes, face: &Face) -> Result<&'a Surface> {
    let surface = shapes.surfaces.get(face.surface as usize);
    surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))
}

/// The parts of one face that go forwards.
fn forward(
    pose: &Body,
    faces: &Topology,
    face: &Face,
    surface: &Surface,
    motion: &Motion,
    patches: &mut Vec<Patch>,
) -> Result<()> {
    match surface {
        Surface::Plane { frame } => flat(faces, face, frame, motion, patches),
        _ => round(pose, faces, face, surface, motion, patches),
    }
}

/// The solids that the forward parts of the faces of `pose` sweep on one stretch. With `as_one` they become one solid:
/// that is right for a convex body that keeps its direction, where no two of these sweeps reach into each other (a
/// point that the body met twice on such a way would lie in front of the face it met first).
pub(super) fn swept(shapes: &mut Shapes, pose: &Body, motion: &Motion, as_one: bool) -> Result<Vec<Body>> {
    let faces = topology(shapes, pose)?;
    let mut patches = Vec::new();
    for face in &faces.faces {
        forward(pose, &faces, face, surface_of(shapes, face)?, motion, &mut patches)?;
    }
    if as_one && !patches.is_empty() {
        return Ok(vec![room(shapes, &patches, &patches, motion)?]);
    }
    patches.iter().map(|patch| solid(shapes, patch, motion)).collect()
}

/// The whole room of a convex body on a straight stretch, without joining.
pub(super) fn swept_convex(shapes: &mut Shapes, pose: &Body, motion: &Motion) -> Result<Body> {
    let Motion::Shift(path) = motion else { return Err(Error::broken("only a shift needs no joining")) };
    let backwards = Motion::Shift(Segment { start: path.end, end: path.start, ..path.clone() });
    let faces = topology(shapes, pose)?;
    let (mut ahead, mut rest) = (Vec::new(), Vec::new());
    for face in &faces.faces {
        let surface = surface_of(shapes, face)?;
        let before = ahead.len();
        forward(pose, &faces, face, surface, motion, &mut ahead)?;
        if ahead.len() == before {
            rest.push(whole(&faces, face, surface));
        } else {
            forward(pose, &faces, face, surface, &backwards, &mut rest)?;
        }
    }
    room(shapes, &ahead, &rest, motion)
}

/// A face as it is.
fn whole(faces: &Topology, face: &Face, surface: &Surface) -> Patch {
    let mut all = borders(faces, face);
    let surface = match surface {
        Surface::Plane { frame } => {
            let normal = if face.reversed { -frame.z } else { frame.z };
            Frame::around(frame.origin, normal).map_or_else(|| surface.clone(), |frame| Surface::Plane { frame })
        }
        _ => {
            if face.reversed {
                for chain in &mut all {
                    *chain = chain.iter().rev().map(|s| Side { piece: s.piece.reversed(), ..s.clone() }).collect();
                }
            }
            surface.clone()
        }
    };
    Patch { surface, borders: all }
}

/// The borders of a face as they walk it, seen against the outward normal.
fn borders(faces: &Topology, face: &Face) -> Vec<Vec<Side>> {
    let side = |&(edge, back): &(u32, bool)| {
        let whole = faces.edges[edge as usize].curve.clone();
        let piece = if back { whole.reversed() } else { whole.clone() };
        Side { piece, whole }
    };
    face.loops.iter().map(|one| one.edges.iter().map(side).collect()).collect()
}

fn flat(faces: &Topology, face: &Face, frame: &Frame, motion: &Motion, patches: &mut Vec<Patch>) -> Result<()> {
    let normal = if face.reversed { -frame.z } else { frame.z };
    let through = frame.origin;
    let plane = Frame::around(through, normal).ok_or_else(|| Error::broken("a plane without a normal"))?;
    let surface = Surface::Plane { frame: plane };
    match motion {
        Motion::Shift(_) => {
            let way = motion.velocity(face.centre, 0.5).unit();
            if way.is_some_and(|way| way.dot(normal) > LEVEL) {
                patches.push(Patch { surface, borders: borders(faces, face) });
            }
        }
        Motion::Turn { origin, axis, angle } => {
            // How fast a point leaves the face is a linear function on it
            let gradient = normal.cross(*axis) * angle.signum();
            if gradient.length() > LEVEL {
                for part in half(&borders(faces, face), normal, gradient, *origin)? {
                    patches.push(Patch { surface: surface.clone(), borders: part });
                }
            }
        }
    }
    Ok(())
}

/// The smallest and the largest of the cosines between the way of a point and the outward normal there.
fn range(pose: &Body, face: &Face, surface: &Surface, motion: &Motion) -> (f64, f64) {
    let (mut least, mut most) = (0.0f64, 0.0f64);
    let sign = if face.reversed { -1.0 } else { 1.0 };
    for &triangle in &face.triangles {
        for corner in pose.mesh.triangles[triangle as usize] {
            let p = pose.mesh.points[corner as usize];
            let foot = surface.nearest(p);
            let Some(normal) = surface.normal(foot.u, foot.v) else { continue };
            for at in [0.0, 0.25, 0.5, 0.75, 1.0] {
                if let Some(way) = motion.velocity(p, at).unit() {
                    let value = sign * normal.dot(way);
                    (least, most) = (least.min(value), most.max(value));
                }
            }
        }
    }
    (least, most)
}

fn round(
    pose: &Body,
    faces: &Topology,
    face: &Face,
    surface: &Surface,
    motion: &Motion,
    patches: &mut Vec<Patch>,
) -> Result<()> {
    let (least, most) = range(pose, face, surface, motion);
    if most <= CURVED {
        return Ok(());
    }
    let sign = if face.reversed { -1.0 } else { 1.0 };
    // The way that decides which side of a cylinder or cone goes forwards
    let way = match (motion, surface) {
        (Motion::Shift(path), _) if matches!(path.curve, Curve::Line { .. }) => motion.velocity(Vec3::ZERO, 0.0),
        (Motion::Turn { origin, axis, angle }, Surface::Cylinder { frame, .. })
            if frame.z.cross(*axis).length() <= LEVEL =>
        {
            axis.cross(frame.origin - *origin) * angle.signum()
        }
        _ => return Err(missing("a round face that goes forwards on a curved way, other than that of a ball,")),
    };
    let way = way.unit().ok_or_else(|| Error::broken("a move without a direction"))?;
    let all_forward = least >= -CURVED;
    let turned = |patches: &mut Vec<Patch>| patches.push(self::whole(faces, face, surface));
    match surface {
        Surface::Cylinder { frame, radius } => {
            if all_forward {
                turned(patches);
                return Ok(());
            }
            cone(faces, face, surface, frame, *radius, 0.0, way, sign, patches)
        }
        Surface::Cone { frame, radius, half_angle } => {
            if all_forward {
                turned(patches);
                return Ok(());
            }
            cone(faces, face, surface, frame, *radius, *half_angle, way, sign, patches)
        }
        Surface::Sphere { frame, radius } => {
            if all_forward {
                turned(patches);
            } else if face.loops.is_empty() {
                let top = Frame::around(frame.origin, way * sign).ok_or_else(|| Error::broken("a ball"))?;
                let surface = Surface::Sphere { frame: top, radius: *radius };
                patches.push(Patch { surface, borders: vec![vec![Side::new(circle(top, *radius, 0.0, TAU))]] });
            } else {
                return Err(missing("a move across a part of a ball that goes partly forwards and partly backwards"));
            }
            Ok(())
        }
        Surface::Torus { frame, major, minor } => {
            if frame.z.cross(way).length() > LEVEL {
                return Err(missing("a move that meets a torus slantwise"));
            }
            if all_forward {
                turned(patches);
            } else if face.loops.is_empty() {
                let up = way * sign;
                let top = Frame::around(frame.origin, up).ok_or_else(|| Error::broken("a ring"))?;
                // The half of the tube that looks along the way, between its innermost and outermost circles
                let outer = circle(top, major + minor, 0.0, TAU);
                let inner = circle(top, major - minor, TAU, 0.0);
                let borders = vec![vec![Side::new(outer)], vec![Side::new(inner)]];
                patches.push(Patch { surface: surface.clone(), borders });
            } else {
                return Err(missing("a move across a part of a torus that goes partly forwards and partly backwards"));
            }
            Ok(())
        }
        _ => Err(missing("a move across a spline surface")),
    }
}

fn circle(frame: Frame, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

/// The forward part of a face on a cylinder or a cone that is a whole part of it between two circles and two straight
/// lines, between two circles alone, or between a circle and the tip. `way` is the direction of the move; `sign` is -1
/// where the body lies outside the surface.
#[expect(clippy::too_many_arguments, reason = "the numbers of the surface, one by one")]
fn cone(
    faces: &Topology,
    face: &Face,
    surface: &Surface,
    frame: &Frame,
    radius: f64,
    half_angle: f64,
    way: Vec3,
    sign: f64,
    patches: &mut Vec<Patch>,
) -> Result<()> {
    let odd = || missing("a move across a round face that is not bounded by two circles and two straight lines");
    let slope = half_angle.tan();
    let height = |p: Vec3| (p - frame.origin).dot(frame.z);
    let angle = |p: Vec3| (p - frame.origin).dot(frame.y).atan2((p - frame.origin).dot(frame.x));
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut arcs: Vec<(f64, f64, f64)> = Vec::new();
    for &(edge, _) in face.loops.iter().flat_map(|one| &one.edges) {
        let edge = &faces.edges[edge as usize].curve;
        for p in [edge.start_point(), edge.end_point()] {
            (low, high) = (low.min(height(p)), high.max(height(p)));
        }
        match &edge.curve {
            Curve::Line { .. } => {}
            Curve::Circle { frame: own, .. } if own.z.cross(frame.z).length() <= 1e-8 => {
                // Where it begins around the axis and how far it goes, counter-clockwise
                let span = (edge.end - edge.start).abs().min(TAU);
                let back = (edge.end - edge.start) * own.z.dot(frame.z) < 0.0;
                let first = if back { edge.end_point() } else { edge.start_point() };
                arcs.push((height(own.origin), angle(first), span));
            }
            _ => return Err(odd()),
        }
    }
    // A cone that ends in its tip has one circle there, and no edge at the tip
    if high - low <= SAME && face.loops.len() == 1 && slope != 0.0 {
        let tip = -radius / slope;
        (low, high) = (low.min(tip), high.max(tip));
    }
    if !(high - low > SAME) || arcs.iter().any(|(h, ..)| (h - low).abs() > SAME && (h - high).abs() > SAME) {
        return Err(odd());
    }
    let at = arcs.first().ok_or_else(odd)?.0;
    let mine: Vec<&(f64, f64, f64)> = arcs.iter().filter(|(h, ..)| (h - at).abs() <= SAME).collect();
    let span: f64 = mine.iter().map(|arc| arc.2).sum();
    let follows = |a: f64, b: f64| ((a - b + PI).rem_euclid(TAU) - PI).abs() < 1e-7;
    let full = span >= TAU - 1e-7;
    let first = mine.iter().find(|a| !mine.iter().any(|b| follows(b.1 + b.2, a.1)));
    let from = if full { 0.0 } else { first.ok_or_else(odd)?.1 };
    // The area shows that nothing is missing from the rectangle, as a hole would
    let middle = radius + slope * (low + high) / 2.0;
    let area = span.min(TAU) * middle * (high - low) / half_angle.cos();
    if !((area - face.area).abs() <= 1e-6 * area + 1e-9) {
        return Err(odd());
    }

    let (x, y) = (way.dot(frame.x), way.dot(frame.y));
    let across = x.hypot(y);
    let shift = slope * way.dot(frame.z) / across;
    if !(shift.abs() < 1.0) {
        return Err(Error::broken("a face that goes partly forwards has no line where it turns"));
    }
    let (middle, reach) = (y.atan2(x), shift.acos());
    let (ahead, width) = if sign > 0.0 { (middle - reach, 2.0 * reach) } else { (middle + reach, TAU - 2.0 * reach) };
    let mut parts = Vec::new();
    if full {
        parts.push((ahead, ahead + width));
    } else {
        for turn in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            let (a, b) = (from.max(ahead + turn * TAU), (from + span).min(ahead + width + turn * TAU));
            if b - a > 1e-7 {
                parts.push((a, b));
            }
        }
    }
    let level = |h: f64| Frame { origin: frame.origin + frame.z * h, ..*frame };
    let wide = |h: f64| radius + slope * h;
    for (a, b) in parts {
        let mut chain = Vec::new();
        let point = |u: f64, h: f64| level(h).origin + (frame.x * u.cos() + frame.y * u.sin()) * wide(h);
        let line = |u: f64, one: f64, two: f64| crate::extrude::straight([point(u, one), point(u, two)]);
        if wide(low) > SAME {
            chain.push(Side::new(circle(level(low), wide(low), a, b)));
        }
        chain.push(Side::new(line(b, low, high)?));
        if wide(high) > SAME {
            chain.push(Side::new(circle(level(high), wide(high), b, a)));
        }
        chain.push(Side::new(line(a, high, low)?));
        debug_assert!(chain.iter().all(|side| surface.nearest(along(&side.piece, 0.5)).distance.abs() < SAME));
        patches.push(Patch { surface: surface.clone(), borders: vec![chain] });
    }
    Ok(())
}
