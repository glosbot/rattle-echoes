// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a quick view takes: triangles and the sides of them that are edges.

use crate::hidden::Kind;
use body::{Body, Coarse, Shapes, light, topology};
use num::{Error, Result, Vec3};
use std::collections::HashMap;

/// Two faces of a body that meet with a larger angle than this, in radians, have a sharp edge: 1 degree.
const SHARP: f64 = std::f64::consts::PI / 180.0;

/// Three corners whose triangle is this flat, as a part of the square of its longest side, lie on a line.
const FLAT: f64 = 1e-12;

/// A side of triangles that is drawn whatever way it is seen from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickEdge {
    /// Two numbers of points.
    pub ends: [u32; 2],
    /// Sharp or smooth. Outlines are found by the view itself.
    pub kind: Kind,
}

/// One body as a quick view takes it. Triangles that touch name the same points; their corners go counter-clockwise
/// seen from outside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickBody {
    /// The corners, in millimetres.
    pub points: Vec<Vec3>,
    /// Three numbers of points each.
    pub triangles: Vec<[u32; 3]>,
    /// The edges, sharp and smooth, each side once.
    pub edges: Vec<QuickEdge>,
}

/// A side: its two points, and the triangles beside it.
type Side = ([u32; 2], Vec<(u32, bool)>);

/// The sides of triangles: for each pair of points (the smaller number first) the triangles beside it, each with
/// whether it runs from the smaller number to the larger one.
fn sides(triangles: &[[u32; 3]]) -> Vec<Side> {
    let mut all: Vec<([u32; 2], u32, bool)> = Vec::with_capacity(3 * triangles.len());
    for (t, corners) in (0u32..).zip(triangles) {
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            all.push(([a.min(b), a.max(b)], t, a < b));
        }
    }
    all.sort_unstable();
    let runs = all.chunk_by(|a, b| a.0 == b.0);
    runs.map(|run| (run[0].0, run.iter().map(|&(_, t, way)| (t, way)).collect())).collect()
}

impl QuickBody {
    /// Triangles of any origin, such as a scanned or an STL mesh. Points in the very same place are one. A side is a
    /// sharp edge when the normals of its two triangles are more than `angle` radians apart, when only one triangle
    /// has it (a free border) and when more than two have it. A triangle that names a place twice is left out; it
    /// covers nothing and its neighbours share its sides. An argument for a number that is not finite, a point that is
    /// not there, an angle outside of 0 to π, and a triangle of three different places on one line.
    pub fn from_triangles(points: &[Vec3], triangles: &[[u32; 3]], angle: f64) -> Result<QuickBody> {
        if !(0.0..=std::f64::consts::PI).contains(&angle) {
            return Err(Error::argument("the angle of an edge is between 0 and 180 degrees"));
        }
        let mut body = QuickBody::default();
        let mut places: HashMap<[u64; 3], u32> = HashMap::with_capacity(points.len());
        let mut number = Vec::with_capacity(points.len());
        for &p in points {
            if !p.is_finite() {
                return Err(Error::argument("a point of a mesh is not a number"));
            }
            // Adding zero turns -0 into 0
            let key = [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits());
            number.push(*places.entry(key).or_insert_with(|| {
                body.points.push(p);
                body.points.len() as u32 - 1
            }));
        }
        let mut normals = Vec::with_capacity(triangles.len());
        for (n, t) in triangles.iter().enumerate() {
            let found = t.map(|i| number.get(i as usize).copied());
            let [Some(a), Some(b), Some(c)] = found else {
                return Err(Error::argument(format!("triangle {n} names a point that is not there")));
            };
            if a == b || b == c || c == a {
                continue;
            }
            let [p, q, r] = [a, b, c].map(|i| body.points[i as usize]);
            let normal = (q - p).cross(r - p);
            let long = [q - p, r - q, p - r].map(|way| way.dot(way)).into_iter().fold(0.0, f64::max);
            let flat = normal.length() <= FLAT * long;
            let Some(unit) = normal.unit().filter(|_| !flat) else {
                return Err(Error::argument(format!("triangle {n} has no area")));
            };
            body.triangles.push([a, b, c]);
            normals.push(unit);
        }
        if body.triangles.is_empty() {
            return Ok(body);
        }
        for (ends, beside) in sides(&body.triangles) {
            let sharp = match beside[..] {
                [(t, way), (u, other)] => {
                    // Two that run the same way along their side look to opposite sides of the mesh
                    let turned = if way == other { -1.0 } else { 1.0 };
                    let (a, b) = (normals[t as usize], normals[u as usize] * turned);
                    a.cross(b).length().atan2(a.dot(b)) > angle
                }
                _ => true,
            };
            if sharp {
                body.edges.push(QuickEdge { ends, kind: Kind::Sharp });
            }
        }
        Ok(body)
    }

