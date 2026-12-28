// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies: faces beside the faces of a body, and solids between two of them.

use crate::walls::{Moved, ahead, alone, check, grow, moved, name, thick};
use body::{Body, Mesh, Shapes, Topology, topology};
use geom::Surface;
use num::{Error, Result};

/// Some faces of a body as a surface body, shifted outwards by a distance and joined where they meet; below 0 they go
/// into the body. 0 copies them.
///
/// Each face gets the surface parallel to its own: exact for planes, cylinders, cones, spheres and rings, and within
/// 0.000001 mm for spline surfaces. Where two of the faces meet at an angle, the new ones go on until they cross. The
/// free border goes along the normals of its face.
///
/// A rounding whose radius is no larger than the distance vanishes when it moves towards its centre, and the faces
/// beside it cross. Missing, each with an error that names the face: any other face that vanishes, faces that run into
/// each other, corners of four and more faces that fall apart, and a border that comes to a sharp edge at a slant.
pub fn offset(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32], distance: f64) -> Result<Body> {
    if !distance.is_finite() {
        return Err(Error::refused(format!("faces cannot move by {distance} mm")));
    }
    let sheet = part(body, topology, faces)?;
    if distance == 0.0 {
        return Ok(sheet);
    }
    let own = body::topology(shapes, &sheet)?;
    let result = apart(shapes, &sheet, &own, [0.0, distance])?;
    Ok(result.body)
}

/// Makes a solid from a surface body: `thickness` to the side of its normals, to the other one when it is negative, or
/// `thickness` to each side when `symmetric` is set. Faces of a solid are copied with `offset` before.
///
/// Its two skins are what `offset` makes, with the same limits. The rims along the free border stand square to the
/// surface body.
pub fn thicken(shapes: &mut Shapes, sheet: &Body, thickness: f64, symmetric: bool) -> Result<Body> {
    if sheet.solid {
        return Err(Error::refused("a solid is thick already; copy its faces with `offset` before"));
    }
    if !thickness.is_finite() || thickness.abs() < THIN {
        return Err(Error::refused(format!("a surface body does not become a solid {thickness} mm thick")));
    }
    let own = topology(shapes, sheet)?;
    let sides = if symmetric { [-thickness.abs(), thickness.abs()] } else { [thickness.min(0.0), thickness.max(0.0)] };
    apart(shapes, sheet, &own, sides)?;
    thick(shapes, sheet, &own, sides)
}

/// How a surface body goes on beyond its border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beyond {
    /// Every face on its own surface: a cylinder goes on around its axis, a spline as `geom::SplineSurface::longer`
    /// says.
    #[default]
    Surface,
    /// Straight on, in the direction in which the face ends: a new face touches the old one smoothly.
    Straight,
}

/// Lets a surface body go on beyond some of its free edges by a distance, in millimetres. It is measured on the new
/// part and square to the edge.
///
/// On its own surface a face becomes larger. The other edges that end at a chosen one go on as well: lines, circles and
/// ellipses as themselves, other curves without turning on the surface. Two chosen edges beside each other go on until
/// they meet, so a rectangle stays one.
///
/// Straight on, every chosen edge gets a new face, square to it at both ends; on a flat face both ways are the same.
/// Two chosen edges with a common corner have to go the same way there.
///
/// Refused: an edge between two faces. Missing, each with an error that names the face: a border that runs into itself,
/// because it goes beyond the centre of a bend or all the way round, borders that no longer close, and a spline surface
/// that cannot go on. Missing, with the place: faces that go on until they run into others.
pub fn extend(
    shapes: &mut Shapes,
    sheet: &Body,
    topology: &Topology,
    edges: &[u32],
    distance: f64,
    beyond: Beyond,
) -> Result<Body> {
    if sheet.solid {
        return Err(Error::refused("a solid has no border at which it could go on"));
    }
    if !(distance.is_finite() && distance >= THIN) {
        return Err(Error::refused(format!("a surface body cannot go on by {distance} mm")));
    }
    if edges.is_empty() {
        return Err(Error::argument("without an edge nothing goes on"));
    }
    let is_flat = |edge: &u32| {
        let faces = topology.edges.get(*edge as usize).map_or(&[][..], |edge| &edge.faces);
        let surface = |face: &u32| &shapes.surfaces[topology.faces[*face as usize].surface as usize];
        faces.iter().all(|face| matches!(surface(face), Surface::Plane { .. }))
    };
    let grows = beyond == Beyond::Surface || edges.iter().all(is_flat);
    let larger = if grows { grow } else { ahead };
    let body = larger(shapes, sheet, topology, edges, distance)?;
    alone(&body)?;
    Ok(body)
}

/// Thicknesses and distances below this, in millimetres, are taken for a mistake.
const THIN: f64 = 1e-3;

/// Moves a surface body to two places, and looks whether they keep their distance. The second one comes back.
fn apart(shapes: &mut Shapes, sheet: &Body, topology: &Topology, sides: [f64; 2]) -> Result<Moved> {
    let count = topology.faces.len();
    let one = moved(shapes, sheet, topology, &vec![sides[0]; count])?;
    let two = moved(shapes, sheet, topology, &vec![sides[1]; count])?;
    let asked = vec![(sides[1] - sides[0]).abs(); count];
    check(shapes, [&one, &two], &asked, &|face| name(shapes, topology, face))?;
    Ok(two)
}

/// Some faces of a body.
fn part(body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    let mut chosen = vec![false; topology.faces.len()];
    for face in faces {
        let slot = chosen.get_mut(*face as usize);
        *slot.ok_or_else(|| Error::argument(format!("the body has no face {face}")))? = true;
    }
    if faces.is_empty() {
        return Err(Error::argument("a surface body needs a face"));
    }
    let mut triangles: Vec<u32> = Vec::new();
    for (face, _) in topology.faces.iter().zip(&chosen).filter(|(_, chosen)| **chosen) {
        triangles.extend(&face.triangles);
    }
    triangles.sort_unstable();
    let mut mesh = Mesh::default();
    let mut numbers = vec![None; body.mesh.points.len()];
    for triangle in triangles {
        let corners = body.mesh.triangles[triangle as usize].map(|corner| {
            *numbers[corner as usize].get_or_insert_with(|| {
                mesh.points.push(body.mesh.points[corner as usize]);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(corners);
        mesh.surfaces.push(body.mesh.surfaces[triangle as usize]);
    }
    Ok(Body { mesh, solid: false })
}
