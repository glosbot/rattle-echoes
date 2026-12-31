// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The room that a solid passes through while it moves along a path.
//!
//! A point of that room is in the body at the start, or the body reached it through one of its faces, at a moment when
//! that face went forwards there. So the room is the body at the start, joined with what the forward parts of the faces
//! sweep. Each of these is a solid with exact faces: the part of the face where it starts, the same part where it
//! ends, and what its borders leave on the way. A ball is different: it is the pipe around the way of its centre.

mod ball;
mod clip;
mod convex;
mod faces;
mod motion;
mod patch;

use crate::checks::{finite, missing};
use crate::moved;
use body::{Body, Shapes, join, topology};
use geom::{Curve, Segment, Surface};
use motion::Motion;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

/// A solid and the path along which it moves.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepSolid<'a> {
    /// The solid where it stands before it moves.
    pub body: &'a Body,
    /// Pieces of curves in walking order. Only the way they go counts, not where they lie: the body moves by
    /// path(t) − path(start). When it turns with the path, an arc turns it around the axis of the arc, and there the
    /// place of that axis counts too.
    pub path: &'a [Segment],
    /// The body keeps its direction in space. Otherwise it is carried rigidly along lines and arcs that go on into each
    /// other without a corner.
    pub keeps_direction: bool,
}

/// Gaps and lengths below this are nothing, in mm.
const SAME: f64 = 1e-6;

/// Directions closer than this to each other go on without a corner: the sine of the angle between them.
const SMOOTH: f64 = 1e-9;

/// The room that the body passes through, as one solid. A path that comes back over itself is fine.
///
/// Refused: a surface body, an empty body, a path without pieces or with a gap. Missing: a path with a corner or a
/// curve that is not an arc while the body turns with it, a curved path for a body with round faces that is not a ball,
/// a move across a round face that is not a whole part of a cylinder or cone between two circles and two straight
/// lines, parts of the room that share a wall on a spline surface (a turn around an axis skew to edges, or a body that
/// is not convex on a slanted or curved way), a move that meets a torus or a spline surface slantwise, and a ball on a path that bends more tightly than
/// its radius.
pub fn sweep_solid(shapes: &mut Shapes, step: &SweepSolid) -> Result<Body> {
    if !step.body.solid {
        return Err(Error::refused("the room that a surface body passes through is not a solid"));
    }
    if step.body.mesh.triangles.is_empty() {
        return Err(Error::refused("an empty body passes through no room"));
    }
    check_path(step.path)?;
    if step.body.mesh.surfaces.iter().any(|surface| *surface as usize >= shapes.surfaces.len()) {
        return Err(Error::argument("the body names a surface that the table does not have"));
    }
    if let Some(room) = ball::sweep(shapes, step)? {
        return Ok(room);
    }
    let faces = topology(shapes, step.body)?;
    let convex = convex::is_convex(shapes, step.body, &faces);
    // A ring along its axis is like a convex body here: nothing that goes forwards meets it again
    let ring = match (&faces.faces[..], step.path) {
        ([face], [piece @ Segment { curve: Curve::Line { direction, .. }, .. }]) if face.loops.is_empty() => {
            let surface = shapes.surfaces.get(face.surface as usize);
            matches!(surface, Some(Surface::Torus { frame, .. }) if frame.z.cross(*direction).length() <= SMOOTH)
                && (piece.end - piece.start).abs() > 0.0
        }
        _ => false,
    };
    // A convex body on one stretch on which no face turns from forwards to backwards needs no joining
    if let [piece] = step.path
        && (convex || ring)
        && (step.keeps_direction || matches!(piece.curve, Curve::Line { .. }))
        && faces::breaks(shapes, &faces, piece)?.len() == 2
    {
        return faces::swept_convex(shapes, step.body, &Motion::Shift(piece.clone()));
    }
    let parts = if step.keeps_direction { shifted(shapes, step, convex)? } else { carried(shapes, step)? };
    let mut all: Vec<&Body> = vec![step.body];
    all.extend(&parts);
    apart(shapes, &all)?;
    join(shapes, &all)
}