    /// The triangles of a body of the kernel, with the sides between different surfaces as edges: sharp where the exact
    /// normals are more than 1 degree apart, else smooth. `coarse` makes the mesh coarser first (see [`body::light`]),
    /// which is much quicker: the mesh of a body is within 0.002 mm of its surfaces, which no picture needs.
    pub fn from_body(shapes: &Shapes, body: &Body, coarse: Option<&Coarse>) -> Result<QuickBody> {
        if body.mesh.triangles.is_empty() {
            return Ok(QuickBody::default());
        }
        let asked = coarse.copied().unwrap_or(Coarse { distance: 0.0, angle: 0.0, normals: 0.0 });
        let usable = |x: f64| x >= 0.0 && x.is_finite();
        if !(usable(asked.distance) && usable(asked.angle) && usable(asked.normals)) {
            return Err(Error::argument("a coarse mesh needs a distance and angles that are not below 0"));
        }
        let parts = topology(shapes, body)?;
        let light = light(shapes, body, &parts, &asked)?;
        let light = light.ok_or_else(|| Error::broken("the faces of a body do not fit its mesh"))?;
        // Neighbouring faces have points of their own in the same place; the mesh of the body has one
        let mut number = vec![u32::MAX; body.mesh.points.len()];
        let mut out = QuickBody::default();
        for seen in &light.points {
            let at = &mut number[seen.point as usize];
            if *at == u32::MAX {
                *at = out.points.len() as u32;
                out.points.push(body.mesh.points[seen.point as usize]);
            }
        }
        let welded = |corner: u32| number[light.points[corner as usize].point as usize];
        out.triangles = light.triangles.iter().map(|t| t.map(welded)).collect();
        for (ends, beside) in sides(&out.triangles) {
            let kind = match beside[..] {
                [(t, _), (u, _)] => {
                    let surface = |t: u32| {
                        let face = light.points[light.triangles[t as usize][0] as usize].face;
                        parts.faces[face as usize].surface
                    };
                    if surface(t) == surface(u) {
                        continue;
                    }
                    let normal = |t: u32, point: u32| {
                        let corners = light.triangles[t as usize].into_iter();
                        let mut at = corners.filter(|&c| welded(c) == point);
                        at.next().map(|c| light.points[c as usize].normal)
                    };
                    let apart = |point: u32| match (normal(t, point), normal(u, point)) {
                        (Some(a), Some(b)) => a.cross(b).length().atan2(a.dot(b)),
                        _ => 0.0,
                    };
                    if apart(ends[0]).max(apart(ends[1])) > SHARP { Kind::Sharp } else { Kind::Smooth }
                }
                _ => Kind::Sharp,
            };
            out.edges.push(QuickEdge { ends, kind });
        }
        Ok(out)
    }

    /// Refuses points that are not numbers and numbers of points that are not there.
    pub(super) fn check(&self) -> Result<()> {
        let count = self.points.len();
        let there = |i: &u32| (*i as usize) < count;
        if !self.triangles.iter().all(|t| t.iter().all(there)) || !self.edges.iter().all(|e| e.ends.iter().all(there)) {
            return Err(Error::argument("a body names a point that it has not"));
        }
        if !self.points.iter().all(|p| p.is_finite()) {
            return Err(Error::argument("a point of a body is not a number"));
        }
        Ok(())
    }
}

/// The sides of a body that are drawn in a view: its edges, and the outlines. `carried` are its points on the drawing.
pub(super) fn drawn(body: &QuickBody, carried: &[Vec3], tolerance: f64) -> Vec<QuickEdge> {
    // Twice the area on the drawing with the sign of the way around, and the longest side
    let seen: Vec<(f64, f64)> = body
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| carried[i as usize]);
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            let long = [(a, b), (b, c), (c, a)].map(|(p, q)| (q.x - p.x).hypot(q.y - p.y));
            (area, long.into_iter().fold(0.0, f64::max))
        })
        .collect();
    let mut named: HashMap<[u32; 2], Kind> = HashMap::with_capacity(body.edges.len());
    for edge in &body.edges {
        let [a, b] = edge.ends;
        let kind = named.entry([a.min(b), a.max(b)]).or_insert(edge.kind);
        *kind = (*kind).min(edge.kind);
    }
    let mut found = Vec::new();
    for (ends, beside) in sides(&body.triangles) {
        let [(t, way), (u, other)] = beside[..] else { continue };
        // A triangle that has no area in space says nothing about the side of the body
        let empty = |t: u32| {
            let [a, b, c] = body.triangles[t as usize].map(|i| body.points[i as usize]);
            (b - a).cross(c - a).length() == 0.0
        };
        if empty(t) || empty(u) {
            continue;
        }
        let front = |t: u32, turned: bool| {
            let (area, long) = seen[t as usize];
            let area = if turned { -area } else { area };
            area > tolerance * long
        };
        if front(t, false) != front(u, way == other) && named.get(&ends) != Some(&Kind::Sharp) {
            named.insert(ends, Kind::Outline);
        }
    }
    found.extend(named.into_iter().map(|(ends, kind)| QuickEdge { ends, kind }));
    // Same input, same lines: a table has no order of its own
    found.sort_unstable_by_key(|edge| edge.ends);
    found
}
