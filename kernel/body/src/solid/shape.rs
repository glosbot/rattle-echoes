// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One of the two bodies of an operation: its edges, how its points move, and their order along x.

use super::bounds::Bounds;
use crate::Mesh;
use num::Vec3;

pub const NONE: u32 = u32::MAX;

/// The first triangle runs from the first end to the second, the other one runs back. A border has no other one.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub ends: [u32; 2],
    pub triangles: [u32; 2],
}

/// The edges of a mesh, each once.
pub struct Edges {
    pub edges: Vec<Edge>,
    /// The edges of each triangle; edge k runs from corner k to corner k + 1.
    pub of: Vec<[u32; 3]>,
}

impl Edges {
    /// Or what is wrong: a mesh of numbers that are not finite, with an edge that is used twice in the same direction,
    /// or with a triangle that uses a corner twice.
    pub fn new(mesh: &Mesh) -> Result<Edges, String> {
        if mesh.surfaces.len() != mesh.triangles.len() {
            return Err(format!("{} triangles have {} surfaces", mesh.triangles.len(), mesh.surfaces.len()));
        }
        if let Some(i) = mesh.points.iter().position(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite())) {
            return Err(format!("point {i} is not finite"));
        }
        let mut degree = vec![0u32; mesh.points.len()];
        for (i, t) in mesh.triangles.iter().enumerate() {
            for &corner in t {
                if corner as usize >= mesh.points.len() {
                    return Err(format!("triangle {i} has a corner that is not there"));
                }
                degree[corner as usize] += 1;
            }
            if t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
                return Err(format!("triangle {i} uses a corner twice"));
            }
        }
        // Each edge is kept at the end that has fewer triangles, so that the middle of a fan costs nothing. The edges of
        // one end stand side by side: the other end and the number.
        let home = |from: u32, to: u32| {
            let (a, b) = (degree[from as usize], degree[to as usize]);
            if a < b || a == b && from < to { (from, to) } else { (to, from) }
        };
        let mut start = vec![0u32; mesh.points.len() + 1];
        for t in &mesh.triangles {
            for k in 0..3 {
                start[home(t[k], t[(k + 1) % 3]).0 as usize + 1] += 1;
            }
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut kept = vec![(NONE, NONE); 3 * mesh.triangles.len()];
        let mut edges: Vec<Edge> = Vec::with_capacity(mesh.triangles.len() * 3 / 2);
        let mut of = Vec::with_capacity(mesh.triangles.len());
        for (i, t) in mesh.triangles.iter().enumerate() {
            let mut own = [NONE; 3];
            for k in 0..3 {
                let (from, to) = (t[k], t[(k + 1) % 3]);
                let (home, other) = home(from, to);
                // There is a free place for each side of a triangle, so one is left when the edge is new.
                let places = &mut kept[start[home as usize] as usize..start[home as usize + 1] as usize];
                let Some(place) = places.iter_mut().find(|place| place.0 == other || place.1 == NONE) else {
                    return Err(format!("the edge from point {from} to point {to} is used more than once"));
                };
                if place.1 == NONE {
                    *place = (other, edges.len() as u32);
                    edges.push(Edge { ends: [from, to], triangles: [i as u32, NONE] });
                } else {
                    let edge = &mut edges[place.1 as usize];
                    if edge.ends[0] == from || edge.triangles[1] != NONE {
                        return Err(format!("the edge from point {from} to point {to} is used more than once"));
                    }
                    edge.triangles[1] = i as u32;
                }
                own[k] = place.1;
            }
            of.push(own);
        }
        Ok(Edges { edges, of })
    }

    /// The first edge with a triangle on one side only.
    pub fn border(&self) -> Option<Edge> {
        self.edges.iter().find(|edge| edge.triangles[1] == NONE).copied()
    }
}

/// A point of a body as the decisions see it.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub point: Vec3,
    pub motion: Vec3,
    /// Its place in the order along x, see `keys`.
    pub key: u32,
}

