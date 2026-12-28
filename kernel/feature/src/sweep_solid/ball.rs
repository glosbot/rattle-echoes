// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball keeps its shape however it turns: what it passes through is the pipe around the way of its centre.

use super::{SAME, SMOOTH, SweepSolid, ends, heading};
use crate::checks::missing;
use crate::moved::{Axis, turn};
use crate::{Revolve, Sweep, revolve, sweep as pipe};
use body::{Body, Shapes, join, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Fault, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

/// The room that a whole ball passes through; `None` when the body is something else.
pub(super) fn sweep(shapes: &mut Shapes, step: &SweepSolid) -> Result<Option<Body>> {
    let faces = topology(shapes, step.body)?;
    let [face] = &faces.faces[..] else { return Ok(None) };
    let Some(Surface::Sphere { frame, radius }) = shapes.surfaces.get(face.surface as usize) else { return Ok(None) };
    let (centre, radius) = (frame.origin, *radius);
    if face.reversed || !face.loops.is_empty() {
        return Ok(None);
    }
    let way = centres(step, centre)?;
    if way.is_empty() {
        return Ok(Some(step.body.clone()));
    }
    let closed = (ends(&way[0])[0] - ends(&way[way.len() - 1])[1]).length() <= SAME;
    let mut parts = Vec::new();
    for (i, piece) in way.iter().enumerate() {
        parts.push(tube(shapes, piece, radius)?);
        // Where the way goes on without a corner the pipes meet in one disc. Elsewhere a ball or half of one closes them.
        let goes_on = |one: &Segment, two: &Segment| -> Result<bool> {
            let (a, b) = (heading(one, one.end)?, heading(two, two.start)?);
            Ok(a.cross(b).length() <= SMOOTH && a.dot(b) > 0.0)
        };
        let before = if i > 0 { Some(&way[i - 1]) } else { closed.then(|| &way[way.len() - 1]) };
        match before {
            None => parts.push(cap(shapes, ends(piece)[0], -heading(piece, piece.start)?, radius)?),
            Some(before) if !goes_on(before, piece)? => {
                parts.push(crate::sphere(shapes, ends(piece)[0], radius)?);
            }
            Some(_) => {}
        }
        if i + 1 == way.len() && !closed {
            parts.push(cap(shapes, ends(piece)[1], heading(piece, piece.end)?, radius)?);
        }
    }
    let all: Vec<&Body> = parts.iter().collect();
    Ok(Some(join(shapes, &all)?))
}

/// The way of the centre, without pieces on which it stands.
fn centres(step: &SweepSolid, centre: Vec3) -> Result<Vec<Segment>> {
    let origin = ends(&step.path[0])[0];
    let lost = || Error::broken("a path does not follow its body");
    let mut way = Vec::new();
    if step.keeps_direction || (centre - origin).length() <= SAME {
        let by = Matrix { origin: centre - origin, ..Matrix::IDENTITY };
        for piece in step.path {
            way.push(piece.moved(&by).ok_or_else(lost)?);
        }
        return Ok(way);
    }
    // The body turns with the path, and its centre with it
    let mut at = centre;
    let mut before: Option<Vec3> = None;
    for piece in step.path {
        let first = heading(piece, piece.start)?;
        if before.is_some_and(|old| old.cross(first).length() > SMOOTH || old.dot(first) < 0.0) {
            return Err(missing("a body that turns with the path at a corner of the path"));
        }
        before = Some(heading(piece, piece.end)?);
        match &piece.curve {
            Curve::Line { .. } => {
                let by = piece.end_point() - piece.start_point();
                let shift = Matrix { origin: at - piece.start_point(), ..Matrix::IDENTITY };
                way.push(piece.moved(&shift).ok_or_else(lost)?);
                at = at + by;
            }
            Curve::Circle { frame, .. } => {
                let angle = (piece.end - piece.start).clamp(-TAU, TAU);
                let foot = frame.origin + frame.z * (at - frame.origin).dot(frame.z);
                let out = at - foot;
                if out.length() > SAME {
                    let z = frame.z * angle.signum();
                    let x = out / out.length();
                    let own = Frame { origin: foot, x, y: z.cross(x), z };
                    let curve = Curve::Circle { frame: own, radius: out.length() };
                    way.push(Segment { curve, start: 0.0, end: angle.abs() });
                }
                at = turn(&Axis { origin: frame.origin, direction: frame.z }, angle)?.point(at);
            }
            _ => return Err(missing("a body that turns with a path that is not made of lines and arcs")),
        }
    }
    Ok(way)
}

fn disc(radius: f64) -> [Border; 1] {
    let curve = Curve::Circle { frame: Frame::WORLD, radius };
    [vec![(0, Segment { curve, start: 0.0, end: TAU })]]
}

/// The pipe without its ends.
fn tube(shapes: &mut Shapes, piece: &Segment, radius: f64) -> Result<Body> {
    let way = heading(piece, piece.start)?;
    let place = Frame::around(piece.start_point(), way).ok_or_else(|| Error::broken("a path without a direction"))?;
    let path = [piece.clone()];
    let borders = disc(radius);
    let step =
        Sweep { place, borders: &borders, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    pipe(shapes, &step).map_err(|error| match error.fault {
        Fault::Refused => missing("a ball on a path that bends more tightly than its radius"),
        _ => error,
    })
}

/// Half a ball, towards `out`.
fn cap(shapes: &mut Shapes, centre: Vec3, out: Vec3, radius: f64) -> Result<Body> {
    let around = Frame::around(centre, out).ok_or_else(|| Error::broken("a path without a direction"))?;
    // x of the outline is the distance from the axis and y the height along it
    let place = Frame { origin: centre, x: around.x, y: around.z, z: around.x.cross(around.z) };
    let line = |a: Vec3, b: Vec3| crate::extrude::straight([a, b]);
    let arc = Curve::Circle { frame: Frame::WORLD, radius };
    let border = vec![
        (0, line(Vec3::ZERO, Vec3::X * radius)?),
        (1, Segment { curve: arc, start: 0.0, end: FRAC_PI_2 }),
        (2, line(Vec3::Y * radius, Vec3::ZERO)?),
    ];
    let borders = [border];
    let axis = Axis { origin: centre, direction: around.z };
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
    let half = revolve(shapes, &step)?;
    Ok(half)
}