/// Joining cannot tell that two spline surfaces lie on each other, and would leave slivers between them.
fn apart(shapes: &Shapes, bodies: &[&Body]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for body in bodies {
        let own: BTreeSet<u32> = body.mesh.surfaces.iter().copied().collect();
        for number in own {
            let spline = matches!(shapes.surfaces.get(number as usize), Some(Surface::Spline(_)));
            if spline && !seen.insert(number) {
                return Err(missing("joining two parts of the room that share a wall on a spline surface"));
            }
        }
    }
    Ok(())
}

fn ends(piece: &Segment) -> [Vec3; 2] {
    [piece.start_point(), piece.end_point()]
}

/// The direction of travel at a parameter of a piece, with length 1.
fn heading(piece: &Segment, t: f64) -> Result<Vec3> {
    let way = piece.curve.derivatives(t)[1] * (piece.end - piece.start).signum();
    way.unit().ok_or_else(|| Error::refused("the path stands still at one of its places"))
}

fn check_path(path: &[Segment]) -> Result<()> {
    if path.is_empty() {
        return Err(Error::refused("a sweep needs a path"));
    }
    for piece in path {
        let [a, b] = ends(piece);
        if !crate::checks::in_reach(piece) {
            return Err(Error::argument("the path has numbers that are not finite or beyond 1e9 mm"));
        }
        if !(finite(a) && finite(b) && (piece.end - piece.start).abs() > 0.0) {
            return Err(Error::refused("a piece of the path has no length"));
        }
    }
    if path.windows(2).any(|pair| (ends(&pair[0])[1] - ends(&pair[1])[0]).length() > SAME) {
        return Err(Error::refused("the path has a gap"));
    }
    Ok(())
}

/// What the body passes through while it keeps its direction, without the body at the start.
fn shifted(shapes: &mut Shapes, step: &SweepSolid, convex: bool) -> Result<Vec<Body>> {
    let faces = topology(shapes, step.body)?;
    let origin = ends(&step.path[0])[0];
    let mut parts = Vec::new();
    for piece in step.path {
        let breaks = faces::breaks(shapes, &faces, piece)?;
        for pair in breaks.windows(2) {
            let part = Segment { curve: piece.curve.clone(), start: pair[0], end: pair[1] };
            let by = part.start_point() - origin;
            let pose = moved(shapes, step.body, &motion::shift(by))?;
            parts.extend(faces::swept(shapes, &pose, &Motion::Shift(part), convex)?);
        }
    }
    Ok(parts)
}

/// The same while the body turns with the path.
fn carried(shapes: &mut Shapes, step: &SweepSolid) -> Result<Vec<Body>> {
    let mut pose = step.body.clone();
    let mut parts = Vec::new();
    let mut before: Option<Vec3> = None;
    for piece in step.path {
        let first = heading(piece, piece.start)?;
        if before.is_some_and(|way| way.cross(first).length() > SMOOTH || way.dot(first) < 0.0) {
            return Err(missing("a body that turns with the path at a corner of the path"));
        }
        before = Some(heading(piece, piece.end)?);
        match &piece.curve {
            Curve::Line { .. } => {
                let motion = Motion::Shift(piece.clone());
                parts.extend(faces::swept(shapes, &pose, &motion, false)?);
                pose = moved(shapes, &pose, &motion.matrix()?)?;
            }
            Curve::Circle { frame, .. } => {
                let angle = (piece.end - piece.start).clamp(-TAU, TAU);
                // Half a turn at the most, so that no surface meets itself
                let count = (angle.abs() / PI - 1e-9).ceil().max(1.0) as usize;
                let motion = Motion::Turn { origin: frame.origin, axis: frame.z, angle: angle / count as f64 };
                for _ in 0..count {
                    parts.extend(faces::swept(shapes, &pose, &motion, false)?);
                    pose = moved(shapes, &pose, &motion.matrix()?)?;
                }
            }
            _ => return Err(missing("a body that turns with a path that is not made of lines and arcs")),
        }
    }
    Ok(parts)
}
