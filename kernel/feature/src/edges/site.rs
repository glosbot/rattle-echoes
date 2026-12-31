// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::missing;
use super::path::Path;
use super::wall::runs_along;
use crate::Rounding;
use crate::ground::Ground;
use body::{Edge, Shapes, Topology};
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::collections::BTreeMap;

/// What stands around an edge at one of its points. All directions have length 1.
pub(crate) struct Sight {
    /// Into each of the two faces, square to the edge.
    pub into: [Vec3; 2],
    /// Out of the body, at each of the two faces.
    pub out: [Vec3; 2],
}

/// Looks around many edges of one body. It prepares the search on each surface once: on a large spline surface that takes
/// far longer than the search itself, and the edges of a region lie on the same few surfaces.
pub(crate) struct Sights<'a> {
    shapes: &'a Shapes,
    topology: &'a Topology,
    grounds: BTreeMap<u32, Ground<'a>>,
}

impl<'a> Sights<'a> {
    pub fn new(shapes: &'a Shapes, topology: &'a Topology) -> Sights<'a> {
        Sights { shapes, topology, grounds: BTreeMap::new() }
    }

    pub fn at(&mut self, edge: u32, at: f64) -> Result<Sight> {
        let (shapes, topology) = (self.shapes, self.topology);
        let known = &topology.edges[edge as usize];
        let &[first, second] = known.faces.as_slice() else {
            return Err(Error::refused("a free border of a surface body has no second face to bevel or round"));
        };
        if first == second {
            return Err(missing("a bevel or rounding where a face meets itself"));
        }
        let point = known.curve.curve.point(at);
        let along = known.curve.curve.tangent(at).ok_or_else(|| Error::broken("an edge stands still"))?;
        let forward = if known.curve.end < known.curve.start { -along } else { along };
        let mut look = |face: u32| -> Result<(Vec3, Vec3)> {
            let face = &topology.faces[face as usize];
            let surface = &shapes.surfaces[face.surface as usize];
            let foot = self.grounds.entry(face.surface).or_insert_with(|| Ground::new(surface)).nearest(point, None);
            let normal = surface.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a face has no direction"))?;
            let out = if face.reversed { -normal } else { normal };
            let mut steps = face.loops.iter().flat_map(|border| &border.edges);
            let step = steps.find(|(number, _)| *number == edge);
            let (_, backwards) = step.ok_or_else(|| Error::broken("a face does not know its own edge"))?;
            // Seen from outside, a face lies on the left of its border.
            let into = out.cross(if *backwards { -forward } else { forward });
            Ok((into.unit().ok_or_else(|| Error::broken("a face runs along no edge"))?, out))
        };
        let (one, other) = (look(first)?, look(second)?);
        Ok(Sight { into: [one.0, other.0], out: [one.1, other.1] })
    }
}

impl Sight {
    /// For a single look. Whoever looks around several edges makes `Sights`.
    pub fn new(shapes: &Shapes, topology: &Topology, edge: u32, at: f64) -> Result<Sight> {
        Sights::new(shapes, topology).at(edge, at)
    }

    /// Is there material inside of the edge and air around it, and not the other way round?
    pub fn outer(&self) -> bool {
        self.into[0].dot(self.out[1]) < 0.0
    }

    /// Do the faces go on into each other?
    pub fn smooth(&self) -> bool {
        super::agree(self.out[0], self.out[1])
    }
}

