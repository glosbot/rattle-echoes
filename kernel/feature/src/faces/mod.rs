// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Changing the faces of a finished body: push them, move them, replace them, take them away.
//!
//! A face gets another surface, or goes. Its neighbours stay on their own surfaces and are extended or cut to where they
//! meet it, or each other. So nothing has to be known about how the body was made.
//!
//! - `parts` holds the body as faces, edges and corners; `curves` finds where extended surfaces meet.
//! - `tweak` keeps every neighbour and moves the corners and edges. `gap` closes the hole that faces leave, `strips` does
//!   it for roundings and bevels. `rounds` takes roundings beside a moved face away and makes them again, `whole` lets a
//!   face go through other parts of the body.
//! - `ways` tries these in turn.
//! - `check` refuses what crosses itself or is turned inside out, so a change that does not fit ends in an error.

mod check;
mod crumbs;
pub(crate) mod curves;
pub(crate) mod gap;
pub(crate) mod parts;
mod rounds;
mod strips;
pub(crate) mod surface;
pub(crate) mod tweak;
mod ways;
mod whole;

use crate::checks::known;
use body::{Body, Mesh, Shapes, Topology};
use geom::Surface;
use num::{Error, Fault, Matrix, Result, Vec3};
use parts::{Parts, middle_of};
use std::collections::{BTreeMap, BTreeSet};
use tweak::{Change, Changes, Way};
use ways::{change, closed};

/// What takes the place of a face.
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    /// A whole surface: a plane, a cylinder and so on, or that of another face from `Shapes::surfaces`.
    Surface(&'a Surface),
    /// A surface body. It has to reach across everything that the neighbours of the face enclose.
    Sheet(&'a Body),
}

/// Pushes or pulls faces: each goes out of the body by its distance in millimetres, or into it when that is negative, and
/// its neighbours follow on their own surfaces. All go at the same time.
///
/// - A flat face moves along its normal, a round one gets another radius: a hole becomes narrower when its wall goes out
///   of the material. A cone keeps its angle. A free face becomes a spline surface that is right to 0.00002 mm.
/// - Roundings beside a face are made again beside its new place, with the same radius. A rounding that is named itself
///   gets the radius that its surface has at the distance, and stays smooth beside its neighbours, as `round_face` does.
/// - A flat face that reaches other parts of the body goes through them: outwards it is joined to them, inwards it cuts
///   them. So does a hole that grows across the border of its face.
///
/// Refused, with the face and the place: neighbours that do not meet any more, a radius of nothing, a body that would
/// cross itself or be turned inside out.
pub fn offset_face(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[(u32, f64)]) -> Result<Body> {
    if faces.iter().any(|(_, by)| by.is_nan() || by.abs() >= 1e9) {
        return Err(Error::argument("a distance is not a number below 1e9 mm"));
    }
    let names: Vec<u32> = faces.iter().map(|(face, _)| *face).collect();
    let (mut parts, own) = begin(shapes, body, topology, &names)?;
    let mut distances: BTreeMap<usize, f64> =
        faces.iter().filter(|(_, by)| *by != 0.0).map(|(face, by)| (*face as usize, *by)).collect();
    parts.room = parts.room.wider(distances.values().fold(0.0, |most, by| by.abs().max(most)));
    // A rounding goes with its neighbours, or gets another radius between them
    let alone = |face: &usize| {
        rounds::is_rounding(&parts, *face)
            && rounds::smooth(&parts, *face).iter().any(|other| distances.get(other) != distances.get(face))
    };
    let rounded: BTreeSet<usize> =
        own.iter().copied().filter(|face| distances.contains_key(face) && alone(face)).collect();
    let mut radii = BTreeMap::new();
    for face in &rounded {
        let part = parts.face(*face)?;
        let by = if part.flipped { -distances[face] } else { distances[face] };
        radii.insert(*face, rounds::radius(&part.surface).unwrap_or(0.0) + by);
    }
    distances.retain(|face, _| !rounded.contains(face));
    let changes = pushed(&parts, topology, &distances).map_err(told(topology, &own))?;
    change(shapes, body, &parts, &changes, &radii).map_err(told(topology, &own))
}

/// The surfaces of faces that go out of the body by these distances.
fn pushed(parts: &Parts, topology: &Topology, distances: &BTreeMap<usize, f64>) -> Result<Changes> {
    let mut changes = Changes::new();
    for (face, by) in distances.iter().filter(|(_, by)| **by != 0.0) {
        let part = parts.face(*face)?;
        let near = part.loops.first().and_then(|border| border.first()).map(|side| middle_of(parts, *side));
        let surface = surface::beside(*face, part, near.unwrap_or(topology.faces[*face].centre), *by)?;
        changes.insert(*face, Change { surface, way: Way::Out(*by), turned: false });
    }
    Ok(changes)
}

/// Gives round faces another radius in millimetres: the wall of a hole or of a pin, a ball, the tube of a ring, or
/// roundings. A rounding stays smooth beside its neighbours, and all that go on from it are made again with it; those that
/// are not named keep their radius. A radius of 0 makes a rounding sharp.
///
/// Refused: a face that is not round, and all that `offset_face` and `fillet` refuse.
pub fn round_face(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32], radius: f64) -> Result<Body> {
    if !(0.0..1e9).contains(&radius) {
        return Err(Error::argument("a radius is a number from 0 on, below 1e9 mm"));
    }
    let (mut parts, own) = begin(shapes, body, topology, faces)?;
    let mut distances = BTreeMap::new();
    let mut radii = BTreeMap::new();
    for face in &own {
        let part = parts.face(*face)?;
        let old = rounds::radius(&part.surface);
        let old = old.ok_or_else(|| Error::refused(format!("face {face} has no radius that could change")))?;
        if rounds::is_rounding(&parts, *face) {
            radii.insert(*face, radius);
        } else {
            distances.insert(*face, if part.flipped { old - radius } else { radius - old });
        }
    }
    parts.room = parts.room.wider(distances.values().fold(0.0, |most, by| by.abs().max(most)));
    let changes = pushed(&parts, topology, &distances).map_err(told(topology, &own))?;
    change(shapes, body, &parts, &changes, &radii).map_err(told(topology, &own))
}

