// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What lies before a point: the triangles of all bodies on the drawing, and the exact surfaces under them.

use super::boxes::{Boxes, around};
use super::sight::Sight;
use super::table::flat;
use body::{Body, Shapes, Topology};
use geom::{DISTANCE, Finder, Foot, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::cell::Cell;

/// A line of sight that stays this close to a face, in millimetres, runs along it and does not go through: three times
/// what a facet may be beside its surface.
const GRAZES: f64 = 3.0 * DISTANCE;
/// A walk along a spline surface that ends this close to the point has found its place, in millimetres.
const NEAR: f64 = 0.01;
/// A triangle whose width on the drawing is less than this part of its length is seen from its side.
const SIDE: f64 = 1e-10;

/// The exact surface under a face, and which side of it is outside.
pub(super) struct Ground<'a> {
    pub surface: &'a Surface,
    finder: Option<Finder<'a>>,
    last: Cell<Option<(f64, f64)>>,
    pub reversed: bool,
}

impl<'a> Ground<'a> {
    fn new(surface: &'a Surface, reversed: bool) -> Ground<'a> {
        let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
        Ground { surface, finder, last: Cell::new(None), reversed }
    }

    pub fn nearest(&self, p: Vec3) -> Foot {
        let (Surface::Spline(spline), Some(finder)) = (self.surface, &self.finder) else {
            return self.surface.nearest(p);
        };
        let near = self.last.get().map(|(u, v)| spline.nearest_from(p, u, v));
        let near = near.filter(|foot| {
            let inside = |t: f64, (first, last): (f64, f64)| first < t && t < last;
            foot.distance.abs() < NEAR && inside(foot.u, spline.domain_u()) && inside(foot.v, spline.domain_v())
        });
        let foot = near.unwrap_or_else(|| finder.nearest(p));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    /// Out of the body, of length 1. `None` where the surface has no normal.
    pub fn normal(&self, p: Vec3) -> Option<Vec3> {
        let foot = self.nearest(p);
        let normal = self.surface.normal(foot.u, foot.v)?;
        Some(if self.reversed { -normal } else { normal })
    }

    /// How the face bends along a direction that lies in it, in 1/mm: above 0 when it bends out of the body.
    pub fn bend(&self, p: Vec3, way: Vec3) -> Option<f64> {
        if let Surface::Plane { .. } = self.surface {
            return Some(0.0);
        }
        let foot = self.nearest(p);
        let bend = self.surface.bend(foot.u, foot.v).ok()?.along(way)?;
        Some(if self.reversed { -bend } else { bend })
    }
}

/// A face of one of the bodies, by the number of the body and its own.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Of {
    pub body: usize,
    pub face: u32,
}

struct Triangle {
    /// Its corners on the drawing, with the nearness as z.
    corners: [Vec3; 3],
    of: Of,
}

/// All that can hide a line.
pub(super) struct Cover<'a> {
    pub sight: Sight,
    /// For each body its faces.
    pub grounds: Vec<Vec<Ground<'a>>>,
    triangles: Vec<Triangle>,
    tree: Boxes,
}

impl<'a> Cover<'a> {
    pub fn new(sight: Sight, shapes: &'a Shapes, bodies: &[&'a Body], topologies: &[Topology]) -> Result<Cover<'a>> {
        let mut grounds = Vec::with_capacity(bodies.len());
        let mut triangles = Vec::new();
        for (number, (body, topology)) in bodies.iter().zip(topologies).enumerate() {
            let points: Vec<Vec3> = body.mesh.points.iter().map(|&p| sight.point(p)).collect();
            if let Some(far) = sight.view.eye
                && points.iter().any(|p| p.z >= far * (1.0 - 1e-6))
            {
                return Err(Error::refused("a body reaches behind the eye of the view"));
            }
            let points: Vec<Vec3> = points.iter().map(|p| Vec3::new(p.x, p.y, sight.nearness(p.z))).collect();
            let mut own = Vec::with_capacity(topology.faces.len());
            for (face, one) in (0..).zip(&topology.faces) {
                let surface = shapes.surfaces.get(one.surface as usize);
                let surface =
                    surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
                own.push(Ground::new(surface, one.reversed));
                for &t in &one.triangles {
                    let corners = body.mesh.triangles[t as usize].map(|i| points[i as usize]);
                    let [a, b, c] = corners.map(flat);
                    let longest = (b - a).dot(b - a).max((c - a).dot(c - a)).max((c - b).dot(c - b));
                    if (b - a).cross(c - a).abs() > SIDE * longest {
                        triangles.push(Triangle { corners, of: Of { body: number, face } });
                    }
                }
            }
            grounds.push(own);
        }
        let tree = Boxes::new(triangles.iter().map(|t| around(t.corners.map(flat))).collect());
        Ok(Cover { sight, grounds, triangles, tree })
    }

    pub fn ground(&self, of: Of) -> &Ground<'a> {
        &self.grounds[of.body][of.face as usize]
    }

    /// The nearness of a triangle at a place of the drawing, when it is there.
    fn over(&self, triangle: &Triangle, p: Vec2) -> Option<f64> {
        let [a, b, c] = triangle.corners;
        let (one, two, from) = (flat(b - a), flat(c - a), p - flat(a));
        let size = one.cross(two);
        let (s, u) = (from.cross(two) / size, one.cross(from) / size);
        (s >= 0.0 && u >= 0.0 && s + u <= 1.0).then_some(a.z + (b.z - a.z) * s + (c.z - a.z) * u)
    }

    /// Whether a face lies between a point of a body and the viewer. A face that the line of sight only runs along does
    /// not count.
    pub fn hides(&self, p: Vec3) -> bool {
        let seen = self.sight.point(p);
        let (place, own) = (flat(seen), self.sight.nearness(seen.z));
        let mut hidden = false;
        self.tree.visit(&[place, place], |i| {
            let triangle = &self.triangles[i];
            hidden = self.over(triangle, place).is_some_and(|there| {
                there > own && {
                    let hit = self.sight.back(place.x, place.y, self.sight.height(there));
                    !self.runs_along(triangle.of, p, hit)
                }
            });
            hidden
        });
        hidden
    }

    /// Whether the way between two points stays beside the surface of a face.
    fn runs_along(&self, of: Of, p: Vec3, hit: Vec3) -> bool {
        let ground = self.ground(of);
        (0..8).all(|i| ground.nearest(p + (hit - p) * (f64::from(i) / 8.0)).distance.abs() <= GRAZES)
    }

    /// The shares of a straight way in space at which it goes through triangles of a body, each with its face. `from` and
    /// `to` lie on the drawing with their heights. Only for looking where the exact place may be.
    pub fn pierced(&self, body: usize, from: Vec3, to: Vec3) -> Vec<(f64, u32)> {
        let place = |p: Vec3| Vec3::new(p.x, p.y, self.sight.nearness(p.z));
        let (from, to) = (place(from), place(to));
        let mut found = Vec::new();
        self.tree.visit(&around([flat(from), flat(to)]), |i| {
            let triangle = &self.triangles[i];
            if triangle.of.body == body {
                let [a, b, c] = triangle.corners;
                let normal = (b - a).cross(c - a);
                let [first, last] = [from, to].map(|p| (p - a).dot(normal));
                if (first <= 0.0) != (last <= 0.0) {
                    let share = first / (first - last);
                    let at = from + (to - from) * share;
                    if self.over(triangle, flat(at)).is_some() {
                        found.push((share, triangle.of.face));
                    }
                }
            }
            false
        });
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found
    }
}
