// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids hollowed out.

use crate::checks::known;
use crate::walls::{Moved, check, moved, name, plugs, rounded};
use body::measure::Tree;
use body::{Body, Mesh, Shapes, Topology, cut};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};

/// The walls that a shell leaves of a solid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shell<'a> {
    /// The numbers of the faces that are taken away. Without any the solid gets a closed cavity.
    pub open: &'a [u32],
    /// How far the walls reach into the solid, in millimetres.
    pub inside: f64,
    /// How far they reach out of it. The thickness is the sum of both.
    pub outside: f64,
    /// Faces that get a wall of their own.
    pub others: &'a [OwnWall],
    /// What the skins look like where walls meet at an angle.
    pub corners: Corners,
}

/// The wall behind one face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnWall {
    /// The number of the face in the topology of the solid.
    pub face: u32,
    /// How far it reaches into the solid, in millimetres.
    pub inside: f64,
    /// How far it reaches out of it.
    pub outside: f64,
}

/// How a skin goes around an edge of the solid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corners {
    /// The two sides go on until they cross. So a wall is thicker than asked along such an edge, never thinner.
    #[default]
    Sharp,
    /// The skin stays as far from the edge as from the faces. Outside of an outer edge it is a piece of a cylinder, ring or
    /// spline surface with the wall as its radius, and at an outer corner a piece of a ball. Inside, an inward edge gets the
    /// same. Edges around which the skin does not have to go stay sharp: outer ones inside, inward ones outside, and the
    /// edges of an opening.
    Round,
}

/// Hollows a solid out. The faces in `open` are taken away; the others become walls that reach `inside` into the solid
/// and `outside` out of it. Openings lie where the faces were, also when walls reach outwards.
///
/// The skins are the surfaces parallel to the faces: exact for planes, cylinders, cones, spheres and rings, and within
/// 0.000001 mm for spline surfaces. Faces that go on into each other smoothly do so on both skins.
///
/// An opening that meets the walls at an angle cuts them in its own surface. A flat one that goes on into them
/// smoothly, as the top of a box with rounded edges, cuts them square to themselves.
///
/// A rounding that is not larger than the wall behind it vanishes: the faces beside it go on until they cross, and the
/// skin gets a sharp edge there. Bevels, small flats and thin ribs vanish in the same way, and a corner of four or more
/// faces that no longer share a place there falls apart into corners of three with edges between them.
///
/// With `Corners::Round` the skin goes around edges and corners instead, at the distance of the wall.
///
/// At the end the distance between the skins is measured; a wall that is thinner than asked is an error. Refused: walls
/// that leave no room inside. Missing: walls outside that run into each other, walls of different thickness on faces that
/// go on into each other or beside a round edge, openings that are not flat and end at an inward edge, and faces that
/// split others on their way or are pinched off. The error names the faces.
pub fn shell(shapes: &mut Shapes, body: &Body, topology: &Topology, step: &Shell) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    let mut walls = walls(body, topology, step)?;
    let plugs = plugs(shapes, body, topology, &walls)?;
    let asked: Vec<f64> = walls.iter().map(|wall| wall.map_or(0.0, |[inside, outside]| inside + outside)).collect();
    for plug in &plugs {
        walls[plug.face] = Some([plug.inside, plug.outside]);
    }
    let through = through(shapes, body, topology, step.open)?;
    let side =
        |open: f64, out: fn([f64; 2]) -> f64| -> Vec<f64> { walls.iter().map(|wall| wall.map_or(open, out)).collect() };
    let open: Vec<bool> = walls.iter().map(Option::is_none).collect();
    let [outside, inside] = [side(0.0, |[_, outside]| outside), side(through, |[inside, _]| 0.0 - inside)];
    let mut skin = |out: &[f64]| match step.corners {
        Corners::Sharp => moved(shapes, body, topology, out),
        Corners::Round => rounded(shapes, body, topology, out, &open),
    };
    let [outer, inner] = [skin(&outside)?, skin(&inside)?];
    check(shapes, [&outer, &inner], &asked, &|face| name(shapes, topology, face))?;
    let Moved { body: inner, .. } = &inner;
    let tools: Vec<&Body> = std::iter::once(inner).chain(plugs.iter().map(|plug| &plug.body)).collect();
    let result = cut(shapes, &outer.body, &tools)?;
    if result.mesh.triangles.is_empty() {
        return Err(Error::broken("a shell without walls"));
    }
    Ok(result)
}