/// Shifts and turns faces together by a matrix in millimetres, and their neighbours follow on their own surfaces. All
/// faces of a hole, a pocket or a boss move it; one face alone tilts or shifts.
///
/// Roundings beside the faces are made again beside their new place. Refused: a matrix that is not a move or a turn, and
/// what `offset_face` refuses.
pub fn move_face(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    faces: &[u32],
    matrix: &Matrix,
) -> Result<Body> {
    let still = matrix.even_scale().is_some_and(|scale| (scale - 1.0).abs() < 1e-9);
    if !still || !crate::checks::near(matrix.origin) {
        return Err(Error::refused("faces can be shifted and turned, but not mirrored, scaled or sheared"));
    }
    let (mut parts, own) = begin(shapes, body, topology, faces)?;
    let far = body.mesh.points.iter().map(|p| (matrix.point(*p) - *p).length()).fold(0.0, f64::max);
    parts.room = parts.room.wider(far);
    if far <= curves::CLOSE {
        return Ok(body.clone());
    }
    let mut changes = Changes::new();
    for face in own.iter().copied() {
        let surface = parts.face(face)?.surface.moved(matrix);
        let surface = surface.ok_or_else(|| Error::broken("a surface does not follow a move"))?;
        changes.insert(face, Change { surface, way: Way::Move(*matrix), turned: false });
    }
    change(shapes, body, &parts, &changes, &BTreeMap::new()).map_err(told(topology, &own))
}

