// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A relief whose flat side has become a piece of the face it stands on: both skins are sewn along its rim.
//!
//! A join would have to find that rim anew, where the face and all walls of the relief end in each other, and would leave
//! narrow slivers between their facets. Here the edges are known already: the side that touches goes, and its rim
//! becomes a border of the face.

use super::image::{copied_edges, copied_face};
use crate::sweep::crossing::meets_itself;
use body::exact::{Loop, Side};
use body::{Body, Face, Shapes, Topology, faces, topology};
use geom::Surface;
use num::Result;

/// A side of the relief lies on the face when none of its points is further off than this, in millimetres.
const ON: f64 = 1e-4;

/// The body with a relief that stands on one of its faces (`sunk`: hangs below it and is taken away). `parts` are the
/// faces of the body.
///
/// `None` when the two do not meet in just that rim, as when the relief also runs into another part of the body: then a
/// join has to find out what is left of them.
pub(super) fn grafted(
    shapes: &mut Shapes,
    parts: &Topology,
    face: u32,
    tool: &Body,
    sunk: bool,
) -> Result<Option<Body>> {
    let ground = shapes.surfaces[parts.faces[face as usize].surface as usize].clone();
    let relief = topology(shapes, tool)?;
    let (feet, walls): (Vec<&Face>, Vec<&Face>) = relief.faces.iter().partition(|side| lies_on(&ground, tool, side));
    if feet.is_empty() {
        return Ok(None);
    }
    let mut whole = copied_edges(parts);
    let more = copied_edges(&relief);
    let (corners, edges) = (whole.corners.len() as u32, whole.edges.len() as u32);
    whole.corners.extend(more.corners);
    whole.edges.extend(more.edges.into_iter().map(|mut edge| {
        edge.start += corners;
        edge.end += corners;
        edge
    }));
    for old in &parts.faces {
        let surface = shapes.surfaces[old.surface as usize].clone();
        whole.faces.push(copied_face(old, surface, old.reversed, false));
    }
    // What is taken away shows its skin from the other side, and its borders run the other way
    let copy = |side: &Face| {
        let surface = shapes.surfaces[side.surface as usize].clone();
        let mut copy = copied_face(side, surface, side.reversed != sunk, sunk);
        for border in &mut copy.loops {
            if let Loop::Edges(sides) = border {
                sides.iter_mut().for_each(|side| *side = Side { edge: side.edge + edges, ..*side });
            }
        }
        copy
    };
    for foot in feet {
        // Seen from outside of the body this way around leaves the foot on the right: it is a hole of the face
        whole.faces[face as usize].loops.extend(copy(foot).loops);
    }
    whole.faces.extend(walls.into_iter().map(copy));
    whole.solid = true;
    // Refused where the two run into each other so that no triangles are found, and the join says more about that
    let Ok(new) = faces::body(shapes, &whole) else { return Ok(None) };
    Ok(meets_itself(shapes, &new).is_none().then_some(new))
}

fn lies_on(ground: &Surface, tool: &Body, side: &Face) -> bool {
    let mut points = side.triangles.iter().flat_map(|t| tool.mesh.triangles[*t as usize]);
    points.all(|i| ground.nearest(tool.mesh.points[i as usize]).distance.abs() <= ON)
}