/// How far the cavity has to reach out through the openings: not at all when all of them are flat.
///
/// Refuses openings through which it would reach into what stays: a face that stands on an opening as the ground around
/// a pin stands on its side, and another part of the solid that is nearer than that.
fn through(shapes: &Shapes, body: &Body, topology: &Topology, open: &[u32]) -> Result<f64> {
    let surface = |face: u32| &shapes.surfaces[topology.faces[face as usize].surface as usize];
    let normal = |face: u32, place: Vec3| {
        let foot = surface(face).nearest(place);
        let normal = surface(face).normal(foot.u, foot.v)?;
        Some(if topology.faces[face as usize].reversed { -normal } else { normal })
    };
    let mut result = 0.0;
    for &number in open.iter().filter(|face| !matches!(surface(**face), Surface::Plane { .. })) {
        result = THROUGH;
        let face = &topology.faces[number as usize];
        let lacks = |why: &str| {
            let name = name(shapes, topology, number as usize);
            Error::missing(&format!("an opening at {name}, which is not flat and {why}"), "feature")
        };
        let mut beside = vec![number];
        for &(edge, back) in face.loops.iter().flat_map(|border| &border.edges) {
            let edge = &topology.edges[edge as usize];
            let Some(&other) = edge.faces.iter().find(|other| **other != number) else { continue };
            beside.push(other);
            if open.contains(&other) {
                continue;
            }
            for part in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let t = edge.curve.start + (edge.curve.end - edge.curve.start) * part;
                let [place, way, _] = edge.curve.curve.derivatives(t);
                let (Some(own), Some(others)) = (normal(number, place), normal(other, place)) else { continue };
                // The face walks its border with itself on the left. An edge can run against its curve
                let against = edge.curve.end < edge.curve.start;
                if own.cross(others).dot(if back != against { -way } else { way }) < 0.0 {
                    return Err(lacks(&format!("meets {} at an inward edge", name(shapes, topology, other as usize))));
                }
            }
        }
        let rest = topology.faces.iter().enumerate().filter(|(other, _)| !beside.contains(&(*other as u32)));
        for (other, rest) in rest {
            let gap = facets(body, &face.triangles)?.gap(&facets(body, &rest.triangles)?);
            if gap.distance < THROUGH + 2.0 * DISTANCE && gap.distance > 0.0 {
                let other = name(shapes, topology, other);
                return Err(lacks(&format!("lies only {} mm beside {other}", gap.distance)));
            }
        }
    }
    Ok(result)
}

/// Some triangles of a body.
fn facets(body: &Body, triangles: &[u32]) -> Result<Tree> {
    let pick = |t: &u32| (body.mesh.triangles[*t as usize], body.mesh.surfaces[*t as usize]);
    let (triangles, surfaces) = triangles.iter().map(pick).unzip();
    Tree::new(&Mesh { points: body.mesh.points.clone(), triangles, surfaces })
}

/// How far the wall behind each face reaches into the solid and out of it; `None` for an open one.
fn walls(body: &Body, topology: &Topology, step: &Shell) -> Result<Vec<Option<[f64; 2]>>> {
    if !body.solid {
        return Err(Error::refused("a shell needs a solid, not a surface body"));
    }
    let count = topology.faces.len();
    let known = |face: u32| {
        let there = (face as usize) < count;
        if there { Ok(face as usize) } else { Err(Error::argument(format!("the solid has no face {face}"))) }
    };
    let thick = |inside: f64, outside: f64| {
        let fine = inside >= 0.0 && outside >= 0.0 && (inside + outside).is_finite();
        if !fine || inside + outside < THIN {
            return Err(Error::refused(format!("{inside} mm inwards and {outside} mm outwards make no wall")));
        }
        Ok([inside, outside])
    };
    let mut walls = vec![Some(thick(step.inside, step.outside)?); count];
    for face in step.open {
        walls[known(*face)?] = None;
    }
    for wall in step.others {
        let own = thick(wall.inside, wall.outside)?;
        match &mut walls[known(wall.face)?] {
            Some(wall) => *wall = own,
            None => return Err(Error::argument(format!("face {} is open and has no wall", wall.face))),
        }
    }
    if walls.iter().all(Option::is_none) {
        return Err(Error::refused("a shell needs a face that is not open"));
    }
    Ok(walls)
}

/// The thinnest wall, in millimetres. `measure` counts faces closer than a millionth as one; from here on the digits of
/// the surfaces are fine enough to tell the two sides of a wall apart.
const THIN: f64 = 1e-3;

/// How far the cavity reaches out through openings that are not flat, in millimetres. If it ended in the surface of the
/// opening, its facets there would lie up to 0.004 mm beside those of the solid and leave a skin.
const THROUGH: f64 = 0.01;
