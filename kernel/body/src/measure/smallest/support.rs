// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far bodies reach: the exact outermost place in any direction, and the farthest place from a point or a line.

use super::hull::hull;
use super::top::{Curved, Grid, edge_top, face_top};
use crate::{Body, Shapes, Topology, topology};
use geom::{Curve, Frame, Surface};
use num::{Error, Matrix, Result, Vec3};

/// Faces whose facets stay this far (mm) behind the outermost mesh point are not looked at: facets lie at most
/// 0.002 mm beside their surface.
const MARGIN: f64 = 0.01;

/// At most so many starts for the search of a farthest place.
const STARTS: usize = 12;

/// At most so many steps from one start to the farthest place.
const WALK: usize = 60;

/// The outermost place of the bodies in one direction, or the farthest one from a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extreme {
    /// Of `reach`: the place counted along the direction (length 1), from the origin. Of `farthest`: the distance. mm.
    pub distance: f64,
    /// A place of the exact body that has it.
    pub place: Vec3,
}

/// One body with what is computed once about it.
struct Part<'a> {
    body: &'a Body,
    topology: Topology,
    /// For each face and then each edge: the middle and the half size of a box around its mesh points or itself.
    faces: Vec<(Vec3, Vec3)>,
    edges: Vec<(Vec3, Vec3)>,
    /// The parameters at which each spline edge is looked at first; empty for other curves.
    samples: Vec<Vec<f64>>,
    /// For each face on a spline surface the samples of it.
    grids: Vec<Option<Grid>>,
}

/// One or several bodies, each where a matrix puts it, prepared for many questions about how far they reach. The
/// faces, edges and the convex hull of the mesh points are worked out once; a body that is placed twice, only once.
pub struct Reach<'a> {
    shapes: &'a Shapes,
    parts: Vec<Part<'a>>,
    placed: Vec<(usize, Matrix)>,
    /// The corners of the convex hull of all mesh points, placed. Only these can be outermost of the mesh.
    pub(super) points: Vec<Vec3>,
    /// The size of the whole, in mm: the diagonal of the box of the mesh points.
    pub(super) size: f64,
}

/// Whether both are the same thing in memory, not only equal. This stands alone because Rattle proves no address that
/// is taken inside a closure.
fn is_same<T>(one: &T, other: &T) -> bool {
    std::ptr::eq(one, other)
}

fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// The middle and half size of the box around some points.
fn middle(points: impl Iterator<Item = Vec3>) -> (Vec3, Vec3) {
    let b = super::super::Bounds::of(&points.collect::<Vec<_>>());
    (b.middle(), b.size() / 2.0)
}

