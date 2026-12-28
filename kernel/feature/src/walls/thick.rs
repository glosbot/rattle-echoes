// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The solid between two moved copies of a surface body.
//!
//! The copies are its two skins. Along its free border stand rims, square to the surface body: the normals at an edge of
//! the border make the surface of its rim. Two rims share the line between the two places of a corner.

use super::face::faces;
use super::ribbon::Ribbon;
use super::{Exact, at, missing, shells, shifted};
use body::exact::{self, Loop, Side};
use body::{Body, Shapes, Topology};
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The solid between the copies of a surface body moved by `low` and by `high`, the larger one, along its normals.
pub(crate) fn thick(shapes: &mut Shapes, sheet: &Body, topology: &Topology, [low, high]: [f64; 2]) -> Result<Body> {
    let count = topology.faces.len();
    let below = shifted(shapes, sheet, topology, &vec![low; count])?;
    let above = shifted(shapes, sheet, topology, &vec![high; count])?;
    let mut all = exact::Body { solid: true, ..exact::Body::default() };
    let below = add(&mut all, below, true);
    let above = add(&mut all, above, false);
    let faces = faces(shapes, sheet, topology, &vec![0.0; count], &[])?;
    let mut lines: BTreeMap<u32, u32> = BTreeMap::new();
    for (number, edge) in topology.edges.iter().enumerate() {
        let [face] = edge.faces[..] else { continue };
        let sides = topology.faces[face as usize].loops.iter().flat_map(|border| &border.edges);
        let backwards = sides.clone().find(|(side, _)| *side == number as u32).map(|side| side.1);
        let backwards = backwards.ok_or_else(|| Error::broken("a border that its face does not walk"))?;
        let skins = [below.edges[number], above.edges[number]];
        let mut loops: Vec<Vec<Side>> = Vec::new();
        // The rim lies on the other side of the border than the face. Its lower edge it walks as the face does
        let lower = skins[0].map(|edge| Side { edge, forward: !backwards });
        let upper = skins[1].map(|edge| Side { edge, forward: backwards });
        match edge.corners {
            Some(ends) => {
                let [start, end] = if backwards { [ends[1], ends[0]] } else { ends };
                let mut line = |corner: u32| {
                    *lines.entry(corner).or_insert_with(|| {
                        let [start, end] = [&below, &above].map(|skin| skin.corners[corner as usize]);
                        let [from, to] = [start, end].map(|corner| all.corners[corner as usize]);
                        let way = to - from;
                        let direction = way.unit().unwrap_or(Vec3::Z);
                        let curve = Curve::Line { origin: from, direction };
                        let curve = Segment { curve, start: 0.0, end: way.length() };
                        all.edges.push(exact::Edge { curve, start, end });
                        all.edges.len() as u32 - 1
                    })
                };
                let (back, up) = (line(start), line(end));
                let mut sides: Vec<Side> = lower.into_iter().collect();
                sides.push(Side { edge: up, forward: true });
                sides.extend(upper);
                sides.push(Side { edge: back, forward: false });
                loops.push(sides);
            }
            None => loops.extend(lower.into_iter().chain(upper).map(|side| vec![side])),
        }
        let curves: Vec<&Segment> = loops.iter().flatten().map(|side| &all.edges[side.edge as usize].curve).collect();
        let normal = |place: Vec3| {
            let look = faces[face as usize].look(place, 0.0, None);
            look.map(|look| look.normal).ok_or_else(|| missing(&format!("a thick surface with a tip at {}", at(place))))
        };
        let ribbon = Ribbon { edge, way: &normal, low, high };
        let surface = ribbon.surface(&curves)?;
        let flipped = ribbon.is_flipped(&surface, &|place| {
            let way = edge.curve.curve.derivatives(edge.curve.nearest(place))[1];
            // Seen from outside the face lies on the left of its border
            Ok(way.cross(normal(place)?) * if backwards { -1.0 } else { 1.0 })
        })?;
        let loops = loops.into_iter().map(Loop::Edges).collect();
        all.faces.push(exact::Face { name: String::new(), color: None, surface, flipped, loops });
    }
    all.shells = shells(&all);
    body::faces::body(shapes, &all)
}

/// Which numbers a skin has in the whole body.
struct Skin {
    edges: Vec<Option<u32>>,
    corners: Vec<u32>,
}

/// Adds a skin to a body, turned inside out or not.
fn add(all: &mut exact::Body, skin: Exact, turned: bool) -> Skin {
    let (corners, edges) = (all.corners.len() as u32, all.edges.len() as u32);
    all.corners.extend(skin.body.corners);
    let moved = |edge: exact::Edge| exact::Edge { start: edge.start + corners, end: edge.end + corners, ..edge };
    all.edges.extend(skin.body.edges.into_iter().map(moved));
    for mut face in skin.body.faces {
        for border in &mut face.loops {
            match border {
                Loop::Edges(sides) => {
                    for side in &mut *sides {
                        *side = Side { edge: side.edge + edges, forward: side.forward != turned };
                    }
                    if turned {
                        sides.reverse();
                    }
                }
                Loop::Corner(corner) => *corner += corners,
            }
        }
        face.flipped ^= turned;
        all.faces.push(face);
    }
    Skin {
        edges: skin.edges.into_iter().map(|edge| edge.map(|edge| edge + edges)).collect(),
        corners: skin.corners.into_iter().map(|corner| corner + corners).collect(),
    }
}
