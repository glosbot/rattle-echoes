// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outside of what lies between a ball at rest and the faces: a cone from its centre, cut off by a plane at each
//! face. At a flat face that is the face itself. At a round one it is a plane a little beyond the face.

use super::super::{MARGIN, missing};
use super::centre::Skins;
use body::Mesh;
use geom::Frame;
use num::{Error, Result, Vec3};

/// All places are counted from the centre of the ball.
pub(super) struct Hull {
    /// The sides of the cone, each with the way out: side `k` lies along edge `k`.
    sides: Vec<Vec3>,
    /// The ways to the faces and how far the planes across them are.
    caps: Vec<(Vec3, f64)>,
    corners: Vec<Vec3>,
}

/// Two places nearer than this are one.
const NEAR: f64 = 1e-9;

impl Hull {
    pub fn new(skins: &Skins, centre: Vec3, radius: f64, ways: &[Vec3]) -> Result<Hull> {
        /// A plane beyond a round face is moved so many times at most until all of the face is behind it.
        const TRIES: u32 = 30;
        let count = ways.len();
        let mut sides = Vec::new();
        for k in 0..count {
            let side = ways[k].cross(ways[(k + count - 1) % count]).unit();
            sides.push(side.ok_or_else(|| Error::broken("a ball touches two faces at the same place"))?);
        }
        let caps = (0..count).map(|k| (ways[k], radius + if skins.is_flat(k) { 0.0 } else { MARGIN })).collect();
        let mut hull = Hull { sides, caps, corners: Vec::new() };
        for _ in 0..TRIES {
            hull.corners = hull.meet();
            let mut moved = false;
            for k in (0..count).filter(|k| !skins.is_flat(*k)) {
                let at_face = hull.on(hull.caps[k].0, hull.caps[k].1);
                // Beyond the face, on the side away from the ball
                let ball = skins.off(k, centre).signum();
                let least = at_face.iter().map(|p| -ball * skins.off(k, centre + *p)).fold(f64::MAX, f64::min);
                if least < 0.5 * MARGIN {
                    hull.caps[k].1 += MARGIN - least;
                    moved = true;
                }
            }
            if !moved {
                return Ok(hull);
            }
        }
        Err(missing("a corner of roundings beside a face that bends away from its ball too far"))
    }

    /// All places where three of the planes cross and that lie behind all others.
    fn meet(&self) -> Vec<Vec3> {
        let planes: Vec<(Vec3, f64)> =
            self.sides.iter().map(|side| (*side, 0.0)).chain(self.caps.iter().copied()).collect();
        let mut found: Vec<Vec3> = Vec::new();
        for (i, a) in planes.iter().enumerate() {
            for (j, b) in planes.iter().enumerate().skip(i + 1) {
                for c in &planes[j + 1..] {
                    let whole = a.0.dot(b.0.cross(c.0));
                    if whole.abs() < 1e-9 {
                        continue;
                    }
                    let p = (b.0.cross(c.0) * a.1 + c.0.cross(a.0) * b.1 + a.0.cross(b.0) * c.1) * (1.0 / whole);
                    let behind = planes.iter().all(|plane| plane.0.dot(p) <= plane.1 + NEAR);
                    if behind && p.length() > NEAR && found.iter().all(|q| (*q - p).length() > 10.0 * NEAR) {
                        found.push(p);
                    }
                }
            }
        }
        found
    }

    /// The corners in one of the planes.
    fn on(&self, way: Vec3, off: f64) -> Vec<Vec3> {
        self.corners.iter().copied().filter(|p| (way.dot(*p) - off).abs() < 10.0 * NEAR).collect()
    }

    /// Does a place lie inside, farther than this from all sides?
    pub fn holds(&self, p: Vec3, near: f64) -> bool {
        self.sides.iter().all(|side| side.dot(p) < -near) && self.caps.iter().all(|(way, off)| way.dot(p) < *off + 1e-6)
    }

    /// Closes the mesh around the part of the ball that is in it already. `ring` are the numbers of its points along the
    /// arc across each edge.
    pub fn close(&self, centre: Vec3, ring: &[Vec<u32>], surfaces: &[u32], air: u32, mesh: &mut Mesh) {
        let mut numbers: Vec<(Vec3, u32)> =
            ring.iter().flatten().map(|number| (mesh.points[*number as usize] - centre, *number)).collect();
        let mut number = |mesh: &mut Mesh, p: Vec3| {
            if let Some((_, known)) = numbers.iter().find(|(q, _)| (*q - p).length() < 1e-7) {
                return *known;
            }
            let new = mesh.points.len() as u32;
            mesh.points.push(centre + p);
            numbers.push((p, new));
            new
        };
        let count = self.caps.len();
        for k in 0..count {
            let (from, to) = (self.caps[(k + count - 1) % count].0, self.caps[k].0);
            let up = from.cross(to).unit().unwrap_or(to);
            let across = up.cross(from);
            let angle = |p: Vec3| p.dot(across).atan2(p.dot(from));
            let mut far = self.on(self.sides[k], 0.0);
            far.sort_by(|a, b| angle(*a).total_cmp(&angle(*b)));
            let far: Vec<(f64, u32)> = far.into_iter().map(|p| (angle(p), number(mesh, p))).collect();
            let near: Vec<(f64, u32)> =
                ring[k].iter().map(|at| (angle(mesh.points[*at as usize] - centre), *at)).collect();
            let (mut i, mut j) = (0, 0);
            while i + 1 < near.len() || j + 1 < far.len() {
                let first =
                    j + 1 == far.len() || i + 1 < near.len() && near[i].0 + near[i + 1].0 <= far[j].0 + far[j + 1].0;
                let triangle = if first {
                    i += 1;
                    [near[i - 1].1, near[i].1, far[j].1]
                } else {
                    j += 1;
                    [near[i].1, far[j].1, far[j - 1].1]
                };
                add(mesh, triangle, air);
            }
        }
        for (k, (way, off)) in self.caps.iter().enumerate() {
            let mut corners = self.on(*way, *off);
            let middle = corners.iter().fold(Vec3::ZERO, |sum, p| sum + *p) * (1.0 / corners.len() as f64);
            let frame = Frame::around(middle, *way).unwrap_or(Frame::WORLD);
            let angle = |p: &Vec3| (*p - middle).dot(frame.y).atan2((*p - middle).dot(frame.x));
            corners.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
            let all: Vec<u32> = corners.into_iter().map(|p| number(mesh, p)).collect();
            for pair in all[1..].windows(2) {
                add(mesh, [all[0], pair[0], pair[1]], surfaces[k]);
            }
        }
    }
}

/// Adds a triangle that has three different corners.
fn add(mesh: &mut Mesh, triangle: [u32; 3], surface: u32) {
    let [a, b, c] = triangle;
    if a != b && b != c && c != a {
        mesh.triangles.push(triangle);
        mesh.surfaces.push(surface);
    }
}
