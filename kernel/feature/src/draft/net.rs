// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A solid as faces, edges and corners whose surfaces can move.

use body::exact;
use body::faces;
use body::{Body, Shapes, Topology};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};

/// Corners closer together than this, in millimetres, become one at the end.
pub(crate) const ONE: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Side {
    pub edge: usize,
    /// From the start of the edge to its end.
    pub forward: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Face {
    /// The outside of the body lies against the normal of the surface.
    pub flipped: bool,
    /// Walked with the face on the left. A face that has vanished has none and is not `there`.
    pub loops: Vec<Vec<Side>>,
    pub there: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Edge {
    /// The face that walks it forward, and the one that walks it backward.
    pub faces: [usize; 2],
    /// None for a closed curve without a corner.
    pub ends: Option<[usize; 2]>,
    /// Where it is now.
    pub curve: Segment,
    pub there: bool,
    /// It has just come into being and has no length yet, so nobody can say that it has turned around.
    pub young: bool,
}

/// The numbers of faces and edges are those of the topology at first; what vanishes keeps its number.
#[derive(Clone, Debug)]
pub(crate) struct Net {
    pub faces: Vec<Face>,
    pub edges: Vec<Edge>,
    pub corners: Vec<Vec3>,
}

impl Net {
    pub fn new(topology: &Topology) -> Result<Net> {
        let mut faces = Vec::with_capacity(topology.faces.len());
        let mut beside = vec![[usize::MAX; 2]; topology.edges.len()];
        for (number, face) in topology.faces.iter().enumerate() {
            let mut loops = Vec::new();
            for border in &face.loops {
                let sides =
                    border.edges.iter().map(|&(edge, backwards)| Side { edge: edge as usize, forward: !backwards });
                let sides: Vec<Side> = sides.collect();
                for side in &sides {
                    beside[side.edge][usize::from(!side.forward)] = number;
                }
                loops.push(sides);
            }
            faces.push(Face { flipped: face.reversed, loops, there: true });
        }
        let mut edges = Vec::with_capacity(topology.edges.len());
        for (edge, faces) in topology.edges.iter().zip(beside) {
            if faces.contains(&usize::MAX) {
                return Err(Error::refused("only a solid can get slanted faces: this body has a free border"));
            }
            let ends = edge.corners.map(|ends| ends.map(|corner| corner as usize));
            edges.push(Edge { faces, ends, curve: edge.curve.clone(), there: true, young: false });
        }
        Ok(Net { faces, edges, corners: topology.corners.clone() })
    }

    /// The edges that end at every corner; one that begins and ends there counts twice.
    pub fn at_corners(&self) -> Vec<Vec<usize>> {
        let mut result = vec![Vec::new(); self.corners.len()];
        for (number, edge) in self.edges.iter().enumerate().filter(|(_, edge)| edge.there) {
            for corner in edge.ends.into_iter().flatten() {
                result[corner].push(number);
            }
        }
        result
    }

    /// The side behind or before one, in the loop of a face.
    pub fn next(&self, face: usize, side: Side, step: isize) -> Option<Side> {
        for border in &self.faces[face].loops {
            if let Some(at) = border.iter().position(|other| *other == side) {
                return Some(border[(at as isize + step).rem_euclid(border.len() as isize) as usize]);
            }
        }
        None
    }

    /// The corner from which a side starts.
    pub fn start(&self, side: Side) -> Option<usize> {
        self.edges[side.edge].ends.map(|ends| ends[usize::from(!side.forward)])
    }

    /// The other face of an edge.
    pub fn across(&self, edge: usize, face: usize) -> usize {
        let [a, b] = self.edges[edge].faces;
        if a == face { b } else { a }
    }

    /// The body, with these surfaces for the faces. Edges without a length become a corner.
    pub fn body(&self, shapes: &mut Shapes, surfaces: &[Surface]) -> Result<Body> {
        let mut same: Vec<usize> = (0..self.corners.len()).collect();
        let mut lost = vec![false; self.edges.len()];
        for (number, edge) in self.edges.iter().enumerate().filter(|(_, edge)| edge.there) {
            let Some([a, b]) = edge.ends else { continue };
            if a != b && (self.corners[a] - self.corners[b]).length() < ONE && edge.curve.length() < 3.0 * ONE {
                lost[number] = true;
                let (a, b) = (root(&same, a), root(&same, b));
                same[a.max(b)] = a.min(b);
            }
        }
        let mut whole = exact::Body { solid: true, corners: self.corners.clone(), ..exact::Body::default() };
        for edge in &self.edges {
            let [start, end] = match edge.ends {
                Some(ends) => ends.map(|corner| root(&same, corner) as u32),
                None => {
                    whole.corners.push(edge.curve.start_point());
                    [whole.corners.len() as u32 - 1; 2]
                }
            };
            whole.edges.push(exact::Edge { curve: edge.curve.clone(), start, end });
        }
        for (face, surface) in self.faces.iter().zip(surfaces).filter(|(face, _)| face.there) {
            let mut loops = Vec::new();
            for border in &face.loops {
                let left = border.iter().filter(|side| !lost[side.edge]);
                let sides: Vec<exact::Side> =
                    left.map(|side| exact::Side { edge: side.edge as u32, forward: side.forward }).collect();
                if sides.is_empty() {
                    return Err(Error::broken("a slanted face has lost its border"));
                }
                loops.push(exact::Loop::Edges(sides));
            }
            whole.faces.push(exact::Face {
                name: String::new(),
                color: None,
                surface: surface.clone(),
                flipped: face.flipped,
                loops,
            });
        }
        faces::body(shapes, &whole)
    }
}

fn root(same: &[usize], mut at: usize) -> usize {
    while same[at] != at {
        at = same[at];
    }
    at
}
