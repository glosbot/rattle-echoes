// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces across the end of an edge, as one wall.

use super::super::corner::{Corners, Stop};
use super::super::cut::Cut;
use super::super::ends::meets;
use super::super::resting::Contact;
use super::super::site::{Sight, Site};
use super::super::{SAME, missing};
use super::flat::across;
use body::{Shapes, Topology};
use geom::Surface;
use num::{Result, Vec3};

/// Faces across the end of an edge. Together they are the skin of the material that lies behind them.
#[derive(Clone, Debug)]
pub(crate) struct Walls {
    pub faces: Vec<u32>,
    /// The material is what lies behind all of them, as behind a tip. Otherwise it is what lies behind any of them, as
    /// in a niche.
    pub all: bool,
    /// The edge itself lies in this material, and ends where that ends. Otherwise it runs against it.
    pub inside: bool,
}

impl Walls {
    /// How far a place stands in front of the walls; below 0 it is behind them. Near them this is the distance.
    pub fn before(&self, shapes: &Shapes, topology: &Topology, p: Vec3) -> f64 {
        let each = self.faces.iter().map(|face| height(shapes, topology, *face, p));
        if self.all { each.fold(f64::MIN, f64::max) } else { each.fold(f64::MAX, f64::min) }
    }

    /// Is a place on the side of the walls where the edge is? Above 0 it is, and near them this is the distance.
    pub fn free(&self, shapes: &Shapes, topology: &Topology, p: Vec3) -> f64 {
        let before = self.before(shapes, topology, p);
        if self.inside { -before } else { before }
    }
}

/// How far a place lies out of the surface of a face, on the side of the air.
fn height(shapes: &Shapes, topology: &Topology, face: u32, p: Vec3) -> f64 {
    let face = &topology.faces[face as usize];
    let distance = shapes.surfaces[face.surface as usize].nearest(p).distance;
    if face.reversed { -distance } else { distance }
}

/// Where roundings leave the round faces beside them because flat faces cut across: each round face with the place at
/// which the line of contact ends. The facets there need a point in exactly this place. Without one a skin of less than
/// 0.0001 mm² stays between them and a rounding along an arc, and one along a line ends up to 0.00001 mm beside it, so
/// that a next rounding does not go on from there.
pub(crate) fn places(shapes: &Shapes, topology: &Topology, cuts: &[Cut], corners: &Corners) -> Vec<Contact> {
    let mut found = Vec::new();
    for (cut, stops) in cuts.iter().zip(&corners.stops) {
        let site = &cut.site;
        if cut.ball.is_none() {
            continue;
        }
        for end in 0..2 {
            let across: &[u32] = match &stops[end] {
                Stop::Face(face) => std::slice::from_ref(face),
                Stop::Walls(number) => &corners.walls[*number].faces,
                _ => continue,
            };
            let wall = Walls { faces: across.to_vec(), all: true, inside: false };
            let wall = if let Stop::Walls(number) = stops[end] { &corners.walls[number] } else { &wall };
            for side in (0..2).filter(|side| !site.flat(shapes, topology, *side) && cut.contact[*side].x > 0.0) {
                let q = cut.contact[side];
                for face in across {
                    let Surface::Plane { frame } = &shapes.surfaces[topology.faces[*face as usize].surface as usize]
                    else {
                        continue;
                    };
                    let Some(at) = meets(&site.path, q, frame, site.ends[end]) else { continue };
                    let place = site.path.point(at, q);
                    if wall.before(shapes, topology, place).abs() < SAME {
                        found.push(Contact { face: site.faces[side], across: Some(*face), place });
                    }
                }
            }
        }
    }
    found
}

/// One step around a corner, from a face over an edge to the next face.
struct Step {
    edge: u32,
    face: u32,
}

/// Where the tool of an edge ends in a corner that `Corners` has no simpler answer for. New walls go into the list.
pub(crate) fn stop(
    shapes: &mut Shapes,
    topology: &Topology,
    site: &Site,
    end: usize,
    corner: u32,
    walls: &mut Vec<Walls>,
) -> Result<Stop> {
    let around = around(topology, site, corner)?;
    let at_corner = |edge: u32| -> Result<Sight> {
        let known = &topology.edges[edge as usize];
        let first = known.corners.is_some_and(|pair| pair[0] == corner);
        Sight::new(shapes, topology, edge, if first { known.curve.start } else { known.curve.end })
    };
    // The way around the corner leads over the faces across and at last over the second face of the edge.
    let (edges, faces): (Vec<u32>, Vec<u32>) = around.iter().map(|step| (step.edge, step.face)).unzip();
    let sights = edges.iter().map(|edge| at_corner(*edge)).collect::<Result<Vec<Sight>>>()?;
    // A face that goes on from one beside the edge does not end the edge.
    let (mut from, mut to) = (0, faces.len() - 1);
    while from + 1 < to && sights[from].smooth() {
        from += 1;
    }
    while to > from + 1 && sights[to].smooth() {
        to -= 1;
    }
    if to == from + 1 && (sights[from].smooth() || sights[to].smooth()) {
        return across(shapes, site, end);
    }
    let bends: Vec<bool> = sights[from + 1..to].iter().filter(|sight| !sight.smooth()).map(Sight::outer).collect();
    let all = bends.iter().all(|outer| *outer);
    if !all && bends.iter().any(|outer| *outer) {
        return Err(missing(&format!(
            "a bevel or rounding that ends in a corner of {} faces, between which there are outer and inner edges",
            faces.len() + 1
        )));
    }
    for face in &faces[from..to] {
        if matches!(shapes.surfaces[topology.faces[*face as usize].surface as usize], Surface::Spline(_)) {
            return Err(missing("a bevel or rounding that ends in a spline surface"));
        }
    }
    let mut wall = Walls { faces: faces[from..to].to_vec(), all, inside: false };
    // A little before the end the edge is clearly on one side, also where the wall is round and stands aslant.
    let (at, other) = (site.ends[end], site.ends[1 - end]);
    let before = wall.before(shapes, topology, site.path.point(at + (other - at) * 0.02, site.at));
    if before.abs() < 1e-7 {
        return across(shapes, site, end);
    }
    wall.inside = before < 0.0;
    walls.push(wall);
    Ok(Stop::Walls(walls.len() - 1))
}

/// The faces around a corner, each with the edge over which one comes to it, from the first face of an edge that ends
/// there to the second one.
fn around(topology: &Topology, site: &Site, corner: u32) -> Result<Vec<Step>> {
    let odd = || missing("a bevel or rounding that ends in a corner in which the body touches itself");
    let here: Vec<u32> = (0..topology.edges.len() as u32)
        .filter(|edge| topology.edges[*edge as usize].corners.is_some_and(|pair| pair.contains(&corner)))
        .collect();
    let mut steps: Vec<Step> = Vec::new();
    let (mut edge, mut face) = (site.edge, site.faces[0]);
    while steps.len() < here.len() {
        let mut beside =
            here.iter().filter(|next| **next != edge && topology.edges[**next as usize].faces.contains(&face));
        let (Some(next), None) = (beside.next(), beside.next()) else { return Err(odd()) };
        if *next == site.edge {
            break;
        }
        let [one, other] = topology.edges[*next as usize].faces[..] else { return Err(odd()) };
        (edge, face) = (*next, if one == face { other } else { one });
        steps.push(Step { edge, face });
        if face == site.faces[1] {
            break;
        }
    }
    if steps.last().is_none_or(|step| step.face != site.faces[1]) || steps.len() + 1 != here.len() || steps.len() < 2 {
        return Err(odd());
    }
    Ok(steps)
}
