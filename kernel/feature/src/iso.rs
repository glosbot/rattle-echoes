// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines of a face along which one parameter of its surface stays the same.

use body::measure::Patch;
use body::{Body, Shapes, Topology, Trimmed};
use geom::{Curve, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A point this far from the face, in millimetres, still counts as on it: as far as the points of its triangles may lie
/// beside its exact edges.
const NEAR: f64 = 0.01;
/// Two ends this close together are one, in millimetres.
const JOINT: f64 = 1e-5;
/// Beside a pole a line of constant v is a circle; below this radius, in millimetres, it is the pole itself.
const POINT: f64 = 1e-6;

/// The lines of constant parameter through a point of a face, cut to the face; holes divide them. First those of constant
/// u, then those of constant v, as [`Surface`] describes the parameters: on a cylinder the straight line along it and
/// the circle around it, on a ball half a circle from pole to pole and a circle of latitude, on a plane the lines along
/// the y and the x axis of its frame.
///
/// All pieces of each line come back, in the order in which the parameter grows, and not only the one through the point: a
/// face with a hole has two, and [`Segment::nearest`] tells which one is meant. Lines, circles and arcs are exact, and so
/// are the splines on a spline surface. On a closed surface a piece may run over the seam and is still one.
///
/// In a pole of a ball, in the tip of a cone and at a side of a spline surface without a length, the line of constant v is
/// a point, so that list is empty; of the lines through the pole the one at the angle 0 comes back.
///
/// The line follows the face: keep the two numbers that [`face_place`] gives, and [`face_lines_at`] finds the line again
/// after the body has changed.
///
/// Refused: a point more than 0.01 mm beside the face, or without numbers. An argument error: a face that is not there.
pub fn face_lines(shapes: &Shapes, body: &Body, topology: &Topology, face: u32, at: Vec3) -> Result<[Vec<Segment>; 2]> {
    face_lines_at(shapes, body, topology, face, face_place(shapes, body, topology, face, at)?)
}

/// The parameters u and v of a point on a face: what one keeps to find the lines through it again when the body has
/// changed. Refused and an argument error as for [`face_lines`].
pub fn face_place(shapes: &Shapes, body: &Body, topology: &Topology, face: u32, at: Vec3) -> Result<[f64; 2]> {
    let patch = patch_of(shapes, body, topology, face)?;
    if !at.is_finite() {
        return Err(Error::argument("the point on the face is not a number"));
    }
    let foot = patch.surface().nearest(at);
    let on_it = patch.surface().point(foot.u, foot.v);
    let beside = |edge: &Segment| (edge.curve.point(edge.nearest(on_it)) - on_it).length();
    let borders = topology.faces[face as usize].loops.iter().flat_map(|own| &own.edges);
    let is_on = foot.distance.abs() <= NEAR
        && (patch.has(foot.u, foot.v)
            || borders.into_iter().any(|&(edge, _)| beside(&topology.edges[edge as usize].curve) <= NEAR));
    if !is_on {
        let Vec3 { x, y, z } = at;
        return Err(Error::refused(format!("the point ({x:.4}, {y:.4}, {z:.4}) does not lie on face {face}")));
    }
    Ok([foot.u, foot.v])
}

/// As [`face_lines`], for a place given by its parameters u and v. The place may lie in a hole or beside the face: its
/// lines go through all the same, and a line that misses the face gives an empty list. An angle may be more than one turn.
///
/// Refused: parameters beyond the end of a spline surface or the poles of a ball.
pub fn face_lines_at(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    face: u32,
    [u, v]: [f64; 2],
) -> Result<[Vec<Segment>; 2]> {
    let patch = patch_of(shapes, body, topology, face)?;
    if !(u.is_finite() && v.is_finite()) {
        return Err(Error::argument("the place on the face is not a number"));
    }
    if patch.point(u, v).is_none() {
        return Err(Error::refused(format!("the surface of face {face} ends before the place ({u}, {v})")));
    }
    let surface = patch.surface();
    // Everything that the face can reach, whether it goes around or not
    let [u_range, v_range] = match surface {
        Surface::Spline(spline) => [spline.domain_u(), spline.domain_v()],
        _ => patch.range()?,
    };
    let [u, v] = inside(surface, [u, v]);
    let trimmed = Trimmed::new(shapes, body, topology, Some(&[face]))?;
    let along = surface.line_at_u(u, v_range);
    let across = surface.line_at_v(v, u_range).filter(|line| match &line.curve {
        Curve::Circle { radius, .. } => *radius > POINT,
        _ => true,
    });
    let cut = |line: Option<Segment>| -> Result<Vec<Segment>> {
        match line.filter(|line| line.length() > JOINT) {
            Some(line) => over_the_seam(trimmed.on_face(face, &whole(line))?),
            None => Ok(Vec::new()),
        }
    };
    Ok([cut(Some(along))?, cut(across)?])
}

fn patch_of<'a>(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology, face: u32) -> Result<Patch<'a>> {
    if face as usize >= topology.faces.len() {
        return Err(Error::argument(format!("the body has no face {face}")));
    }
    Patch::new(shapes, &body.mesh, topology, face as usize)
}

/// Parameters of a closed spline surface that lie beyond its seam, put back between its ends.
fn inside(surface: &Surface, [u, v]: [f64; 2]) -> [f64; 2] {
    let Surface::Spline(spline) = surface else { return [u, v] };
    let one = |t: f64, (first, last): (f64, f64), is_closed: bool| {
        if is_closed && !(first..=last).contains(&t) {
            first + (t - first).rem_euclid(last - first)
        } else {
            t.clamp(first, last)
        }
    };
    [one(u, spline.domain_u(), spline.is_closed_u()), one(v, spline.domain_v(), spline.is_closed_v())]
}

/// A piece of a circle as the whole circle, when it is nearly one: the face may begin anywhere on it.
fn whole(line: Segment) -> Segment {
    match (&line.curve, line.curve.period()) {
        (Curve::Circle { .. }, Some(period)) if (line.end - line.start).abs() > period - 1e-6 => {
            Segment { end: line.start + period, ..line }
        }
        _ => line,
    }
}

/// On a closed spline the last piece and the first one are one when both reach its seam and go on smoothly there.
fn over_the_seam(mut pieces: Vec<Segment>) -> Result<Vec<Segment>> {
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else { return Ok(pieces) };
    let Curve::Spline(spline) = &first.curve else { return Ok(pieces) };
    let (low, high) = spline.domain();
    let meets = pieces.len() > 1 && first.start == low && last.end == high && spline.is_closed();
    let goes_on = |spline: &Spline| {
        let ways = [spline.derivatives(low)[1].unit(), spline.derivatives(high)[1].unit()];
        matches!(ways, [Some(a), Some(b)] if a.cross(b).length() < 1e-6 && a.dot(b) > 0.0)
    };
    if !meets || !goes_on(spline) {
        return Ok(pieces);
    }
    let joined = Spline::joined(&[last.clone(), first.clone()], JOINT)?;
    let (start, end) = joined.domain();
    pieces.pop();
    pieces[0] = Segment { curve: Curve::Spline(Arc::new(joined)), start, end };
    Ok(pieces)
}