impl<'a> Reach<'a> {
    /// The bodies where they are. A group without a triangle is refused.
    pub fn new(shapes: &'a Shapes, bodies: &[&'a Body]) -> Result<Reach<'a>> {
        let placed: Vec<(&Body, Matrix)> = bodies.iter().map(|&body| (body, Matrix::IDENTITY)).collect();
        Reach::placed(shapes, &placed)
    }

    /// The bodies, each moved, turned, mirrored or scaled by its matrix. A matrix that changes the shape of a body, or
    /// is not finite, is refused; so is a group without a triangle.
    pub fn placed(shapes: &'a Shapes, bodies: &[(&'a Body, Matrix)]) -> Result<Reach<'a>> {
        let mut parts: Vec<Part<'a>> = Vec::new();
        let mut placed = Vec::new();
        let mut points = Vec::new();
        for &(body, place) in bodies {
            if ![place.x, place.y, place.z, place.origin].iter().all(|&v| finite(v)) {
                return Err(Error::argument("a matrix is not finite"));
            }
            if place.even_scale().is_none() {
                return Err(Error::refused("the matrix changes the shape of the body"));
            }
            if body.mesh.triangles.is_empty() {
                continue;
            }
            super::super::check::check(&body.mesh)?;
            let at = match parts.iter().position(|part| is_same(part.body, body)) {
                Some(at) => at,
                None => {
                    parts.push(Part::new(shapes, body)?);
                    parts.len() - 1
                }
            };
            let mut used = vec![false; body.mesh.points.len()];
            for &corner in body.mesh.triangles.iter().flatten() {
                used[corner as usize] = true;
            }
            let own = body.mesh.points.iter().zip(&used).filter(|(_, used)| **used);
            points.extend(own.map(|(&p, _)| place.point(p)));
            placed.push((at, place));
        }
        if points.is_empty() {
            return Err(Error::refused("the body is empty"));
        }
        if !points.iter().all(|&p| finite(p)) {
            return Err(Error::argument("a place is not finite"));
        }
        let bounds = super::super::Bounds::of(&points);
        let size = bounds.size().length();
        let found = hull(&points)?;
        let points = found.corners.iter().map(|&i| points[i]).collect();
        Ok(Reach { shapes, parts, placed, points, size })
    }

    /// The outermost place in a direction of any length: the exact support function of the bodies, right to 2e-6 mm.
    /// The top of a spline face is climbed to by Newton's method from a net of the surface's own parameters, several
    /// places in each step of its knots, not from the facets; a bump narrower than that net can be missed.
    pub fn reach(&self, direction: Vec3) -> Result<Extreme> {
        let up = direction.unit().filter(|_| finite(direction));
        let up = up.ok_or_else(|| Error::argument("a direction needs a finite length above 0"))?;
        let mut best = Extreme { distance: f64::NEG_INFINITY, place: Vec3::ZERO };
        for &p in &self.points {
            let distance = up.dot(p);
            if distance > best.distance {
                best = Extreme { distance, place: p };
            }
        }
        let start = best.distance;
        for &(at, place) in &self.placed {
            let part = &self.parts[at];
            // The direction in the coordinates of the body, and how the distance continues from there.
            let own = Vec3::new(up.dot(place.x), up.dot(place.y), up.dot(place.z));
            let offset = up.dot(place.origin);
            let scale = own.length();
            let most = |&(middle, half): &(Vec3, Vec3)| {
                own.dot(middle) + own.x.abs() * half.x + own.y.abs() * half.y + own.z.abs() * half.z
            };
            let mut consider = |p: Vec3| {
                let world = place.point(p);
                let distance = up.dot(world);
                if distance > best.distance {
                    best = Extreme { distance, place: world };
                }
            };
            for (number, edge) in part.topology.edges.iter().enumerate() {
                if most(&part.edges[number]) + offset + MARGIN * scale > start {
                    consider(edge_top(&edge.curve, &part.samples[number], own));
                }
            }
            for number in 0..part.topology.faces.len() {
                if most(&part.faces[number]) + offset + MARGIN * scale <= start {
                    continue;
                }
                let surface = part.topology.faces[number].surface as usize;
                if self.shapes.surfaces.get(surface).is_some_and(Curved::is_curved) {
                    // How high a place has to lie, along `own`, to count.
                    let floor = start - offset;
                    let grid = part.grids[number].as_ref();
                    face_top(self.shapes, part.body, &part.topology, number, grid, own, floor, &mut consider)?;
                }
            }
        }
        Ok(best)
    }

    /// The exact box of the bodies along the axes of a frame, in coordinates of the frame: right to 2e-6 mm.
    pub fn box_along(&self, frame: &Frame) -> Result<super::super::Bounds> {
        frame.check().map_err(Error::argument)?;
        let mut limits = [0.0; 6];
        for (i, axis) in [frame.x, frame.y, frame.z].into_iter().enumerate() {
            let from = axis.dot(frame.origin);
            limits[2 * i] = -self.reach(-axis)?.distance - from;
            limits[2 * i + 1] = self.reach(axis)?.distance - from;
        }
        let [a, b, c, d, e, f] = limits;
        Ok(super::super::Bounds { min: Vec3::new(a, c, e), max: Vec3::new(b, d, f) })
    }

    /// The farthest place of the exact bodies from a point, and its distance.
    pub fn farthest(&self, from: Vec3) -> Result<Extreme> {
        if !finite(from) {
            return Err(Error::argument("a point that is not finite"));
        }
        self.farthest_from(from, &|v| v)
    }

    /// The farthest place from the line through `through` along `axis`, and its distance from the line.
    pub(super) fn farthest_from_line(&self, through: Vec3, axis: Vec3) -> Result<Extreme> {
        self.farthest_from(through, &|v| v - axis * v.dot(axis))
    }

    /// The farthest place when only `across(place - from)` counts, a projection that keeps lengths at most.
    fn farthest_from(&self, from: Vec3, across: &dyn Fn(Vec3) -> Vec3) -> Result<Extreme> {
        let distance = |p: Vec3| across(p - from).length();
        let far = self.points.iter().fold(0.0f64, |far, &p| far.max(distance(p)));
        // The farthest mesh points, one of each way from the point; a walk from each leads to the farthest place.
        let mut near: Vec<(f64, Vec3)> =
            self.points.iter().map(|&p| (distance(p), p)).filter(|(d, _)| *d >= far - MARGIN).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut starts: Vec<Vec3> = Vec::new();
        for (_, p) in near {
            let way = across(p - from);
            let new =
                |q: &Vec3| way.cross(across(*q - from)).length() > 0.2 * far * far || way.dot(across(*q - from)) < 0.0;
            if starts.iter().all(new) {
                starts.push(p);
                if starts.len() == STARTS {
                    break;
                }
            }
        }
        let mut best = Extreme { distance: 0.0, place: self.points[0] };
        for start in starts {
            let mut at = Extreme { distance: distance(start), place: start };
            for _ in 0..WALK {
                let way = across(at.place - from);
                if way.length() <= 0.0 {
                    break;
                }
                let next = self.reach(way)?.place;
                let reached = distance(next);
                if reached <= at.distance + 1e-12 * self.size {
                    break;
                }
                at = Extreme { distance: reached, place: next };
            }
            if at.distance > best.distance {
                best = at;
            }
        }
        Ok(best)
    }

    /// The directions that the faces and edges suggest: normals of flat faces and axes of round ones, turned with their
    /// bodies, at most so many.
    pub(super) fn hints(&self, most: usize) -> Vec<Vec3> {
        let mut found: Vec<(f64, Vec3)> = Vec::new();
        for &(at, place) in &self.placed {
            for face in &self.parts[at].topology.faces {
                let surface = self.shapes.surfaces.get(face.surface as usize);
                if let Some(axis) = surface.and_then(Curved::axis).and_then(|a| place.vector(a).unit()) {
                    found.push((face.area, axis));
                }
            }
            for edge in &self.parts[at].topology.edges {
                if let Curve::Line { direction, .. } = edge.curve.curve
                    && let Some(axis) = place.vector(direction).unit()
                {
                    found.push((edge.length * edge.length, axis));
                }
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut result: Vec<Vec3> = Vec::new();
        for (_, axis) in found {
            if result.iter().all(|other| other.cross(axis).length() > 1e-6) {
                result.push(axis);
                if result.len() == most {
                    break;
                }
            }
        }
        result
    }
}

impl<'a> Part<'a> {
    fn new(shapes: &Shapes, body: &'a Body) -> Result<Part<'a>> {
        let topology = topology(shapes, body)?;
        let points = &body.mesh.points;
        let faces = topology.faces.iter().map(|face| {
            let corners = face.triangles.iter().flat_map(|&t| body.mesh.triangles[t as usize]);
            middle(corners.map(|i| points[i as usize]))
        });
        let faces = faces.collect();
        let edges = topology.edges.iter().map(|edge| {
            let (low, high) = edge.curve.bounds();
            ((low + high) / 2.0, (high - low) / 2.0)
        });
        let edges = edges.collect();
        let samples = topology.edges.iter().map(|edge| match &edge.curve.curve {
            Curve::Spline(spline) => {
                let (from, to) = (edge.curve.start.min(edge.curve.end), edge.curve.start.max(edge.curve.end));
                let mut at: Vec<f64> = spline.facets(1e-3).into_iter().filter(|&t| from < t && t < to).collect();
                at.insert(0, from);
                at.push(to);
                at
            }
            _ => Vec::new(),
        });
        let samples = samples.collect();
        let grids = topology.faces.iter().map(|face| match shapes.surfaces.get(face.surface as usize) {
            Some(surface @ Surface::Spline(spline)) => {
                Some(Grid::new(spline, face.area, surface.area(spline.domain_u(), spline.domain_v())))
            }
            _ => None,
        });
        let grids = grids.collect();
        Ok(Part { body, topology, faces, edges, samples, grids })
    }
}
