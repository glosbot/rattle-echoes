// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What stands in a corner where three bevels meet: a flat face, nothing, or a soft patch.

use super::corner::End;
use super::cut::Cut;
use super::missing;
use super::path::Path;
use super::step::store;
use crate::BevelCorner;
use body::{Mesh, Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A tool for the corner, with whether it stands at an outer one. None where the bevels are only cut to each other.
pub(super) fn tip(
    shapes: &mut Shapes,
    topology: &Topology,
    cuts: &[Cut],
    ends: [End; 3],
    kind: BevelCorner,
) -> Result<Option<(bool, Mesh)>> {
    if kind == BevelCorner::Mitre {
        return Ok(None);
    }
    let corner = Corner::new(shapes, topology, cuts, ends)?;
    let flat = |k: usize| {
        let site = &cuts[ends[k].0].site;
        matches!(site.path, Path::Line(_)) && (0..2).all(|side| site.flat(shapes, topology, side))
    };
    let mesh = match (kind, (0..3).all(flat)) {
        (BevelCorner::Soft, true) => corner.soft(shapes)?,
        (BevelCorner::Soft, false) => return Err(missing("a soft corner of three bevels with a round face")),
        (_, true) => corner.flat(shapes)?,
        (_, false) => corner.beside_round(shapes)?,
    };
    Ok(Some((corner.outer, mesh)))
}

/// In place of the surface of what stands in the air or inside of the bevels. `step` puts a number for it.
pub(super) const AIR: u32 = u32::MAX;

struct Corner {
    outer: bool,
    /// Where the three edges meet.
    tip: Vec3,
    /// Where the bevels 0 and 1, 1 and 2, 2 and 0 meet on their common faces.
    points: [Vec3; 3],
    /// The surfaces of the bevels.
    sides: [u32; 3],
}

impl Corner {
    fn new(shapes: &Shapes, topology: &Topology, cuts: &[Cut], ends: [End; 3]) -> Result<Corner> {
        let site = |k: usize| &cuts[ends[k].0].site;
        let tip = site(0).path.point(site(0).ends[ends[0].1], site(0).at);
        let mut points = [tip; 3];
        for (point, [one, other]) in points.iter_mut().zip([[0, 1], [1, 2], [2, 0]]) {
            let shared = site(one).faces.iter().find(|face| site(other).faces.contains(face));
            let shared = *shared.ok_or_else(|| Error::broken("bevels of one corner have no common face"))?;
            let surface = &shapes.surfaces[topology.faces[shared as usize].surface as usize];
            *point = meeting([one, other].map(|k| (&cuts[ends[k].0], ends[k].1, shared)), surface)?;
        }
        Ok(Corner { outer: site(0).outer, tip, points, sides: [0, 1, 2].map(|k| cuts[ends[k].0].surface) })
    }

    /// The plane through the three points, with its normal out of the body.
    fn plane(&self) -> Result<Frame> {
        let [a, b, c] = self.points;
        let mut normal = (b - a).cross(c - a);
        if ((self.tip - a).dot(normal) > 0.0) != self.outer {
            normal = -normal;
        }
        Frame::new(a, normal, b - a).ok_or_else(|| Error::broken("the points of a corner are in one line"))
    }

    fn flat(&self, shapes: &mut Shapes) -> Result<Mesh> {
        let flat = shapes.number(Surface::Plane { frame: self.plane()? });
        let [a, b, c] = self.points;
        // Its other three sides lie inside of the bevels.
        let surfaces = vec![flat, self.sides[1], self.sides[2], self.sides[0]];
        let triangles = vec![[1, 2, 3], [0, 2, 1], [0, 3, 2], [0, 1, 3]];
        Ok(Mesh { points: vec![self.tip, a, b, c], triangles, surfaces })
    }

    /// The plane crosses round bevels in curves that lie a little beside the straight sides of its triangle. So the
    /// triangle is larger here. Beyond its corners there is nothing of what the bevels leave, and its other three sides
    /// stand outside of the body, or inside of it at an inner corner.
    fn beside_round(&self, shapes: &mut Shapes) -> Result<Mesh> {
        const LARGER: f64 = 0.25;
        let frame = self.plane()?;
        let flat = shapes.number(Surface::Plane { frame });
        let middle = (self.points[0] + self.points[1] + self.points[2]) / 3.0;
        let larger = |p: Vec3| p + (p - middle) * LARGER;
        let [a, b, c] = self.points.map(larger);
        let surfaces = vec![flat, self.sides[1], self.sides[2], self.sides[0]];
        let triangles = vec![[1, 2, 3], [0, 2, 1], [0, 3, 2], [0, 1, 3]];
        Ok(Mesh { points: vec![larger(larger(self.tip)), a, b, c], triangles, surfaces })
    }

    /// With M where the three bevels meet, and the three points A, B and C seen from there, the patch holds the places
    /// M + x·A + y·B + z·C with √x + √y + √z = 1. It touches each bevel along a parabola, and the sharp edge between two
    /// bevels runs out in one of the points. As a surface with two parameters it is
    /// (1 - t)²·A + t²·((1 - s)²·B + s²·C).
    fn soft(&self, shapes: &mut Shapes) -> Result<Mesh> {
        let normals = self.sides.map(|side| match &shapes.surfaces[side as usize] {
            Surface::Plane { frame } => Some(*frame),
            _ => None,
        });
        let [Some(p), Some(q), Some(r)] = normals else { return Err(Error::broken("a flat bevel has no plane")) };
        let across = [q.z.cross(r.z), r.z.cross(p.z), p.z.cross(q.z)];
        let space = p.z.dot(across[0]);
        if space.abs() < 1e-6 {
            return Err(missing("a soft corner of three bevels that lie almost along one line"));
        }
        let foot = [p, q, r].map(|plane| (plane.origin - self.tip).dot(plane.z));
        let top = self.tip + (across[0] * foot[0] + across[1] * foot[1] + across[2] * foot[2]) / space;
        let [a, b, c] = self.points;
        let surface = SplineSurface {
            degree_u: 2,
            degree_v: 2,
            knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            knots_v: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            points: vec![a, a, a, top, top, top, b, top, c],
            weights: Vec::new(),
        };
        let patch = shapes.number(Surface::Spline(Arc::new(surface.clone())));
        // The bevel 1 has the points 0 and 1, the bevel 2 the points 1 and 2, the bevel 0 the points 2 and 0
        for (ends, side) in [([a, b], 1), ([b, c], 2), ([c, a], 0)] {
            let curve = Spline {
                degree: 2,
                knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                points: vec![ends[0], top, ends[1]],
                weights: Vec::new(),
            };
            let curve = Segment { curve: Curve::Spline(curve.into()), start: 0.0, end: 1.0 };
            store(shapes, [patch, self.sides[side]], curve);
        }
        // Both second derivatives are twice such a length at most
        let size = self.points.iter().map(|p| (*p - top).length()).fold(0.0, f64::max);
        let count = (3.0 * size / DISTANCE).sqrt().ceil().clamp(4.0, 400.0) as usize;
        let part = |i: usize| i as f64 / count as f64;
        let mut mesh = Mesh { points: vec![self.tip, a], ..Mesh::default() };
        for i in 1..=count {
            mesh.points.extend((0..=count).map(|k| surface.point(part(i), part(k))));
        }
        let at = |i: usize, k: usize| if i == 0 { 1 } else { (2 + (i - 1) * (count + 1) + k) as u32 };
        let mut add = |triangle: [u32; 3], surface: u32| {
            mesh.triangles.push(triangle);
            mesh.surfaces.push(surface);
        };
        for i in 0..count {
            for k in 0..count {
                if i > 0 {
                    add([at(i, k), at(i + 1, k), at(i, k + 1)], patch);
                }
                add([at(i, k + 1), at(i + 1, k), at(i + 1, k + 1)], patch);
            }
            add([0, at(i + 1, 0), at(i, 0)], AIR);
            add([0, at(i, count), at(i + 1, count)], AIR);
            add([0, at(count, i + 1), at(count, i)], AIR);
        }
        Ok(mesh)
    }
}

/// Where two bevels meet on their common face, near the ends of their edges.
pub(super) fn meeting(both: [(&Cut, usize, u32); 2], surface: &Surface) -> Result<Vec3> {
    let far = || missing("a corner of three bevels that do not meet on a face between them");
    let lines = both.map(|(cut, end, face)| {
        let side = usize::from(cut.site.faces[1] == face);
        (&cut.site.path, cut.contact[side], cut.site.ends[end])
    });
    let [(one, q, mut s), (other, r, mut t)] = lines;
    for _ in 0..50 {
        let (a, b) = (one.point(s, q), other.point(t, r));
        let off = b - a;
        if off.length() < 1e-11 {
            return Ok(a);
        }
        let speed = |path: &Path, at: f64, q: num::Vec2| match path {
            Path::Line(_) => path.along(at),
            Path::Circle(_) => path.along(at) * q.x,
        };
        let (along, back) = (speed(one, s, q), speed(other, t, r));
        // The least squares of s·along - t·back = off
        let (x, y, z) = (along.dot(along), along.dot(back), back.dot(back));
        let space = x * z - y * y;
        if space < 1e-6 * x * z {
            return Err(far());
        }
        let (u, v) = (off.dot(along), off.dot(back));
        let (ds, dt) = ((u * z - v * y) / space, (u * y - v * x) / space);
        (s, t) = (s + ds, t + dt);
        if (ds * x.sqrt()).abs() + (dt * z.sqrt()).abs() < 1e-13 {
            let a = one.point(s, q);
            let near = (other.point(t, r) - a).length() < 1e-9 && surface.nearest(a).distance.abs() < 1e-9;
            return if near { Ok(a) } else { Err(far()) };
        }
    }
    Err(far())
}
