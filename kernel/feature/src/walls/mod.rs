// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moves the faces of a body, each by its own distance along its normal, and joins them again. A shell is what lies
//! between two such solids, and `thick` makes a solid from two such surface bodies.
//!
//! 1. Every face gets the surface parallel to its own (`face`), which goes on beyond the border of a spline where the
//!    next step needs it (`base`).
//! 2. Roundings that vanish there leave an edge or a corner between their neighbours (`less`).
//! 3. Every edge gets the curve in which its two moved faces meet (`edge`): where they touch smoothly, the edge moved
//!    along the normal; where they meet at an angle, the line in which the parallel surfaces cross. `rail` walks along
//!    the old edge, `fit` makes an exact curve from places, where there is one.
//! 4. Every corner goes to the place that all its moved faces share (`corner`).
//! 5. `body::faces` makes the triangles.
//!
//! The other faces stay the same ones with the same neighbours. Any other face that has no room left where it goes, or
//! a corner that would fall apart, is refused by name. Faces that run into each other away from their edges are not
//! noticed here; `thin` finds them, because a wall between two such solids is too thin there.

mod base;
mod corner;
mod cross;
mod edge;
mod face;
mod fit;
mod less;
mod plug;
mod rail;
mod ribbon;
mod skin;
mod thick;
mod thin;
mod wider;

use body::exact::{self, Loop, Side};
use body::measure::Tree;
use body::{Body, Shapes, Topology};
use corner::Corner;
pub(crate) use cross::alone;
use edge::{Meeting, smooth};
use face::faces;
pub(crate) use face::name;
use less::{Left, without};
use num::{Error, Result, Vec3};
pub(crate) use plug::plugs;
use rail::Rail;
pub(crate) use thick::thick;
pub(crate) use thin::check;
pub(crate) use wider::{ahead, grow};

/// Places closer together than this, in millimetres, are one.
const SAME: f64 = 1e-6;

/// Below this sine of the angle between them, two faces go on into each other. `geom::crossing` says of the same angle
/// that nobody can tell where surfaces cross.
const SMOOTH: f64 = 1e-3;

/// So many steps along an edge tell how its faces meet.
const LOOKS: usize = 16;

/// How far a surface beside a spline may lie from the true parallel surface, in millimetres.
const GAP: f64 = 1e-6;

/// What this module cannot do yet.
fn missing(what: &str) -> Error {
    crate::checks::missing(what)
}

/// A solid whose faces have moved.
pub(crate) struct Moved {
    pub body: Body,
    /// For each of its triangles the face of the old solid that has moved there.
    pub faces: Vec<u32>,
}

impl Moved {
    /// A solid that stays as it is.
    pub fn not(body: &Body, topology: &Topology) -> Moved {
        let mut faces = vec![0; body.mesh.triangles.len()];
        for (number, face) in topology.faces.iter().enumerate() {
            for triangle in &face.triangles {
                faces[*triangle as usize] = number as u32;
            }
        }
        Moved { body: body.clone(), faces }
    }
}

/// The solid whose faces have moved outwards by the distances in `out`, one for each face of `topology`; below 0 they
/// have moved into it.
pub(crate) fn moved(shapes: &mut Shapes, body: &Body, topology: &Topology, out: &[f64]) -> Result<Moved> {
    if out.iter().all(|out| *out == 0.0) {
        return Ok(Moved::not(body, topology));
    }
    let Exact { body: exact, faces, .. } = shifted(shapes, body, topology, out)?;
    let made = body::faces::body(shapes, &exact).map_err(|error| told(error, shapes, topology, &faces, out))?;
    let mut surfaces = vec![None; topology.faces.len()];
    for (face, old) in exact.faces.into_iter().zip(&faces) {
        surfaces[*old] = Some(shapes.number(face.surface));
    }
    let faces = owners(body, topology, out, &made, &surfaces)?;
    Ok(Moved { body: made, faces })
}

/// The faces, edges and corners of a body that has moved.
struct Exact {
    body: exact::Body,
    /// For each of its faces the number of the old one.
    faces: Vec<usize>,
    /// For each old edge its new number, none when it has become a corner.
    edges: Vec<Option<u32>>,
    /// For each old corner its new number.
    corners: Vec<u32>,
}

/// The old face of each triangle: the one whose surface went to the surface of the triangle, and of several the one
/// that is there when the triangle goes back.
fn owners(body: &Body, topology: &Topology, out: &[f64], made: &Body, surfaces: &[Option<u32>]) -> Result<Vec<u32>> {
    let old = Moved::not(body, topology);
    let mut tree = None;
    let mut faces = Vec::with_capacity(made.mesh.triangles.len());
    for (corners, surface) in made.mesh.triangles.iter().zip(&made.mesh.surfaces) {
        let of: Vec<usize> = (0..surfaces.len()).filter(|face| surfaces[*face] == Some(*surface)).collect();
        let nobody = || Error::broken("a moved face lies on a surface that none has gone to");
        let mut owner = *of.first().ok_or_else(nobody)?;
        if of.len() > 1 {
            if tree.is_none() {
                tree = Some(Tree::new(&body.mesh)?);
            }
            let tree = tree.as_ref().ok_or_else(nobody)?;
            let [a, b, c] = corners.map(|corner| made.mesh.points[corner as usize]);
            let middle = (a + b + c) / 3.0;
            let normal = (b - a).cross(c - a).unit().unwrap_or(Vec3::Z);
            let apart = |face: &usize| {
                let nearest = tree.nearest(middle - normal * out[*face]);
                if old.faces[nearest.triangle as usize] as usize == *face { nearest.distance } else { f64::INFINITY }
            };
            owner = of.iter().copied().min_by(|a, b| apart(a).total_cmp(&apart(b))).ok_or_else(nobody)?;
        }
        faces.push(owner as u32);
    }
    Ok(faces)
}

