// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outline of a solid from one side: the shadow that it throws, as flat areas.
//!
//! Where the faces that look to the viewer end, there is a line around them: along an edge of the body, or across a round
//! face that turns away. Each point of the shadow has at least one such face above it, so what these lines go around is
//! the shadow.

use super::front::Front;
use super::look::{Look, Screen};
use crate::{Body, Shapes, Topology};
use area2d::Area;
use geom::Frame;
use num::{Error, Result};

/// The areas that a solid covers when one looks at it against the z axis of a frame, in the x and y of that frame, from
/// small to large. Holes that go through are holes. It is the [`shadow`] straight down onto the plane z = 0.
pub fn outline(shapes: &Shapes, body: &Body, topology: &Topology, place: &Frame) -> Result<Vec<Area>> {
    shadow(shapes, body, topology, Look::Along(-place.z), place)
}

/// The shadow of a solid on the plane z = 0 of a frame, in the x and y of that frame, from small to large: light falls in
/// one direction, or comes from a point. It does not matter whether the body lies before the plane, behind it or on both
/// sides. Each piece of a border comes with the number of a surface that has its end there; where two edges lie above each
/// other, it is that of one of them.
///
/// Lines stay exact, and in light of one direction so do circles and ellipses. In light from a point an arc is an exact
/// spline of degree 2. A spline stays as exact as the edge of the body or the line on its face that throws it; see
/// [`silhouette`](crate::silhouette).
///
/// `topology` is that of the body. Refused for a surface body, for light along the plane, and for light from a point that
/// is not wholly on one side of the body, seen across the plane: a part of the shadow would never end.
pub fn shadow(shapes: &Shapes, body: &Body, topology: &Topology, look: Look, place: &Frame) -> Result<Vec<Area>> {
    if !body.solid {
        return Err(Error::refused("only a solid has an outline, and this body is open"));
    }
    let look = look.checked()?;
    let screen = Screen::new(look, place)?;
    if body.mesh.triangles.is_empty() {
        return Ok(Vec::new());
    }
    if !body.mesh.points.iter().all(|&p| screen.is_before(p)) {
        return Err(Error::refused("the light does not stand above the whole body, so that its shadow has no end"));
    }
    let front = Front::new(shapes, body, topology, look)?;
    let mut borders = Vec::new();
    for round in front.rounds()? {
        let mut border = Vec::new();
        for run in round {
            let surface = front.net.number(run.face);
            for curve in front.curves(&run)? {
                border.extend(screen.thrown(&curve).into_iter().map(|piece| (surface, piece)));
            }
        }
        if !border.is_empty() {
            borders.push(border);
        }
    }
    if borders.is_empty() { Ok(Vec::new()) } else { area2d::join(&borders) }
}
