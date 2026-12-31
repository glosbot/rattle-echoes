// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The solid between two moved copies of a surface body.
//!
//! The copies are its two skins. Along its free border stand rims, square to the surface body: the straight lines between
//! the two places to which each place of the border goes. Two rims share the line between the two places of a corner.

use super::face::{faces, name};
use super::ribbon::{End, Ribbon};
use super::{Exact, Moved, Slant, at, missing, shells, shifted, told};
use body::exact::{self, Loop, Side};
use body::{Body, Shapes, Topology};
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// A solid made from a surface body.
pub(crate) struct Thick {
    /// Its triangles; `Moved::faces` holds for each the number of its face in `names`.
    pub solid: Moved,
    /// Which face of the solid is what. First come the faces of the lower skin, then those of the upper one, then the
    /// rims.
    pub names: Vec<Part>,
}

/// What a face of the solid was made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// A face of the surface body on the lower or on the upper skin.
    Skin { face: usize, upper: bool },
    /// The rim at a free edge of this face.
    Rim { face: usize },
}

impl Part {
    /// The face of the surface body.
    pub fn face(self) -> usize {
        match self {
            Part::Skin { face, .. } | Part::Rim { face } => face,
        }
    }
}

/// The solid between the copies of a surface body moved by `low` and by `high`, the larger one, along its normals.
pub(crate) fn thick(shapes: &mut Shapes, sheet: &Body, topology: &Topology, [low, high]: [f64; 2]) -> Result<Thick> {
    let count = topology.faces.len();
    let below = skin(shapes, sheet, topology, low)?;
    let above = skin(shapes, sheet, topology, high)?;
    let part = |upper: bool| move |face: &usize| Part::Skin { face: *face, upper };
    let mut names: Vec<Part> = below.faces.iter().map(part(false)).chain(above.faces.iter().map(part(true))).collect();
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
        let old = &edge.curve;
        let curve = |edge: u32| &all.edges[edge as usize].curve;
        let point = |skin: &Skin| {
            let corner = edge.corners.map(|ends| all.corners[skin.corners[ends[0] as usize] as usize]);
            corner.ok_or_else(|| {
                missing(&format!("a thick surface whose round border vanishes near {}", at(old.start_point())))
            })
        };
        let ribbon = match skins {
            [Some(lower), Some(upper)] => Ribbon { near: curve(lower), far: End::Curve(curve(upper)) },
            [Some(lower), None] => Ribbon { near: curve(lower), far: End::Point(point(&above)?) },
            [None, Some(upper)] => Ribbon { near: curve(upper), far: End::Point(point(&below)?) },
            [None, None] => {
                let near = at(old.start_point());
                return Err(missing(&format!("a thick surface whose border vanishes on both sides near {near}")));
            }
        };
        let surface = ribbon.surface()?;
        // Seen from outside the face lies on the left of its border. A curve can run from its larger parameter to its
        // smaller one
        let [place, way, _] = old.curve.derivatives((old.start + old.end) / 2.0);
        let look = faces[face as usize].look(place, 0.0, None);
        let look = look.ok_or_else(|| missing(&format!("a thick surface with a tip at {}", at(place))))?;
        let way = if (old.end < old.start) != backwards { -way } else { way };
        let flipped = ribbon.is_flipped(&surface, way.cross(look.normal))?;
        let loops = loops.into_iter().map(Loop::Edges).collect();
        all.faces.push(exact::Face { name: String::new(), color: None, surface, flipped, loops });
        names.push(Part::Rim { face: face as usize });
    }
    all.shells = shells(&all);
    let faces: Vec<usize> = names.iter().map(|part| part.face()).collect();
    let made = body::faces::body(shapes, &all).map_err(|error| told(error, shapes, topology, &faces, &[low, high]))?;
    let faces = owners(shapes, &all, &made)?;
    Ok(Thick { solid: Moved { body: made, faces }, names })
}

/// What to call a part of the solid in an error.
pub(crate) fn part_name(shapes: &Shapes, topology: &Topology, part: Part) -> String {
    let own = name(shapes, topology, part.face());
    match part {
        Part::Skin { .. } => own,
        Part::Rim { .. } => format!("the rim of {own}"),
    }
}

/// A copy of a surface body, moved by one distance.
fn skin(shapes: &Shapes, sheet: &Body, topology: &Topology, out: f64) -> Result<Exact> {
    if out != 0.0 {
        return shifted(shapes, sheet, topology, &vec![out; topology.faces.len()], Slant::Shared);
    }
    let mut body = exact::Body { corners: topology.corners.clone(), ..exact::Body::default() };
    for edge in &topology.edges {
        let [start, end] = edge.corners.unwrap_or_else(|| {
            body.corners.push(edge.curve.start_point());
            [body.corners.len() as u32 - 1; 2]
        });
        body.edges.push(exact::Edge { curve: edge.curve.clone(), start, end });
    }
    for face in &topology.faces {
        let side = |(edge, back): &(u32, bool)| Side { edge: *edge, forward: !back };
        body.faces.push(exact::Face {
            name: String::new(),
            color: None,
            surface: shapes.surfaces[face.surface as usize].clone(),
            flipped: face.reversed,
            loops: face.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect())).collect(),
        });
    }
    Ok(Exact {
        body,
        faces: (0..topology.faces.len()).collect(),
        edges: (0..topology.edges.len() as u32).map(Some).collect(),
        corners: (0..topology.corners.len() as u32).collect(),
    })
}

/// The face of each triangle, by its surface. Of several faces on one surface the first stands for all.
fn owners(shapes: &mut Shapes, all: &exact::Body, made: &Body) -> Result<Vec<u32>> {
    let mut face_of: BTreeMap<u32, u32> = BTreeMap::new();
    for (number, face) in all.faces.iter().enumerate() {
        face_of.entry(shapes.number(face.surface.clone())).or_insert(number as u32);
    }
    let owner = |surface: &u32| face_of.get(surface).copied();
    let faces: Option<Vec<u32>> = made.mesh.surfaces.iter().map(owner).collect();
    faces.ok_or_else(|| Error::broken("a face of a thick surface lies on a surface that none was given"))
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
