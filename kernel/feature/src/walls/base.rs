// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface on which a face can move: its own one, and beyond the border of a spline as far as the moved edges need.
//!
//! Where two faces that meet at an inward corner move into the solid, or two at an outward corner move out of it, their
//! common edge moves away from both of them, onto parts of the surfaces that the solid does not use yet. A plane or a
//! cylinder has these parts. A spline surface ends at its border, so `SplineSurface::longer` lets it go on.

use super::face::name;
use super::lean::reaches;
use super::{LOOKS, SAME, SMOOTH, missing};
use crate::ground::Ground;
use body::{Body, Shapes, Topology};
use geom::{Derivatives, SplineSurface, Surface};
use num::{Result, Vec3};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

/// The surface of a face and which part of it the face needs.
pub(super) struct Base {
    pub surface: Surface,
    /// The least and the largest u and v, as far as `Surface::parallel` asks for them.
    pub range: [(f64, f64); 2],
}

/// How much farther than a flat neighbour would ask for a spline surface goes on, and in any case, in millimetres.
const MORE: f64 = 1.5;
const LEAST: f64 = 0.01;
/// Facets end this near to their surface, in millimetres. What is farther away was found in the wrong place.
const NEAR: f64 = 0.01;

/// The surfaces of all faces that are splines, with what they need when the faces move outwards by `out`; `None` for
/// the others.
pub(super) fn splines(shapes: &Shapes, body: &Body, topology: &Topology, out: &[f64]) -> Result<Vec<Option<Base>>> {
    let surface = |face: usize| &shapes.surfaces[topology.faces[face].surface as usize];
    let grounds: Vec<Ground> = (0..out.len()).map(|face| Ground::new(surface(face))).collect();
    // The normals out of the solid
    let normal = |face: usize, u: f64, v: f64| {
        let normal = surface(face).normal(u, v)?;
        Some(if topology.faces[face].reversed { -normal } else { normal })
    };
    let reaches = if body.solid {
        Vec::new()
    } else {
        reaches(topology, out, &|face, place| {
            let foot = grounds[face].nearest(place, None);
            normal(face, foot.u, foot.v)
        })
    };
    let mut result = Vec::with_capacity(out.len());
    for (number, ground) in grounds.iter().enumerate() {
        let Surface::Spline(net) = ground.surface else {
            result.push(None);
            continue;
        };
        let mut wide = Wide::used(net, ground, body, &topology.faces[number].triangles);
        for edge in topology.edges.iter().filter(|edge| edge.faces.contains(&(number as u32))) {
            let Some(&other) = edge.faces.iter().find(|other| **other as usize != number) else { continue };
            let other = other as usize;
            let (own, others) = (out[number], out[other]);
            if own == 0.0 && others == 0.0 {
                continue;
            }
            for i in 0..=LOOKS {
                let t = edge.curve.start + (edge.curve.end - edge.curve.start) * i as f64 / LOOKS as f64;
                let place = edge.curve.curve.point(t);
                let (here, there) = (ground.nearest(place, None), grounds[other].nearest(place, None));
                let (Some(m), Some(n)) = (normal(number, here.u, here.v), normal(other, there.u, there.v)) else {
                    continue;
                };
                // Where the two moved tangent planes cross, seen along this one
                let square = m.cross(n).dot(m.cross(n));
                if square < SMOOTH * SMOOTH {
                    continue;
                }
                let along = (n - m * m.dot(n)) * ((others - own * m.dot(n)) / square);
                wide.goes(here.u, here.v, along);
            }
        }
        for reach in reaches.iter().filter(|reach| reach.face == number) {
            let foot = ground.nearest(reach.from, None);
            wide.goes(foot.u, foot.v, reach.way);
        }
        result.push(Some(wide.base(shapes, topology, number)?));
    }
    Ok(result)
}

/// A place from which a face has to go on.
pub(super) struct Needs {
    /// The number of the face.
    pub face: usize,
    pub from: Vec3,
    /// As far as this and in this direction, in millimetres.
    pub way: Vec3,
}

/// The surfaces of the spline faces that have to reach farther; `None` for all others.
pub(super) fn longer(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    reaches: &[Needs],
) -> Result<Vec<Option<Base>>> {
    let mut result = Vec::with_capacity(topology.faces.len());
    for (number, face) in topology.faces.iter().enumerate() {
        let mut own = reaches.iter().filter(|reach| reach.face == number).peekable();
        let Some((surface @ Surface::Spline(net), _)) = Some(&shapes.surfaces[face.surface as usize]).zip(own.peek())
        else {
            result.push(None);
            continue;
        };
        let ground = Ground::new(surface);
        let mut wide = Wide::used(net, &ground, body, &face.triangles);
        for reach in own {
            let foot = ground.nearest(reach.from, None);
            wide.goes(foot.u, foot.v, reach.way);
        }
        result.push(Some(wide.base(shapes, topology, number)?));
    }
    Ok(result)
}

