// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies: faces beside the faces of a body, and solids between two of them.

use crate::checks::known;
use crate::walls::{Moved, Reach, Thick, ahead, alone, grow, keep, moved, name, part_name, sound, thick};
use body::{Body, Edge, Mesh, Shapes, Topology, topology};
use geom::Surface;
use num::{Error, Result};

/// Some faces of a body as a surface body, shifted outwards by a distance and joined where they meet; below 0 they go
/// into the body. 0 copies them.
///
/// Each face gets the surface parallel to its own: exact for planes, cylinders, cones, spheres and rings, and within
/// 0.000001 mm for spline surfaces. Where two of the faces meet at an angle, the new ones go on until they cross. The
/// free border goes along the normals of its face.
///
/// Where two free borders come to a sharp edge at different slants, they end at different places of the new edge. Each
/// face keeps its own border; the piece of the edge between the two places is a free border of the longer face. A corner in
/// the tip of a cone goes to the tip of the parallel cone.
///
/// A rounding whose radius is no larger than the distance vanishes when it moves towards its centre, and the faces
/// beside it cross; bevels vanish in the same way, and inner corners of four faces fall apart into corners of three.
/// Missing, each with an error that names the face: faces that run into each other, and corners of four and more faces at
/// the free border that fall apart.
pub fn offset(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32], distance: f64) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    if !distance.is_finite() {
        return Err(Error::refused(format!("faces cannot move by {distance} mm")));
    }
    let sheet = part(shapes, body, topology, faces)?;
    if distance == 0.0 {
        return Ok(sheet);
    }
    let own = body::topology(shapes, &sheet)?;
    Ok(apart(shapes, &sheet, &own, distance)?.body)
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
    if !(THIN..1e9).contains(&thickness.abs()) {
        return Err(Error::refused(format!("a surface body does not become a solid {thickness} mm thick")));
    }
    let own = topology(shapes, sheet)?;
    let sides = if symmetric { [-thickness.abs(), thickness.abs()] } else { [thickness.min(0.0), thickness.max(0.0)] };
    let Thick { solid, names } = thick(shapes, sheet, &own, sides)?;
    sound(&solid, &|part| part_name(shapes, &own, names[part]))?;
    Ok(solid.body)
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
    known(shapes, Some(sheet), Some(topology))?;
    if !(distance.is_finite() && distance >= THIN) {
        return Err(Error::refused(format!("a surface body cannot go on by {distance} mm")));
    }
    go_on(shapes, sheet, topology, edges, Reach::Far(distance), beyond)
}

/// As `extend`, but every place of the chosen edges goes on until it comes to the surface `to`, in which the new border
/// then lies exactly. The surface counts as far as it goes: a plane, a cylinder and a cone never end. Where a way meets
/// it more than once, the first time counts.
///
/// Each place goes square to the edge and does not turn on the surface of its face, and the edges beside the chosen ones
/// go on as with `extend` until they arrive as well.
///
/// Refused when a place never arrives, naming it, and when the edge touches the surface already. Missing, besides what
/// `extend` lists: two chosen edges of one face with a common corner, as their new borders would lie in one line.
pub fn extend_to(
    shapes: &mut Shapes,
    sheet: &Body,
    topology: &Topology,
    edges: &[u32],
    to: &Surface,
    beyond: Beyond,
) -> Result<Body> {
    go_on(shapes, sheet, topology, edges, Reach::To(to), beyond)
}

fn go_on(
    shapes: &mut Shapes,
    sheet: &Body,
    topology: &Topology,
    edges: &[u32],
    reach: Reach,
    beyond: Beyond,
) -> Result<Body> {
    known(shapes, Some(sheet), Some(topology))?;
    if sheet.solid {
        return Err(Error::refused("a solid has no border at which it could go on"));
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
    let body = larger(shapes, sheet, topology, edges, reach)?;
    alone(&body)?;
    Ok(body)
}

/// Thicknesses and distances below this, in millimetres, are taken for a mistake.
const THIN: f64 = 1e-3;

/// Moves a surface body, and looks whether its parts keep clear of each other.
fn apart(shapes: &mut Shapes, sheet: &Body, topology: &Topology, distance: f64) -> Result<Moved> {
    let new = moved(shapes, sheet, topology, &vec![distance; topology.faces.len()])?;
    sound(&new, &|face| name(shapes, topology, face))?;
    Ok(new)
}

/// Some faces of a body. Where its other faces are missing now, nobody can compute their common edges any more, so these
/// are stored.
fn part(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    let mut chosen = vec![false; topology.faces.len()];
    for face in faces {
        let slot = chosen.get_mut(*face as usize);
        *slot.ok_or_else(|| Error::argument(format!("the body has no face {face}")))? = true;
    }
    if faces.is_empty() {
        return Err(Error::argument("a surface body needs a face"));
    }
    for (face, _) in topology.faces.iter().zip(&chosen).filter(|(_, chosen)| **chosen) {
        let is_free = |edge: &&Edge| edge.faces.iter().filter(|face| chosen[**face as usize]).count() < 2;
        for border in &face.loops {
            let free = border.edges.iter().map(|side| &topology.edges[side.0 as usize]).filter(is_free);
            keep(shapes, face.surface, &free.map(|edge| &edge.curve).collect::<Vec<_>>());
        }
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
