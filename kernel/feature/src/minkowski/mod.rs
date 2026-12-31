// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The Minkowski sum: every point of one body moved by every point of the other.
//!
//! - The sum of two convex bodies is the hull of what they rest on, added pair by pair (`hull::sum`). It is exact.
//! - Every other body is cut into parts without inner edges (`parts`). The sum of a body that is made of parts is made of the
//!   sums of the parts, so these are joined at the end.
//! - A part without inner edges that is not convex, such as a plate with round holes, gets a new skin when the other body is
//!   a ball (`rounded`): every face is moved outwards, every edge becomes a part of a tube and every corner one of a ball.

mod parts;
mod rounded;

use crate::hull::sum::{Convex, convex, sum};
use body::{Body, Shapes, Topology, topology};
use num::{Error, Matrix, Result};

/// More pairs of parts than this take too long to join.
const MOST: usize = 600;

/// Edges shorter than this, in millimetres, are crumbs.
const SHORT: f64 = 0.01;
/// Triangles of less than half this size, in square millimetres, have no sure direction.
const FOLD: f64 = 1e-7;
/// From so many of the sums joining may begin, each time forward and backward.
const ORDERS: usize = 6;

/// One part of a body.
struct Part {
    body: Body,
    faces: Topology,
    /// What it rests on when it is convex.
    convex: Option<Convex>,
}

/// The Minkowski sum of two solids: all points p + q with p in the first and q in the second. Places count from the
/// origin, so a ball around the origin leaves the first body where it is.
///
/// With a ball this is an offset to the outside with round edges: faces stay planes, cylinders, cones, balls and rings,
/// edges become parts of tubes, and corners parts of balls. The result is exact, also for two bodies with flat faces, and
/// for one of these with a cylinder, a cone or anything else that `hull` goes around. Neither has to be convex.
///
/// Refused: an empty body and a surface body. Missing: two round bodies around different axes, neither of which is a ball;
/// a body with a round hole or another hollow face when the other one is no ball, or a ball that does not fit into it;
/// free surfaces; and inner edges between two round faces that do not lie in a plane.
pub fn minkowski(shapes: &mut Shapes, a: &Body, b: &Body) -> Result<Body> {
    for body in [a, b] {
        if !body.solid {
            return Err(Error::refused("a Minkowski sum with a surface body"));
        }
        if body.mesh.triangles.is_empty() {
            return Err(Error::refused("a Minkowski sum with an empty body"));
        }
    }
    let [one, two] = [divided(shapes, a)?, divided(shapes, b)?];
    if one.len().saturating_mul(two.len()) > MOST {
        return Err(Error::limit("a Minkowski sum of two bodies that together fall into more than 600 pairs of parts"));
    }
    let mut sums = Vec::new();
    for p in &one {
        for q in &two {
            sums.push(of_parts(shapes, p, q)?);
        }
    }
    if let [_] = &sums[..]
        && let Some(whole) = sums.pop()
    {
        return Ok(whole);
    }
    joined(shapes, &sums)
}

/// All sums as one body. They share many planes, cylinders and balls, with borders that differ in the last digits. What
/// joining makes of these depends on the order: now and then a triangle ends up beside its surface or folded back on it, or
/// a crumb of a face stays. So other orders are tried until a body has none of these; a body that is not sound is never
/// handed on.
fn joined(shapes: &mut Shapes, sums: &[Body]) -> Result<Body> {
    let mut orders: Vec<(Vec<&Body>, bool)> = Vec::new();
    for first in 0..sums.len().min(ORDERS) {
        let mut order: Vec<&Body> = sums.iter().collect();
        order.rotate_left(first);
        orders.push((order.clone(), false));
        order.reverse();
        orders.push((order, false));
    }
    orders.insert(orders.len().min(2), (sums.iter().collect(), true));
    let mut best: Option<(usize, Body)> = None;
    let mut fault = None;
    for (order, at_once) in &orders {
        let made = match order.split_first() {
            Some((first, rest)) if !at_once => {
                rest.iter().try_fold((*first).clone(), |all, next| body::join(shapes, &[&all, next]))
            }
            _ => body::join(shapes, order),
        };
        match made.and_then(|body| Ok((flaws(shapes, &body)?, body))) {
            Ok((0, body)) => return Ok(body),
            Ok((count, body)) if best.as_ref().is_none_or(|(least, _)| count < *least) => best = Some((count, body)),
            Ok(_) => {}
            Err(error) => fault = Some(error),
        }
    }
    match (best, fault) {
        (Some((_, body)), _) => Ok(body),
        (None, Some(error)) => Err(error),
        (None, None) => Err(Error::broken("a Minkowski sum of nothing")),
    }
}

/// How many edges are shorter than any that a part is made with, and how many triangles lie folded back on their face. Fails
/// for a body that is not sound.
fn flaws(shapes: &Shapes, body: &Body) -> Result<usize> {
    let faces = topology(shapes, body)?;
    let mut count = faces.edges.iter().filter(|edge| edge.curve.length() < SHORT).count();
    for (number, face) in faces.faces.iter().enumerate() {
        for triangle in &face.triangles {
            let [a, b, c] = body.mesh.triangles[*triangle as usize].map(|corner| body.mesh.points[corner as usize]);
            let across = (b - a).cross(c - a);
            if across.length() > FOLD {
                let normal = parts::normal(shapes, &faces, number as u32, (a + b + c) * (1.0 / 3.0))?;
                count += usize::from(across.dot(normal) < 0.0);
            }
        }
    }
    Ok(count)
}

fn divided(shapes: &mut Shapes, body: &Body) -> Result<Vec<Part>> {
    let mut found = Vec::new();
    for body in parts::parts(shapes, body)? {
        let faces = topology(shapes, &body)?;
        let convex = convex(shapes, &body, &faces)?;
        found.push(Part { body, faces, convex });
    }
    Ok(found)
}

fn of_parts(shapes: &mut Shapes, one: &Part, two: &Part) -> Result<Body> {
    if let (Some(a), Some(b)) = (&one.convex, &two.convex) {
        return sum(shapes, a, b);
    }
    for (part, other) in [(one, two), (two, one)] {
        if let Some((centre, radius)) = other.convex.as_ref().and_then(Convex::ball) {
            let grown = rounded::rounded(shapes, &part.body, &part.faces, radius)?;
            return crate::moved(shapes, &grown, &Matrix { origin: centre, ..Matrix::IDENTITY });
        }
    }
    Err(crate::checks::missing("a Minkowski sum of a body with a hollow round face and one that is no ball"))
}
