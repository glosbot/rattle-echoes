// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One body cut into several.

use crate::checks::finite;
use crate::outline::SAME;
use crate::surface::{self, Cutter, Lies};
use body::partition::{self, split_extended};
use body::{Body, Mesh, Shapes, cut, intersect, measure, pieces};
use geom::{Frame, Surface};
use num::{Error, Fault, Result, Vec3};

/// What a body is split with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knife<'a> {
    /// The endless x-y plane of a frame. Its front is where z points.
    Plane(&'a Frame),
    /// A solid splits with its skin, a surface body with its faces.
    Body {
        /// Its back is what a solid encloses, or where the faces of a surface body look away from.
        body: &'a Body,
        /// A surface body that ends inside goes on in its own shape; without this it is refused. One that does not
        /// divide the body as it is goes on, too. Nothing changes for a solid, and for a surface body that divides.
        extend: bool,
    },
}

/// The parts of a solid or of a surface body, each one connected, from the back of the knife to its front, on each side
/// the largest first. A knife that misses, or enters by less than 1e-6 mm, gives back the body alone, however many parts
/// it has. What lies in the knife counts to its back. An empty body is refused.
///
/// A surface body that is divided by a knife which had to be made longer comes in parts of which the largest is the first.
pub fn split(shapes: &mut Shapes, body: &Body, knife: Knife) -> Result<Vec<Body>> {
    if body.mesh.triangles.is_empty() {
        return Err(Error::refused("split: there is no body"));
    }
    if let Knife::Plane(plane) = knife {
        let fits = finite(plane.origin) && (plane.z.length() - 1.0).abs() < 1e-9;
        if !fits {
            return Err(Error::argument("split: a knife plane needs a place and a normal of length 1"));
        }
    }
    if !body.solid {
        return split_sheet(shapes, body, knife);
    }
    let [back, front] = match knife {
        Knife::Plane(plane) => match sheet(shapes, body, plane) {
            Some(sheet) => body::split(shapes, body, &sheet)?,
            None => return Ok(vec![body.clone()]),
        },
        Knife::Body { body: tool, .. } if tool.solid => [intersect(shapes, body, tool)?, cut(shapes, body, &[tool])?],
        Knife::Body { body: tool, extend } => match body::split(shapes, body, tool) {
            Ok(halves) if !extend || halves.iter().all(|half| !half.mesh.triangles.is_empty()) => halves,
            // It ends inside, for between a solid and a surface body nothing else is refused, or it is beside the solid
            Err(error) if !extend || error.fault != Fault::Refused => return Err(error),
            _ => {
                let sides = split_extended(shapes, body, tool)?;
                return Ok(sides.map_or_else(|| vec![body.clone()], |sides| sides.concat()));
            }
        },
    };
    if back.mesh.triangles.is_empty() || front.mesh.triangles.is_empty() {
        return Ok(vec![body.clone()]);
    }
    let mut parts = pieces(&back)?;
    parts.extend(pieces(&front)?);
    Ok(parts)
}

fn split_sheet(shapes: &mut Shapes, body: &Body, knife: Knife) -> Result<Vec<Body>> {
    let (cutter, extend) = match knife {
        Knife::Plane(plane) => (Cutter::Plane(plane), false),
        Knife::Body { body, extend } => (Cutter::Body(body), extend && !body.solid),
    };
    let (mut parts, loose) = surface::pieces(shapes, body, &[cutter])?;
    if let (Some(_), true, Knife::Body { body: tool, .. }) = (&loose, extend, knife) {
        return partition::split_sheet(shapes, body, tool, true);
    }
    if loose.is_some() || parts.iter().any(|part| part.lies[0] == Lies::Around) {
        return Err(Error::refused("split: the knife ends inside the surface body and does not part it"));
    }
    let is_front = |part: &surface::Piece| matches!(part.lies[0], Lies::Front | Lies::Outside);
    let count = parts.iter().filter(|part| is_front(part)).count();
    if count == 0 || count == parts.len() {
        return Ok(vec![body.clone()]);
    }
    let mut sizes = Vec::with_capacity(parts.len());
    for part in parts.drain(..) {
        sizes.push((is_front(&part), measure(shapes, &part.body)?.area, part.body));
    }
    sizes.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    Ok(sizes.into_iter().map(|(_, _, part)| part).collect())
}

/// The part of a plane that reaches beyond the body on all sides; none if the body lies on one side of it.
fn sheet(shapes: &mut Shapes, body: &Body, plane: &Frame) -> Option<Body> {
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in &body.mesh.points {
        let p = plane.local(*p);
        for (i, along) in [p.x, p.y, p.z].into_iter().enumerate() {
            low[i] = low[i].min(along);
            high[i] = high[i].max(along);
        }
    }
    if !(low[2] < -SAME && high[2] > SAME) {
        return None;
    }
    let [left, right] = [low[0] - 1.0, high[0] + 1.0];
    let [near, far] = [low[1] - 1.0, high[1] + 1.0];
    let corners = [(left, near), (right, near), (right, far), (left, far)];
    let points = corners.map(|(x, y)| plane.point(Vec3::new(x, y, 0.0))).to_vec();
    let surface = shapes.number(Surface::Plane { frame: *plane });
    let mesh = Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] };
    Some(Body { mesh, solid: false })
}