/// Puts another surface into the place of a face, or of several that hang together, and extends or cuts the neighbours to
/// it. On which side the new face looks out of the body follows from its neighbours.
///
/// Refused: a surface that the neighbours do not all meet, a surface body that ends inside of them.
pub fn replace_face(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    faces: &[u32],
    target: Target<'_>,
) -> Result<Body> {
    let (mut parts, mut own) = begin(shapes, body, topology, faces)?;
    let first = own.first().copied().ok_or_else(|| Error::argument("no face is named"))?;
    match target {
        Target::Surface(surface) => {
            let surface = surface.clone().plain();
            let own = &mut own;
            // Neighbours that lie on the surface already become one face with the new one
            let owners = parts.owners();
            let sides =
                own.iter().filter_map(|face| parts.faces[*face].as_ref()).flat_map(|face| face.loops.iter().flatten());
            let beside: Vec<usize> = sides.filter_map(|side| owners.get(&side.back())).map(|owner| owner.0).collect();
            let fits = |face: &usize| parts.face(*face).is_ok_and(|face| face.surface.same(&surface).is_some());
            own.extend(beside.into_iter().filter(fits));
            // The face that looks most in the direction of the surface tells on which side the body lies
            let along = |face: &usize| {
                let centre = topology.faces[*face].centre;
                let foot = surface.nearest(centre);
                let normals = parts.outwards(*face, centre).zip(surface.normal(foot.u, foot.v));
                normals.map_or(0.0, |(one, two)| one.dot(two).abs())
            };
            let first =
                own.iter().copied().max_by(|a, b| along(a).total_cmp(&along(b)).then(b.cmp(a))).unwrap_or(first);
            let change = onto(&mut parts, first, topology.faces[first].centre, surface);
            let change = change.map_err(told(topology, own))?;
            replaced(shapes, body, &parts, own, first, change).map_err(told(topology, own))
        }
        Target::Sheet(sheet) => {
            if sheet.solid || sheet.mesh.triangles.is_empty() {
                return Err(Error::argument("a surface body is needed, not a solid"));
            }
            behind(shapes, body, &mut parts, &own, first, sheet).map_err(told(topology, &own))
        }
    }
}

/// The change that puts a surface into the place of a face. Its normal is on the side of the old one where they are next
/// to each other.
fn onto(parts: &mut Parts, face: usize, centre: Vec3, surface: Surface) -> Result<Change> {
    let foot = surface.nearest(centre);
    parts.room = parts.room.wider(foot.distance);
    let (old, new) = (parts.outwards(face, centre), surface.normal(foot.u, foot.v));
    let (Some(old), Some(new)) = (old, new) else {
        return Err(Error::refused(format!("face {face}: the new surface has no normal beside it")));
    };
    let flipped = old.dot(new) < 0.0;
    Ok(Change { surface, way: Way::Onto, turned: flipped != parts.face(face)?.flipped })
}

fn replaced(
    shapes: &mut Shapes,
    body: &Body,
    parts: &Parts,
    own: &BTreeSet<usize>,
    first: usize,
    new: Change,
) -> Result<Body> {
    if own.len() == 1 {
        return change(shapes, body, parts, &Changes::from([(first, new)]), &BTreeMap::new());
    }
    if gap::groups(parts, own).len() > 1 {
        return Err(Error::refused("the faces to be replaced do not hang together"));
    }
    let mut parts = parts.clone();
    let face = parts.face_mut(first)?;
    face.surface = new.surface;
    face.flipped ^= new.turned;
    whole::capped(shapes, &parts, own, first)
}

/// Replaces faces by a surface body: the neighbours go on to a plane behind it, and it cuts off what is too much.
fn behind(
    shapes: &mut Shapes,
    body: &Body,
    parts: &mut Parts,
    own: &BTreeSet<usize>,
    first: usize,
    sheet: &Body,
) -> Result<Body> {
    let Surface::Plane { frame } = parts.face(first)?.surface.clone() else {
        return Err(Error::missing("a round face replaced by a surface body", "feature"));
    };
    let out = if parts.face(first)?.flipped { -frame.z } else { frame.z };
    let high = sheet.mesh.points.iter().map(|p| (*p - frame.origin).dot(out)).fold(0.0, f64::max);
    let size = body.mesh.points.iter().map(|p| (*p - frame.origin).length()).fold(1.0, f64::max);
    let by = high + 0.05 * size;
    parts.room = parts.room.wider(by);
    let plane = Surface::Plane { frame: geom::Frame { origin: frame.origin + out * by, ..frame } };
    let mut table = shapes.clone();
    let new = Change { surface: plane.clone(), way: Way::Out(by), turned: false };
    let long = replaced(&mut table, body, parts, own, first, new)?;
    let number = table.number(plane);
    let halves = body::split(&table, &long, sheet)?;
    let on_plane = |part: &Body| part.mesh.surfaces.contains(&number);
    // The half behind the sheet has nothing of the plane
    let [one, two] = &halves;
    if one.mesh.triangles.is_empty() || two.mesh.triangles.is_empty() || on_plane(one) == on_plane(two) {
        return Err(Error::refused(format!("the surface body does not reach across all neighbours of face {first}")));
    }
    let kept = if on_plane(one) { two } else { one };
    *shapes = table;
    Ok(kept.clone())
}