/// `body::faces` names a face by its number; whoever called this function knows it by its place, too.
fn told(error: Error, shapes: &Shapes, topology: &Topology, faces: &[usize], out: &[f64]) -> Error {
    let number = error.text.strip_prefix("face ").and_then(|rest| rest.split(',').next()?.parse::<usize>().ok());
    match number.and_then(|number| faces.get(number)) {
        Some(&number) => {
            let why = error.text.split_once(": ").map_or(error.text.as_str(), |(_, why)| why);
            let far = out.iter().fold(0.0, |far: f64, out| far.max(out.abs()));
            let name = name(shapes, topology, number);
            Error { text: format!("a skin {far} mm away, where {name} is no face any more: {why}"), ..error }
        }
        None => error,
    }
}

fn shifted(shapes: &Shapes, body: &Body, topology: &Topology, out: &[f64]) -> Result<Exact> {
    let splines = base::splines(shapes, body, topology, out)?;
    let faces = faces(shapes, body, topology, out, &splines)?;
    let Left { topology, smooth, edges, corners: numbers } = without(topology, &faces, &smooth(topology, &faces)?)?;
    let mut meetings = Vec::with_capacity(topology.edges.len());
    for (edge, smooth) in topology.edges.iter().zip(smooth) {
        meetings.push(Meeting::new(edge, &faces, smooth)?);
    }
    let mut corners = Vec::with_capacity(topology.corners.len());
    for (number, place) in topology.corners.iter().enumerate() {
        corners.push(Corner::new(number as u32, *place, &topology, &meetings).moved(&faces, &meetings)?);
    }
    let mut result = exact::Body { solid: body.solid, corners, ..exact::Body::default() };
    for (edge, meeting) in topology.edges.iter().zip(&meetings) {
        let ends = match edge.corners {
            Some(ends) => ends,
            None => {
                result.corners.push(meeting.place(edge.curve.start)?);
                [result.corners.len() as u32 - 1; 2]
            }
        };
        let curve = meeting.curve(ends.map(|end| result.corners[end as usize]), ends[0] == ends[1])?;
        result.edges.push(exact::Edge { curve, start: ends[0], end: ends[1] });
    }
    let mut there = Vec::with_capacity(faces.len());
    for (number, (face, old)) in faces.iter().zip(&topology.faces).enumerate() {
        let Ok(surface) = &face.moved else { continue };
        there.push(number);
        let side = |(edge, back): &(u32, bool)| Side { edge: *edge, forward: !back };
        let loops = old.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect())).collect();
        result.faces.push(exact::Face {
            name: String::new(),
            color: None,
            surface: surface.clone(),
            flipped: old.reversed,
            loops,
        });
    }
    result.shells = shells(&result);
    Ok(Exact { body: result, faces: there, edges, corners: numbers })
}

/// The faces that hang together by edges.
fn shells(body: &exact::Body) -> Vec<exact::Shell> {
    let sides = |face: usize| {
        body.faces[face].loops.iter().flat_map(|border| match border {
            Loop::Edges(sides) => sides.as_slice(),
            Loop::Corner(_) => &[],
        })
    };
    let mut beside: Vec<Vec<usize>> = vec![Vec::new(); body.edges.len()];
    for face in 0..body.faces.len() {
        sides(face).for_each(|side| beside[side.edge as usize].push(face));
    }
    let mut known = vec![false; body.faces.len()];
    let mut result = Vec::new();
    for first in 0..body.faces.len() {
        let (mut faces, mut next) = (Vec::new(), vec![first]);
        let mut closed = true;
        while let Some(face) = next.pop() {
            if std::mem::replace(&mut known[face], true) {
                continue;
            }
            faces.push(face as u32);
            for side in sides(face) {
                closed &= beside[side.edge as usize].len() > 1;
                next.extend(&beside[side.edge as usize]);
            }
        }
        if !faces.is_empty() {
            faces.sort_unstable();
            result.push(exact::Shell { closed, faces });
        }
    }
    result
}

/// A place as a text, in hundredths of a millimetre.
fn at(place: Vec3) -> String {
    let round = |x: f64| (x * 100.0).round() / 100.0 + 0.0;
    format!("({}, {}, {})", round(place.x), round(place.y), round(place.z))
}
