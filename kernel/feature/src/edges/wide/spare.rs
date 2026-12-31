// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a tool along an edge must not touch: a pin or a wall on a face beside an outer edge, a hole in one beside an inner
//! edge.
//!
//! A thin layer of the space behind the face is compared with the body. Behind an outer edge's face there ought to be
//! air: what of the layer is full stands on the face. Behind an inner edge's face there ought to be material: what is empty
//! is a hole. These pieces touch the face, and there they are made longer on their own surfaces until they have passed the
//! tool. Then the tool is cut by them.

use super::super::cut::Cut;
use super::super::path::Path;
use super::super::{SAME, missing};
use super::outline;
use crate::{Axis, Extrude, Revolve, delete_face, extrude, offset_face, revolve};
use body::measure::{Place, Tree};
use body::{Body, Shapes, Topology, Work, by_tools, topology};
use geom::Frame;
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// The layer is this thick, as a part of what the tool covers of the face, and at most `THICK` in millimetres.
const PART: f64 = 0.125;
const THICK: f64 = 0.5;
/// How far a place beside a face is looked at to see whether there is material. The facets lie up to 0.002 mm off.
const BESIDE: f64 = 0.01;

/// Looks around the edges of a body for what their tools have to leave alone.
pub(in super::super) struct Spare<'a> {
    shapes: &'a Shapes,
    body: &'a Body,
    topology: &'a Topology,
}