pub struct Shape<'a> {
    pub mesh: &'a Mesh,
    pub edges: Edges,
    pub bounds: Bounds,
    /// The least height with which a triangle has a normal.
    least: f64,
    /// Where each point would go if the body grew or shrank by an infinitely small amount.
    pub motion: Vec<Vec3>,
    pub key: Vec<u32>,
}

impl<'a> Shape<'a> {
    pub fn new(mesh: &'a Mesh, tolerance: f64) -> Result<Shape<'a>, String> {
        let edges = Edges::new(mesh)?;
        let bounds = Bounds::of(&mesh.points);
        // A normal is as wrong as the points are rounded, divided by the triangle's height. Across the whole body that
        // must stay below the tolerance.
        let far = [bounds.low, bounds.high].iter().fold(0.0, |far: f64, p| far.max(p.length()));
        let least = 2.0 * f64::EPSILON * far * (bounds.high - bounds.low).length() / tolerance;
        let motion = vec![Vec3::ZERO; mesh.points.len()];
        let key = vec![0; mesh.points.len()];
        Ok(Shape { mesh, edges, bounds, least, motion, key })
    }

    /// The unit normal of a triangle; zero where it is so thin that rounding decides where it looks.
    pub fn normal(&self, triangle: u32) -> Vec3 {
        let t = self.points_of(triangle);
        let longest = (0..3).map(|k| (t[(k + 1) % 3] - t[k]).length()).fold(0.0, f64::max);
        let height = (t[1] - t[0]).cross(t[2] - t[0]).length() / longest;
        if height > self.least { normal(&t) } else { Vec3::ZERO }
    }

    pub fn corner(&self, point: u32) -> Corner {
        let i = point as usize;
        Corner { point: self.mesh.points[i], motion: self.motion[i], key: self.key[i] }
    }

    pub fn corners(&self, triangle: u32) -> [Corner; 3] {
        self.mesh.triangles[triangle as usize].map(|i| self.corner(i))
    }

    pub fn points_of(&self, triangle: u32) -> [Vec3; 3] {
        self.mesh.triangles[triangle as usize].map(|i| self.mesh.points[i as usize])
    }

    /// Does triangle `t` run along its edge k from the edge's first end to its second?
    pub fn forward(&self, t: u32, k: usize) -> bool {
        self.edges.edges[self.edges.of[t as usize][k] as usize].triangles[0] == t
    }

    /// Lets the body grow (`amount` 1) or shrink (-1): every point goes to the outer side of all its triangles.
    ///
    /// Only the points of triangles that come near the other body need it. A tiny common move on top settles what the
    /// growing leaves open.
    pub fn grow(&mut self, amount: f64, near: &Bounds) {
        let mut start = vec![0u32; self.mesh.points.len() + 1];
        let mut wanted = vec![false; self.mesh.points.len()];
        for t in &self.mesh.triangles {
            if Bounds::of(&t.map(|i| self.mesh.points[i as usize])).meets(near) {
                for &i in t {
                    wanted[i as usize] = true;
                }
            }
        }
        for t in &self.mesh.triangles {
            for &i in t {
                start[i as usize + 1] += wanted[i as usize] as u32;
            }
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut end = start.clone();
        let mut around = vec![Vec3::ZERO; start[start.len() - 1] as usize];
        for (own, t) in self.mesh.triangles.iter().enumerate() {
            if !t.iter().any(|&i| wanted[i as usize]) {
                continue;
            }
            let normal = self.normal(own as u32);
            for &i in t {
                if wanted[i as usize] && normal != Vec3::ZERO {
                    around[end[i as usize] as usize] = normal;
                    end[i as usize] += 1;
                }
            }
        }
        for i in 0..self.motion.len() {
            let normals = &around[start[i] as usize..end[i] as usize];
            self.motion[i] = outward(normals) * amount + Vec3::new(0.000_577, 0.000_331, 0.000_746);
        }
    }
}

/// The direction of length 1 whose smallest part along one of these normals is largest, or nearly so.
///
/// It is the direction of the point nearest to 0 among all mixtures of the normals. Each step goes towards the normal
/// that is worst off, as far as that brings the mixture nearer to 0. Where faces look in opposite directions, 0 itself
/// is a mixture and there is no such direction; the best one is good enough then, because what remains between two
/// faces in the same place cancels out later.
fn outward(normals: &[Vec3]) -> Vec3 {
    let Some(&first) = normals.first() else {
        return Vec3::ZERO;
    };
    let mut mixture = first;
    let mut best = (f64::NEG_INFINITY, first);
    for _ in 0..60 {
        let Some(direction) = mixture.unit() else {
            break;
        };
        let mut worst = (f64::INFINITY, first);
        for &normal in normals {
            let part = normal.dot(direction);
            if part < worst.0 {
                worst = (part, normal);
            }
        }
        if worst.0 > best.0 {
            best = (worst.0, direction);
        }
        if worst.0 > 0.9 * mixture.length() {
            break;
        }
        let way = worst.1 - mixture;
        mixture = mixture + way * (-mixture.dot(way) / way.dot(way)).clamp(0.0, 1.0);
    }
    best.1
}

/// The unit normal of a triangle, or zero.
pub fn normal(t: &[Vec3; 3]) -> Vec3 {
    (t[1] - t[0]).cross(t[2] - t[0]).unit().unwrap_or(Vec3::ZERO)
}

/// Gives every point of both bodies its place along x: three numbers per different x. Points of the second body get
/// the middle one, points of the first the one below or above it, because their motion decides when x is the same.
/// Closer than a fraction of the tolerance counts as the same, so noise in the last digits decides nothing.
pub fn keys(p: &mut Shape, q: &mut Shape, tolerance: f64) {
    let low = p.bounds.low.x.max(q.bounds.low.x) - 4.0 * tolerance;
    let high = p.bounds.high.x.min(q.bounds.high.x) + 4.0 * tolerance;
    let count = p.mesh.points.len();
    let mut order: Vec<(f64, u32)> = Vec::new();
    for (i, point) in p.mesh.points.iter().chain(&q.mesh.points).enumerate() {
        // Only one of the bodies has points below the common range, and only one has points above it.
        let place = if point.x < low {
            0
        } else if point.x > high {
            NONE
        } else {
            order.push((point.x, i as u32));
            continue;
        };
        if i < count { p.key[i] = place } else { q.key[i - count] = place }
    }
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut place = 1u32;
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && order[end].0 - order[end - 1].0 <= 0.25 * tolerance {
            end += 1;
        }
        // Too many neighbours in a row: cut the chain at its widest gap until each piece is narrow enough.
        while order[end - 1].0 - order[start].0 > tolerance {
            let mut widest = start + 1;
            for i in start + 1..end {
                if order[i].0 - order[i - 1].0 > order[widest].0 - order[widest - 1].0 {
                    widest = i;
                }
            }
            end = widest;
        }
        for &(_, i) in &order[start..end] {
            let i = i as usize;
            if i < count {
                p.key[i] = 3 * place + if p.motion[i].x > 0.0 { 2 } else { 0 };
            } else {
                q.key[i - count] = 3 * place + 1;
            }
        }
        place += 1;
        start = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outward_leaves_every_face() {
        let smallest = |normals: &[Vec3]| {
            let direction = outward(normals);
            normals.iter().map(|normal| normal.dot(direction)).fold(1.0, f64::min)
        };
        assert!(smallest(&[Vec3::X, Vec3::Y, -Vec3::Z]) > 0.5);
        // The tip of a wedge of one degree, with a side.
        let (s, c) = 1f64.to_radians().sin_cos();
        assert!(smallest(&[-Vec3::Z, Vec3::new(0.0, s, c), Vec3::X, -Vec3::Z]) > 0.007);
    }
}