/// Takes faces away and closes the gap by extending their neighbours: holes, pockets, bosses, letters, roundings, bevels, and
/// hollows inside of the body. All faces that belong to such a shape have to be named.
///
/// When neighbours can close a gap in several ways, the one counts that changes the volume least. Without the flat floor of
/// a recess alone its walls go on through the body. Refused, with the face and the place: a gap whose neighbours do not
/// meet, as the top of a block alone between its walls.
pub fn delete_face(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    let (parts, own) = begin(shapes, body, topology, faces)?;
    if own.len() == topology.faces.len() {
        return Err(Error::refused("nothing would be left of the body without all of its faces"));
    }
    let made = closed(shapes, &parts, &own).or_else(|error| match own.first() {
        Some(face) if own.len() == 1 => whole::through(shapes, body, &parts, *face).map_err(|_| error),
        _ => Err(error),
    });
    made.map_err(told(topology, &own))
}

/// Takes faces away and leaves the body open there: a surface body of all other faces. They keep their triangles, so faces
/// that were beside each other still are. A surface body can lose faces in the same way.
///
/// Refused: all faces of a body.
pub fn open_face(body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    let gone: BTreeSet<u32> = named(topology, faces)?.into_iter().map(|face| face as u32).collect();
    let mut kept = vec![true; body.mesh.triangles.len()];
    for face in &gone {
        for t in &topology.faces[*face as usize].triangles {
            let own = kept.get_mut(*t as usize);
            *own.ok_or_else(|| Error::argument("the topology belongs to another body"))? = false;
        }
    }
    let mut mesh = Mesh::default();
    let mut numbers = BTreeMap::new();
    let all = body.mesh.triangles.iter().zip(&body.mesh.surfaces).zip(kept);
    for ((corners, surface), _) in all.filter(|(_, kept)| *kept) {
        let corners = corners.map(|old| {
            *numbers.entry(old).or_insert_with(|| {
                mesh.points.push(body.mesh.points[old as usize]);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(corners);
        mesh.surfaces.push(*surface);
    }
    if mesh.triangles.is_empty() {
        return Err(Error::refused("nothing would be left of the body without all of its faces"));
    }
    Ok(Body { mesh, solid: false })
}

/// Puts the first of the named faces and its place before a refusal that names none.
fn told(topology: &Topology, own: &BTreeSet<usize>) -> impl FnOnce(Error) -> Error {
    let place = own.first().map(|face| (*face, parts::place(topology.faces[*face].centre)));
    move |mut error| {
        if let Some((face, place)) = place.filter(|_| error.fault == Fault::Refused) {
            let known = error.text.contains(" near ") && error.text.contains("face");
            if !known {
                let name = format!("face {face}: ");
                error.text =
                    format!("face {face} near {place}: {}", error.text.strip_prefix(&name).unwrap_or(&error.text));
            }
        }
        error
    }
}

/// The numbers of faces, each once.
fn named(topology: &Topology, faces: &[u32]) -> Result<BTreeSet<usize>> {
    let own: BTreeSet<usize> = faces.iter().map(|face| *face as usize).collect();
    if own.is_empty() {
        return Err(Error::argument("no face is named"));
    }
    match own.iter().find(|face| **face >= topology.faces.len()) {
        Some(face) => Err(Error::argument(format!("the body has no face {face}"))),
        None => Ok(own),
    }
}

/// The body in parts and the named faces, each once.
fn begin(shapes: &Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<(Parts, BTreeSet<usize>)> {
    if !body.solid {
        return Err(Error::missing("changing the faces of a surface body", "feature"));
    }
    known(shapes, Some(body), Some(topology))?;
    let own = named(topology, faces)?;
    Ok((Parts::new(shapes, body, topology)?, own))
}
