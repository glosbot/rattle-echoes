// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Openings that go on into the walls without an edge.
//!
//! Where an open face meets the walls at an angle, the inner solid simply ends in the plane of the opening. Where it
//! touches them smoothly, as the flat top of a box whose edges are rounded, there is no angle that would say where a
//! wall ends. The wall then ends square to itself, along the normals at the border of the opening: the inner solid goes
//! one wall inwards there, too, and a plug as wide as the opening joins it with the outside.

use super::edge::touch;
use super::face::faces;
use super::{Moved, SAME, missing, moved, name};
use crate::{Extrude, extrude};
use body::measure::Tree;
use body::{Body, Shapes, Topology, topology};
use geom::Surface;
use num::{Error, Result};

/// What an opening needs that goes on into walls.
pub(crate) struct Plug {
    /// The face that is open.
    pub face: usize,
    /// How far the walls beside it reach into the solid and out of it. The open face moves with them.
    pub inside: f64,
    pub outside: f64,
    /// What is cut out of the opening then.
    pub body: Body,
}

/// The walls beside an open face: into the solid and out of it, for each old face. `None` for an open one.
pub(crate) type Wall = Option<[f64; 2]>;

/// The plugs for all open faces that go on into a wall.
pub(crate) fn plugs(shapes: &mut Shapes, body: &Body, topology: &Topology, walls: &[Wall]) -> Result<Vec<Plug>> {
    let mut found: Vec<(usize, [f64; 2])> = Vec::new();
    let mut level: Vec<(usize, u32)> = Vec::new();
    {
        let faces = faces(shapes, body, topology, &vec![0.0; walls.len()], &[])?;
        for (number, edge) in topology.edges.iter().enumerate() {
            let [a, b] = edge.faces[..] else { continue };
            let (open, wall) = match (walls[a as usize], walls[b as usize]) {
                (None, Some(wall)) => (a as usize, wall),
                (Some(wall), None) => (b as usize, wall),
                _ => continue,
            };
            if !touch(edge, [&faces[a as usize], &faces[b as usize]])? {
                continue;
            }
            level.push((open, number as u32));
            match found.iter().find(|(known, _)| *known == open) {
                Some((_, known)) if known.iter().zip(&wall).any(|(a, b)| (a - b).abs() > SAME) => {
                    let name = name(shapes, topology, open);
                    return Err(missing(&format!(
                        "an opening at {name}, which goes on into walls of different thickness"
                    )));
                }
                Some(_) => {}
                None => found.push((open, wall)),
            }
        }
    }
    let mut plugs = Vec::with_capacity(found.len());
    for (face, [inside, outside]) in found {
        let smooth: Vec<u32> = level.iter().filter(|(open, _)| *open == face).map(|(_, edge)| *edge).collect();
        let body = plug(shapes, topology, walls, face, [inside, outside], &smooth)?;
        plugs.push(Plug { face, inside, outside, body });
    }
    Ok(plugs)
}

/// The plug for one opening. Its sides stand upright at the edges in `smooth` and one wall further in at the others.
fn plug(
    shapes: &mut Shapes,
    whole: &Topology,
    walls: &[Wall],
    face: usize,
    [inside, outside]: [f64; 2],
    smooth: &[u32],
) -> Result<Body> {
    let name = name(shapes, whole, face);
    let lacks = |why: &str| missing(&format!("an opening at {name}, which goes on into a wall and {why}"));
    let Surface::Plane { frame } = &shapes.surfaces[whole.faces[face].surface as usize] else {
        return Err(lacks("is not flat"));
    };
    let up = frame.z;
    let edges: Vec<u32> = whole.faces[face].loops.iter().flat_map(|border| &border.edges).map(|side| side.0).collect();
    let mut steps: Vec<(u32, f64)> = Vec::new();
    for &number in &edges {
        if smooth.contains(&number) {
            continue;
        }
        let edge = &whole.edges[number as usize];
        let beside = edge.faces.iter().find(|other| **other as usize != face);
        let beside = *beside.ok_or_else(|| lacks("meets itself"))? as usize;
        let Some([into, out]) = walls[beside] else { return Err(lacks("into another opening")) };
        if out > 0.0 || outside > 0.0 {
            return Err(lacks("meets another at an angle, with walls that reach outwards"));
        }
        let surface = &shapes.surfaces[whole.faces[beside].surface as usize];
        for part in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let place = edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * part);
            let foot = surface.nearest(place);
            if surface.normal(foot.u, foot.v).is_none_or(|normal| normal.dot(up).abs() > UPRIGHT) {
                return Err(lacks("meets another at a slant"));
            }
        }
        steps.push((number, -into));
    }
    let (place, area) = sketch::area_of_face(shapes, whole, face as u32)?;
    let step = Extrude { place, borders: &area.borders, start: -inside, end: outside, taper: [0.0; 2], solid: true };
    let body = extrude(shapes, &step)?;
    if steps.is_empty() {
        return Ok(body);
    }
    // Each side of the plug takes the distance of the edge above it
    let own = topology(shapes, &body)?;
    let tree = Tree::new(&body.mesh)?;
    let sides = Moved::not(&body, &own).faces;
    let mut out: Vec<Option<f64>> = vec![None; own.faces.len()];
    for number in edges {
        let curve = &whole.edges[number as usize].curve;
        let middle = curve.curve.point((curve.start + curve.end) / 2.0) + place.z * ((outside - inside) / 2.0);
        let side = sides[tree.nearest(middle).triangle as usize] as usize;
        let step = steps.iter().find(|(edge, _)| *edge == number).map_or(0.0, |(_, step)| *step);
        if out[side].is_some_and(|known| known != step) {
            return Err(lacks("meets another in the same line"));
        }
        out[side] = Some(step);
    }
    let out: Vec<f64> = out.into_iter().map(|out| out.unwrap_or(0.0)).collect();
    let moved = moved(shapes, &body, &own, &out);
    moved
        .map(|moved| moved.body)
        .map_err(|error| Error { text: format!("the opening at {name}: {}", error.text), ..error })
}

/// The cosine up to which a face stands square to another; rounding, no more.
const UPRIGHT: f64 = 1e-9;