impl<'a> Spare<'a> {
    pub fn new(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology) -> Spare<'a> {
        Spare { shapes, body, topology }
    }

    /// The face on this side ends before the rounding does. May it go on there all the same? At an inner edge what is
    /// added ends where the face does. At an outer one there has to be something to rest on along all of the contact: a
    /// wall that stands there, or the face behind a gap. Otherwise the ball takes away all that is there. `ends` are
    /// those of the contact.
    pub fn goes_on(&self, cut: &Cut, side: usize, ends: [f64; 2]) -> Result<bool> {
        const PARTS: u32 = 16;
        let site = &cut.site;
        if !site.may_spare(self.shapes, self.topology, side) || ends[1] <= ends[0] {
            return Ok(false);
        }
        if !site.outer {
            return Ok(true);
        }
        let tree = Tree::new(&self.body.mesh)?;
        let full = |at: f64, off: f64| {
            let p = site.path.point(at, cut.contact[side] + site.out[side] * off);
            tree.place(p, 0.0) == Some(Place::Inside)
        };
        let at = |part: u32| ends[0] + (ends[1] - ends[0]) * (f64::from(part) + 0.5) / f64::from(PARTS);
        Ok((0..PARTS).map(at).all(|at| full(at, BESIDE) || full(at, -BESIDE)))
    }

    /// The pieces that the tool of this edge has to leave alone on one side, longer than the tool is deep.
    pub fn pieces(&self, table: &mut Shapes, cut: &Cut, side: usize, tool: &Body) -> Result<Vec<Body>> {
        let site = &cut.site;
        let face = &self.topology.faces[site.faces[side] as usize];
        let surface = &self.shapes.surfaces[face.surface as usize];
        // How deep the tool goes below the face, seen from an outer edge
        let sign = if face.reversed == site.outer { 1.0 } else { -1.0 };
        let deep = tool.mesh.points.iter().map(|p| surface.nearest(*p).distance * sign).fold(0.0, f64::max);
        let layer = self.layer(table, cut, side)?;
        let found = if site.outer {
            body::intersect(table, &layer, self.body)?
        } else {
            body::cut(table, &layer, &[self.body])?
        };
        let mut pieces = Vec::new();
        for piece in body::pieces(&found)? {
            let parts = topology(table, &piece)?;
            let on = |number: &u32| parts.faces[*number as usize].surface == face.surface;
            let feet: Vec<u32> = (0..parts.faces.len() as u32).filter(on).collect();
            if feet.is_empty() {
                continue;
            }
            self.stands(table, &parts, &feet)?;
            let by = 1.05 * deep + BESIDE;
            let feet: Vec<(u32, f64)> = feet.into_iter().map(|foot| (foot, by)).collect();
            // Where its sides come together before that, the piece ends there
            let longer = offset_face(table, &piece, &parts, &feet).or_else(|error| {
                let feet: Vec<u32> = feet.iter().map(|foot| foot.0).collect();
                delete_face(table, &piece, &parts, &feet).map_err(|_| error)
            });
            let longer = longer.map_err(|error| {
                missing(&format!(
                    "a rounding below something on the face beside its edge that cannot go on ({})",
                    error.text
                ))
            })?;
            pieces.push(longer);
        }
        Ok(pieces)
    }

    /// Refuses a piece whose sides run out into the face, as those of a pin with a rounded foot. They have no way on.
    fn stands(&self, table: &Shapes, parts: &Topology, feet: &[u32]) -> Result<()> {
        let out = |face: u32, p: Vec3| {
            let face = &parts.faces[face as usize];
            let surface = &table.surfaces[face.surface as usize];
            let foot = surface.nearest(p);
            surface.normal(foot.u, foot.v).map(|normal| if face.reversed { -normal } else { normal })
        };
        for edge in &parts.edges {
            let &[one, other] = edge.faces.as_slice() else { continue };
            if feet.contains(&one) == feet.contains(&other) {
                continue;
            }
            let p = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
            let turn = out(one, p).zip(out(other, p)).map_or(-1.0, |(a, b)| a.dot(b));
            if turn.abs() > 0.999 {
                return Err(missing(
                    "a rounding that runs below the rounded foot of a pin or wall, or over the rounded rim of a hole",
                ));
            }
        }
        Ok(())
    }

    /// The space behind the face beside the edge, from a little before the edge to a little behind the rounding.
    fn layer(&self, table: &mut Shapes, cut: &Cut, side: usize) -> Result<Body> {
        let site = &cut.site;
        let ends = site.ends;
        let (into, out) = (site.into[side], site.out[side]);
        let wide = cut.reach[side];
        let thick = (PART * wide).min(THICK) * if site.outer { 1.0 } else { -1.0 };
        let more = PART * wide;
        let (from, to) = (site.at - into * more, cut.contact[side] + into * more);
        let mut corners = [from, to, to + out * thick, from + out * thick];
        if (corners[1] - corners[0]).cross(corners[2] - corners[0]) < 0.0 {
            corners.reverse();
        }
        let mut layer = match site.path {
            Path::Line(frame) => {
                let borders = [outline(&corners)];
                let (start, end) = (ends[0] - 2.0 * wide, ends[1] + 2.0 * wide);
                extrude(table, &Extrude { place: frame, borders: &borders, start, end, taper: [0.0; 2], solid: true })?
            }
            Path::Circle(frame) => {
                let corners = beside_axis(&corners);
                // The outline lies in the plane through the axis at the angle 0
                let place = Frame { origin: frame.origin, x: frame.x, y: frame.z, z: -frame.y };
                let more = 2.0 * wide / site.at.x;
                let (start, end) = if site.corners.is_none() || ends[1] - ends[0] + 2.0 * more > TAU - 0.01 {
                    (0.0, TAU)
                } else {
                    (ends[0] - more, ends[1] + more)
                };
                let axis = Axis { origin: frame.origin, direction: frame.z };
                revolve(table, &Revolve { place, borders: &[outline(&corners)], axis, start, end, solid: true })?
            }
        };
        // Its lowest side lies in the face and belongs to it, so that nothing stays between them. Only this side goes
        // through the edge. The corners of a triangle do not tell it: at a thin pin the ends of the layer are whole discs,
        // with all their corners in the face
        let face = self.topology.faces[site.faces[side] as usize].surface;
        let edge = site.path.point((ends[0] + ends[1]) / 2.0, site.at);
        for surface in &mut layer.mesh.surfaces {
            if table.surfaces[*surface as usize].nearest(edge).distance.abs() < SAME {
                *surface = face;
            }
        }
        Ok(layer)
    }

    /// The parts of what an inner rounding adds that hang together with its edge. Where the rounding reaches through a wall
    /// into the open, nothing stays behind it.
    pub fn at_edge(&self, table: &Shapes, cut: &Cut, tool: &Body) -> Result<Body> {
        let site = &cut.site;
        let added = by_tools(table, Work::Cut, &[tool, self.body])?;
        let pieces = body::pieces(&added)?;
        if pieces.len() < 2 {
            return Ok(tool.clone());
        }
        let near = |piece: &Body| {
            let mut places = piece.mesh.points.iter().map(|p| (site.path.place(*p).1 - site.at).length());
            places.any(|off| off < 10.0 * SAME)
        };
        let kept: Vec<&Body> = pieces.iter().filter(|piece| near(piece)).collect();
        if kept.is_empty() {
            return Err(Error::broken("a rounding adds nothing beside its edge"));
        }
        by_tools(table, Work::Join, &kept)
    }
}

/// The part of an outline with x from 0 on.
fn beside_axis(corners: &[Vec2]) -> Vec<Vec2> {
    let mut left = Vec::new();
    for (k, p) in corners.iter().enumerate() {
        let q = corners[(k + 1) % corners.len()];
        if p.x >= 0.0 {
            left.push(*p);
        }
        if (p.x < 0.0) != (q.x < 0.0) {
            left.push(Vec2::new(0.0, p.y + (q.y - p.y) * p.x / (p.x - q.x)));
        }
    }
    left
}