/// The part of a spline surface that is needed.
struct Wide<'a> {
    net: &'a SplineSurface,
    closed: [bool; 2],
    low: [f64; 2],
    high: [f64; 2],
}

impl Wide<'_> {
    fn new(net: &SplineSurface) -> Wide<'_> {
        let closed = [net.is_closed_u(), net.is_closed_v()];
        Wide { net, closed, low: [f64::INFINITY; 2], high: [f64::NEG_INFINITY; 2] }
    }

    /// What the triangles of a face cover. Where a surface is open in both directions, no place inside of the face has a
    /// parameter beyond all of those at its border; where it is closed, the parameters jump inside of it.
    fn used<'a>(net: &'a SplineSurface, ground: &Ground, body: &Body, triangles: &[u32]) -> Wide<'a> {
        let mut wide = Wide::new(net);
        let mut last = None;
        let corners = || triangles.iter().map(|t| body.mesh.triangles[*t as usize]);
        let all: BTreeSet<u32> = if wide.closed.contains(&true) {
            corners().flatten().collect()
        } else {
            let sides = corners().flat_map(|[a, b, c]| [[a, b], [b, c], [c, a]]);
            let known: HashSet<[u32; 2]> = sides.clone().collect();
            sides.filter(|[a, b]| !known.contains(&[*b, *a])).flatten().collect()
        };
        for corner in all {
            let place = body.mesh.points[corner as usize];
            let mut foot = ground.nearest(place, last);
            if foot.distance.abs() > NEAR {
                foot = ground.nearest(place, None);
            }
            last = Some((foot.u, foot.v));
            wide.holds(foot.u, foot.v);
        }
        wide
    }

    fn holds(&mut self, u: f64, v: f64) {
        self.low = [self.low[0].min(u), self.low[1].min(v)];
        self.high = [self.high[0].max(u), self.high[1].max(v)];
    }

    /// An edge moves from a place along the surface.
    fn goes(&mut self, u: f64, v: f64, way: Vec3) {
        let Derivatives { u: along_u, v: along_v, .. } = self.net.derivatives(u, v);
        let (e, f, g) = (along_u.dot(along_u), along_u.dot(along_v), along_v.dot(along_v));
        let (a, b) = (way.dot(along_u), way.dot(along_v));
        let square = e * g - f * f;
        let step = [(a * g - b * f) / square, (b * e - a * f) / square];
        // At a pole there is no such step; the surface cannot go on there anyway
        if step.iter().all(|step| step.is_finite()) {
            self.holds(u + step[0] * MORE, v + step[1] * MORE);
        }
    }

    /// The surface of a face, or the error that names it.
    fn base(&self, shapes: &Shapes, topology: &Topology, number: usize) -> Result<Base> {
        self.surface().map_err(|why| {
            let name = name(shapes, topology, number);
            missing(&format!("{name} going on beyond its border: {why}"))
        })
    }

    /// The surface, longer where it is needed, and the range.
    fn surface(&self) -> std::result::Result<Base, &'static str> {
        let domains = [self.net.domain_u(), self.net.domain_v()];
        // So much of a parameter is a millimetre at least, seen from the middle
        let middle = self.net.derivatives(0.5 * (domains[0].0 + domains[0].1), 0.5 * (domains[1].0 + domains[1].1));
        let long = [middle.u.length(), middle.v.length()];
        let (mut range, mut longer) = (domains, domains);
        for i in 0..2 {
            let (first, last) = domains[i];
            let (low, high) = (self.low[i], self.high[i]);
            if self.closed[i] {
                // A part that goes across the seam needs all of it
                if high - low < 0.5 * (last - first) {
                    range[i] = (low.max(first), high.min(last));
                }
                continue;
            }
            let (tiny, more) = (SAME / long[i], LEAST / long[i]);
            range[i] = (low - more, high + more);
            if low < first - tiny {
                longer[i].0 = low - more;
            } else {
                range[i].0 = range[i].0.max(first);
            }
            if high > last + tiny {
                longer[i].1 = high + more;
            } else {
                range[i].1 = range[i].1.min(last);
            }
        }
        if longer == domains {
            return Ok(Base { surface: Surface::Spline(Arc::new(self.net.clone())), range });
        }
        Ok(Base { surface: Surface::Spline(Arc::new(self.net.longer(longer[0], longer[1])?)), range })
    }
}
