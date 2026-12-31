// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The root of a relief: its flat side drawn out through the plane it stands on.
//!
//! No bodies are joined for that. The rim of the root and that of the relief would be two circles in the same place with
//! different facets, and slivers would stay between them. The new walls take over the edges of the flat side instead.

use super::image::{copied_edges, copied_face};
use crate::checks::missing;
use body::exact::{self, Edge, Face, Loop, Side};
use body::{Body, Shapes, Topology, faces, topology};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// A side is flat and lies in the plane z = 0 when it is no further off than this, in millimetres.
const LEVEL: f64 = 1e-6;
/// And when its normal leans by no more than this.
const LEAN: f64 = 1e-12;

/// A solid whose flat sides in the plane z = 0, those that look against `out`, reach `depth` further. `out` is z or -z.
/// `None` when it has no such side.
pub(super) fn rooted(shapes: &mut Shapes, relief: &Body, out: Vec3, depth: f64) -> Result<Option<Body>> {
    let parts = topology(shapes, relief)?;
    let way = -out * depth;
    let mut root = Root::new(&parts, way);
    let mut found = false;
    for face in &parts.faces {
        let surface = shapes.surfaces[face.surface as usize].clone();
        let mut copy = copied_face(face, surface, face.reversed, false);
        if let Surface::Plane { frame } = &copy.surface {
            let normal = if face.reversed { -frame.z } else { frame.z };
            if normal.dot(out) < LEAN - 1.0 && frame.origin.z.abs() <= LEVEL {
                found = true;
                copy = root.lowered(&copy, *frame)?;
            }
        }
        root.whole.faces.push(copy);
    }
    if !found {
        return Ok(None);
    }
    root.whole.solid = true;
    faces::body(shapes, &root.whole).map(Some)
}

struct Root {
    whole: exact::Body,
    /// From the flat side to the end of the root.
    way: Vec3,
    /// The edge below each edge, and the edge that leads down from each corner.
    below: HashMap<u32, u32>,
    down: HashMap<u32, u32>,
}

impl Root {
    fn new(parts: &Topology, way: Vec3) -> Root {
        Root { whole: copied_edges(parts), way, below: HashMap::new(), down: HashMap::new() }
    }

    /// The flat side at the end of the root. Its walls are added on the way.
    fn lowered(&mut self, face: &Face, frame: Frame) -> Result<Face> {
        let mut loops = Vec::with_capacity(face.loops.len());
        for border in &face.loops {
            let Loop::Edges(sides) = border else {
                return Err(missing("a relief whose flat side has a border of a single point"));
            };
            let mut lower = Vec::with_capacity(sides.len());
            for side in sides {
                lower.push(Side { edge: self.lower_edge(side.edge)?, forward: side.forward });
                let wall = self.wall(*side)?;
                self.whole.faces.push(wall);
            }
            loops.push(Loop::Edges(lower));
        }
        let surface = Surface::Plane { frame: Frame { origin: frame.origin + self.way, ..frame } };
        Ok(Face { surface, loops, ..face.clone() })
    }

    /// The edge that leads down from a corner. The corner at its end comes into being with it.
    fn down_from(&mut self, corner: u32) -> Result<u32> {
        if let Some(edge) = self.down.get(&corner) {
            return Ok(*edge);
        }
        let origin = self.whole.corners[corner as usize];
        let end = self.whole.corners.len() as u32;
        self.whole.corners.push(origin + self.way);
        let direction = self.way.unit().ok_or_else(|| Error::broken("a root without a depth"))?;
        let curve = Segment { curve: Curve::Line { origin, direction }, start: 0.0, end: self.way.length() };
        let edge = self.whole.edges.len() as u32;
        self.whole.edges.push(Edge { curve, start: corner, end });
        self.down.insert(corner, edge);
        Ok(edge)
    }

    fn lower_edge(&mut self, edge: u32) -> Result<u32> {
        if let Some(below) = self.below.get(&edge) {
            return Ok(*below);
        }
        let Edge { curve, start, end } = self.whole.edges[edge as usize].clone();
        let there = Matrix { origin: self.way, ..Matrix::IDENTITY };
        let curve = curve.moved(&there).ok_or_else(|| Error::broken("an edge that cannot be moved"))?;
        let [start, end] = if start == end {
            self.whole.corners.push(curve.start_point());
            [self.whole.corners.len() as u32 - 1; 2]
        } else {
            let (from, to) = (self.down_from(start)?, self.down_from(end)?);
            [from, to].map(|down| self.whole.edges[down as usize].end)
        };
        let below = self.whole.edges.len() as u32;
        self.whole.edges.push(Edge { curve, start, end });
        self.below.insert(edge, below);
        Ok(below)
    }

    /// The wall below an edge, which it walks as the flat side did. The body lies on the left of that way.
    fn wall(&mut self, side: Side) -> Result<Face> {
        let Edge { curve, start, end } = self.whole.edges[side.edge as usize].clone();
        let below = Side { edge: self.lower_edge(side.edge)?, forward: !side.forward };
        let (surface, flipped) = match &curve.curve {
            Curve::Line { origin, direction } => {
                let ahead = if side.forward { *direction } else { -*direction };
                let frame = Frame::new(*origin, ahead.cross(self.way), ahead);
                (Surface::Plane { frame: frame.ok_or_else(|| Error::broken("a wall without a direction"))? }, false)
            }
            Curve::Circle { frame, radius } => {
                let outwards = side.forward == (frame.z.dot(self.way) > 0.0);
                (Surface::Cylinder { frame: *frame, radius: *radius }, !outwards)
            }
            Curve::Ellipse { .. } | Curve::Spline(_) => {
                // The normal of this surface stands on the direction of the curve and the way down, in this order
                let surface = SplineSurface::extruded(&curve.to_spline(), self.way);
                (Surface::Spline(Arc::new(surface)), !side.forward)
            }
        };
        let loops = if start == end {
            vec![Loop::Edges(vec![side]), Loop::Edges(vec![below])]
        } else {
            let (from, to) = if side.forward { (start, end) } else { (end, start) };
            let (first, last) = (self.down_from(from)?, self.down_from(to)?);
            let down = Side { edge: last, forward: true };
            vec![Loop::Edges(vec![side, down, below, Side { edge: first, forward: false }])]
        };
        Ok(Face { name: String::new(), color: None, surface, flipped, loops })
    }
}
