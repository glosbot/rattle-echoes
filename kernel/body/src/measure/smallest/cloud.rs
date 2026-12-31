// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A few points of the bodies that stand for them in a search, with the faces and edges of their convex hull.

use super::hull::{Hull, hull};
use super::support::Reach;
use num::{Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// A hull with more corners than this is thinned to those that lie outermost in `WAYS` directions.
const CORNERS: usize = 500;
const WAYS: usize = 700;

/// How far a search is sure of being the best there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The answer meets a proven lower bound: nothing can be smaller by more than 1e-6 of it.
    Proven,
    /// Every way in which a smallest box can rest on the edges of the convex hull has been tried (O'Rourke 1985), each
    /// family of places sampled and then narrowed down. No proof, but no known body misses its smallest box this way.
    EveryEdge,
    /// Searched from many starts. Nothing proves that no smaller one exists.
    Searched,
}

/// `count` directions spread evenly over the sphere, or over the half with z above 0 (a Fibonacci lattice).
pub(super) fn spread(count: usize, half: bool) -> impl Iterator<Item = Vec3> {
    let golden = PI * (3.0 - 5.0f64.sqrt());
    (0..count).map(move |i| {
        let step = (i as f64 + 0.5) / count as f64;
        let z = if half { step } else { 1.0 - 2.0 * step };
        let (sin, cos) = (golden * i as f64).sin_cos();
        let out = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(out * cos, out * sin, z)
    })
}

/// `v` turned about the axis of length 1 by the angle.
pub(super) fn turned(v: Vec3, axis: Vec3, angle: f64) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    v * cos + axis.cross(v) * sin + axis * (axis.dot(v) * (1.0 - cos))
}

/// Two directions of length 1 at right angles to `n` and each other, with `n` right-handed.
pub(super) fn across(n: Vec3) -> (Vec3, Vec3) {
    let other = if n.x.abs() < 0.6 { Vec3::X } else { Vec3::Y };
    let u = other.cross(n).unit().unwrap_or(Vec3::Z);
    (u, n.cross(u))
}

pub(super) struct Cloud {
    pub points: Vec<Vec3>,
    /// The normals (length 1, outwards) of the faces of their hull with the areas, the largest first.
    pub normals: Vec<(Vec3, f64)>,
    /// The directions (length 1) of the edges of the hull at which it bends.
    pub edges: Vec<Vec3>,
    /// The volume and area of the hull: no box or cylinder around the bodies is smaller.
    pub volume: f64,
    pub area: f64,
}

impl Cloud {
    /// The cloud of the bodies, with their exact outermost places along the directions that they suggest.
    pub fn new(reach: &Reach) -> Result<Cloud> {
        let mut points = reach.points.clone();
        let mut hints = reach.hints(24);
        hints.extend([Vec3::X, Vec3::Y, Vec3::Z]);
        let mut extra = Vec::new();
        for way in hints.iter().flat_map(|&h| [h, -h]) {
            extra.push(reach.reach(way)?.place);
        }
        if points.len() > CORNERS {
            let mut keep = vec![false; points.len()];
            for way in spread(WAYS, false).chain(hints.iter().flat_map(|&h| [h, -h])) {
                let mut best = (0, f64::NEG_INFINITY);
                for (i, &p) in points.iter().enumerate() {
                    if way.dot(p) > best.1 {
                        best = (i, way.dot(p));
                    }
                }
                keep[best.0] = true;
            }
            points = points.iter().zip(keep).filter(|(_, keep)| *keep).map(|(&p, _)| p).collect();
        }
        points.extend(extra);
        let mut cloud = Cloud { points, normals: Vec::new(), edges: Vec::new(), volume: 0.0, area: 0.0 };
        cloud.refresh()?;
        Ok(cloud)
    }

    /// Takes in places that stick out. `true` when one of them was new.
    pub fn add(&mut self, places: &[Vec3], near: f64) -> Result<bool> {
        let mut new = false;
        for &p in places {
            if self.points.iter().all(|&q| (p - q).length() > near) {
                self.points.push(p);
                new = true;
            }
        }
        if new {
            self.refresh()?;
        }
        Ok(new)
    }

    /// Works out the hull again, and keeps only its corners.
    fn refresh(&mut self) -> Result<()> {
        let Hull { corners, faces } = hull(&self.points)?;
        let mut number = vec![0; self.points.len()];
        for (new, &old) in corners.iter().enumerate() {
            number[old] = new;
        }
        self.points = corners.iter().map(|&i| self.points[i]).collect();
        self.normals.clear();
        self.edges.clear();
        (self.volume, self.area) = (0.0, 0.0);
        let base = self.points[0];
        let mut sides: BTreeMap<(usize, usize), Vec3> = BTreeMap::new();
        for face in &faces {
            let [a, b, c] = face.map(|i| self.points[number[i]]);
            let cross = (b - a).cross(c - a);
            let twice = cross.length();
            self.volume += (a - base).dot(cross) / 6.0;
            self.area += twice / 2.0;
            let Some(normal) = cross.unit() else { continue };
            self.normals.push((normal, twice / 2.0));
            for k in 0..3 {
                let (from, to) = (number[face[k]], number[face[(k + 1) % 3]]);
                if let Some(other) = sides.insert((from.min(to), from.max(to)), normal)
                    && other.cross(normal).length() > 1e-7
                    && let Some(along) = (self.points[to] - self.points[from]).unit()
                {
                    self.edges.push(along);
                }
            }
        }
        self.normals.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(())
    }

    /// The directions of the faces and the hints, without near repeats (one degree), at most so many.
    pub fn ways(&self, hints: &[Vec3], most: usize) -> Vec<Vec3> {
        let mut result: Vec<Vec3> = Vec::new();
        for way in hints.iter().copied().chain(self.normals.iter().map(|n| n.0)) {
            if result.len() == most {
                break;
            }
            if result.iter().all(|&other| other.cross(way).length() > 0.017) {
                result.push(way);
            }
        }
        result
    }
}