/// The roundings without the edges whose faces go on into each other, as those between a rounding and its neighbours:
/// there is nothing to take away. When no other edge is left, the step is refused.
///
/// Chosen, because a script may round all edges of a region. Fusion rounded such a selection of 17 edges, but no file
/// shows what it did with the smooth ones among them.
pub(crate) fn sharp(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> Result<Vec<Rounding>> {
    let mut sights = Sights::new(shapes, topology);
    let mut result = Vec::new();
    for rounding in roundings {
        let mut edges = Vec::new();
        for edge in &rounding.edges {
            let curve = &known(topology, *edge)?.curve;
            let mut smooth = true;
            for part in [0.0, 0.5, 1.0] {
                smooth &= sights.at(*edge, curve.start + (curve.end - curve.start) * part)?.smooth();
            }
            if !smooth {
                edges.push(*edge);
            }
        }
        if !edges.is_empty() {
            result.push(Rounding { edges, ..rounding.clone() });
        }
    }
    if result.is_empty() && roundings.iter().any(|rounding| !rounding.edges.is_empty()) {
        return Err(nothing_to_take());
    }
    Ok(result)
}

fn known(topology: &Topology, edge: u32) -> Result<&Edge> {
    let count = topology.edges.len();
    let error = || Error::argument(format!("the body has {count} edges and none with the number {edge}"));
    topology.edges.get(edge as usize).ok_or_else(error)
}

fn nothing_to_take() -> Error {
    Error::refused("the faces beside the edge go on into each other, so there is nothing to take away")
}

/// An edge that gets a bevel or a rounding. The cross-section is the same everywhere along it.
#[derive(Clone, Debug)]
pub(crate) struct Site {
    pub edge: u32,
    pub path: Path,
    /// The parameters of its ends, rising.
    pub ends: [f64; 2],
    /// The corners at these ends. None for a full circle.
    pub corners: Option<[u32; 2]>,
    pub faces: [u32; 2],
    /// More faces of the same surfaces, where one site stands for pieces of an edge with a gap between them.
    pub others: [Vec<u32>; 2],
    /// In the cross-section: the edge, then as in `Sight`.
    pub at: Vec2,
    pub into: [Vec2; 2],
    pub out: [Vec2; 2],
    pub outer: bool,
}

impl Site {
    pub fn new(shapes: &Shapes, topology: &Topology, edge: u32) -> Result<Site> {
        let known = known(topology, edge)?;
        let turned = known.curve.end < known.curve.start;
        let mut ends = [known.curve.start, known.curve.end];
        let mut corners = known.corners;
        if turned {
            ends.reverse();
            corners.iter_mut().for_each(|pair| pair.reverse());
        }
        let middle = (ends[0] + ends[1]) / 2.0;
        let sight = Sight::new(shapes, topology, edge, middle)?;
        if sight.smooth() {
            return Err(nothing_to_take());
        }
        let (path, at) = match &known.curve.curve {
            Curve::Line { origin, direction } => {
                let frame = Frame::new(*origin, *direction, sight.into[0]);
                (Path::Line(frame.ok_or_else(|| Error::broken("an edge has no direction"))?), Vec2::ZERO)
            }
            Curve::Circle { frame, radius } => {
                if ends[1] - ends[0] > std::f64::consts::TAU - 1e-9 {
                    corners = None;
                }
                (Path::Circle(*frame), Vec2::new(*radius, 0.0))
            }
            Curve::Ellipse { .. } | Curve::Spline(_) => {
                return Err(missing("a bevel or rounding along an ellipse or a spline"));
            }
        };
        let faces = [known.faces[0], known.faces[1]];
        let section =
            |at: f64, sight: &Sight| (sight.into.map(|v| path.across(at, v)), sight.out.map(|v| path.across(at, v)));
        let (into, out) = section(middle, &sight);
        for end in ends {
            let (other_into, other_out) = section(end, &Sight::new(shapes, topology, edge, end)?);
            for side in 0..2 {
                if (into[side] - other_into[side]).length() > 1e-6 || (out[side] - other_out[side]).length() > 1e-6 {
                    return Err(missing("a bevel or rounding beside a face that turns along the edge"));
                }
            }
        }
        Ok(Site { edge, path, ends, corners, faces, others: Default::default(), at, into, out, outer: sight.outer() })
    }

    /// All faces on one side.
    pub fn all(&self, side: usize) -> impl Iterator<Item = u32> {
        std::iter::once(self.faces[side]).chain(self.others[side].iter().copied())
    }

    pub fn flat(&self, shapes: &Shapes, topology: &Topology, side: usize) -> bool {
        matches!(self.surface(shapes, topology, side), Surface::Plane { .. })
    }

    /// Is the face as straight across the edge as a plane, a cylinder or a cone along or around it?
    pub fn straight(&self, shapes: &Shapes, topology: &Topology, side: usize) -> bool {
        match (self.surface(shapes, topology, side), &self.path) {
            (Surface::Plane { .. }, _) => true,
            // A circle on a cylinder or a cone always runs around its axis.
            (Surface::Cylinder { .. } | Surface::Cone { .. }, Path::Circle(_)) => true,
            _ => false,
        }
    }

    /// May a rounding go on beyond the face on this side? The face is flat, or it is round and the edge is a full circle.
    pub fn may_spare(&self, shapes: &Shapes, topology: &Topology, side: usize) -> bool {
        self.flat(shapes, topology, side) || (self.corners.is_none() && self.straight(shapes, topology, side))
    }

    /// Is the edge straight, and does the face look the same everywhere along it?
    pub fn wall(&self, shapes: &Shapes, topology: &Topology, side: usize) -> bool {
        matches!(self.path, Path::Line(frame) if runs_along(self.surface(shapes, topology, side), frame.z))
    }

    /// Is it a cone around the edge whose sides hardly rise? A small step along it is a large one outwards.
    pub fn almost_flat(&self, shapes: &Shapes, topology: &Topology, side: usize) -> bool {
        matches!(self.path, Path::Circle(_)) && !self.flat(shapes, topology, side) && self.out[side].x.abs() < 0.05
    }

    pub fn surface<'a>(&self, shapes: &'a Shapes, topology: &Topology, side: usize) -> &'a Surface {
        &shapes.surfaces[topology.faces[self.faces[side] as usize].surface as usize]
    }

    /// Which end is at this corner?
    pub fn end_at(&self, corner: u32) -> Option<usize> {
        self.corners?.iter().position(|c| *c == corner)
    }

    /// The direction along the edge, away from its end.
    pub fn away(&self, end: usize) -> Vec3 {
        let along = self.path.along(self.ends[end]);
        if end == 0 { along } else { -along }
    }

    pub fn out_at(&self, end: usize, side: usize) -> Vec3 {
        // A cross-section point moved by the direction gives the direction in space.
        let (at, out) = (self.ends[end], self.out[side]);
        self.path.point(at, self.at + out) - self.path.point(at, self.at)
    }
}
