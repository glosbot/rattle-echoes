// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cage: points and faces with any number of corners, and which edges and points stay sharp.

use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;

/// The highest finite sharpness of an edge or a point. Each step of one costs four times as many pieces of surface; what
/// has to be sharper than this is as good as sharp for ever: `f64::INFINITY`.
pub const SHARPEST: f64 = 8.0;

/// The farthest a point of a cage or of a shape may lie from the origin along an axis, in millimetres: 1000 km. Farther out
/// sums and products of places lose all accuracy, and from 1e154 on their squares are no numbers any more.
pub(crate) const FAR: f64 = 1e9;

/// Whether a place lies no farther than `FAR` from the origin. False for one that is not a number.
pub(crate) fn near_enough(p: Vec3) -> bool {
    p.x.abs() <= FAR && p.y.abs() <= FAR && p.z.abs() <= FAR
}

/// A cage of points and faces. A smooth surface hangs in it, see [`crate::smooth`].
///
/// The surface is the one of E. Catmull and J. Clark (1978), with the sharp edges of T. DeRose, M. Kass and T. Truong
/// (1998). It is a cubic spline surface wherever four faces with four corners meet in each point.
///
/// A cage may be open. Its rim gives a smooth border, a cubic spline of the points of the rim alone; the points of the rim
/// that are in `corners` stay corners of the surface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cage {
    /// In millimetres.
    pub points: Vec<Vec3>,
    /// The numbers of three or more points each, counter-clockwise as seen from outside.
    pub faces: Vec<Vec<u32>>,
    /// How sharp an edge is, by the numbers of its two points, the smaller one first. An edge that is not here is smooth.
    /// With 1, 2, 3 it is a rounding that gets smaller and smaller, and with `f64::INFINITY` a real edge.
    pub creases: BTreeMap<[u32; 2], f64>,
    /// How sharp a point is, in the same way. With `f64::INFINITY` the surface goes through the point.
    pub corners: BTreeMap<u32, f64>,
}

/// The two ends of an edge in the order in which `Cage::creases` knows them.
pub fn edge(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// The faces beside each edge of a cage.
pub(crate) type Edges = BTreeMap<[u32; 2], Vec<u32>>;

impl Cage {
    /// A smooth cage. Refused when it is none, see `check`.
    pub fn new(points: Vec<Vec3>, faces: Vec<Vec<u32>>) -> Result<Cage> {
        let cage = Cage { points, faces, ..Cage::default() };
        cage.check()?;
        Ok(cage)
    }

    /// Says what is wrong with a cage: no faces, a point that is not there, that no face uses, that is not finite or lies
    /// farther than 1e9 mm from the origin, a face
    /// with fewer than three corners or with one of them twice, an edge with more than two faces or with two that look to
    /// different sides, a point at which faces meet that do not hang together through edges, a sharp edge or point that is
    /// not there, or a sharpness that is not above 0 or lies between `SHARPEST` and infinity.
    pub fn check(&self) -> Result<()> {
        let count = self.points.len() as u32;
        if self.faces.is_empty() {
            return Err(Error::refused("a cage without faces"));
        }
        if let Some(i) = self.points.iter().position(|p| !p.is_finite()) {
            return Err(Error::refused(format!("point {i} of the cage is not finite")));
        }
        if let Some(i) = self.points.iter().position(|p| !near_enough(*p)) {
            return Err(Error::refused(format!(
                "point {i} of the cage lies too far from the origin: more than {FAR} mm"
            )));
        }
        let mut walked: BTreeMap<[u32; 2], u32> = BTreeMap::new();
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); self.points.len()];
        for (number, face) in self.faces.iter().enumerate() {
            if face.len() < 3 {
                return Err(Error::refused(format!("face {number} of the cage has fewer than three corners")));
            }
            for (i, &a) in face.iter().enumerate() {
                let b = face[(i + 1) % face.len()];
                if a >= count {
                    return Err(Error::refused(format!(
                        "face {number} of the cage names point {a}, which is not there"
                    )));
                }
                if face[..i].contains(&a) {
                    return Err(Error::refused(format!("face {number} of the cage has the corner {a} twice")));
                }
                if let Some(other) = walked.insert([a, b], number as u32) {
                    return Err(Error::refused(format!(
                        "faces {other} and {number} of the cage run the same way along the edge {a}-{b}: they look to \
                         different sides, or more than two faces meet there"
                    )));
                }
                around[a as usize].push(number as u32);
            }
        }
        for (i, faces) in around.iter().enumerate() {
            let i = i as u32;
            let Some(&first) = faces.first() else {
                return Err(Error::refused(format!("no face of the cage uses point {i}")));
            };
            // From face to face around the point, both ways, until the rim or the first face
            let mut seen = 1;
            let mut face = first;
            while let Some(&next) = walked.get(&[i, self.before(face, i)])
                && next != first
            {
                (face, seen) = (next, seen + 1);
            }
            if !walked.contains_key(&[i, self.before(face, i)]) {
                face = first;
                while let Some(&next) = walked.get(&[self.after(face, i), i])
                    && next != first
                {
                    (face, seen) = (next, seen + 1);
                }
            }
            if seen != faces.len() {
                return Err(Error::refused(format!(
                    "at point {i} of the cage faces meet that do not hang together through edges"
                )));
            }
        }
        let fits = |sharpness: f64| (sharpness > 0.0 && sharpness <= SHARPEST) || sharpness == f64::INFINITY;
        for (&[a, b], &sharpness) in &self.creases {
            if a >= b || !(walked.contains_key(&[a, b]) || walked.contains_key(&[b, a])) {
                return Err(Error::refused(format!("the sharp edge {a}-{b} is not in the cage")));
            }
            if !fits(sharpness) {
                return Err(Error::refused(format!("the edge {a}-{b} has the sharpness {sharpness}")));
            }
        }
        for (&i, &sharpness) in &self.corners {
            if i >= count {
                return Err(Error::refused(format!("the sharp point {i} is not in the cage")));
            }
            if !fits(sharpness) {
                return Err(Error::refused(format!("the point {i} has the sharpness {sharpness}")));
            }
        }
        Ok(())
    }

    /// The corner of a face that comes after a point.
    pub(crate) fn after(&self, face: u32, point: u32) -> u32 {
        let corners = &self.faces[face as usize];
        let at = corners.iter().position(|p| *p == point).unwrap_or(0);
        corners[(at + 1) % corners.len()]
    }

    /// The corner of a face that comes before a point.
    pub(crate) fn before(&self, face: u32, point: u32) -> u32 {
        let corners = &self.faces[face as usize];
        let at = corners.iter().position(|p| *p == point).unwrap_or(0);
        corners[(at + corners.len() - 1) % corners.len()]
    }

    /// The edges of a face in their order, each from corner to corner.
    pub(crate) fn sides(&self, face: u32) -> impl Iterator<Item = [u32; 2]> + '_ {
        let corners = &self.faces[face as usize];
        (0..corners.len()).map(|i| [corners[i], corners[(i + 1) % corners.len()]])
    }

    /// The faces beside each edge: one at the rim, two elsewhere.
    pub(crate) fn edge_faces(&self) -> Edges {
        let mut edges = Edges::new();
        for face in 0..self.faces.len() as u32 {
            for [a, b] in self.sides(face) {
                edges.entry(edge(a, b)).or_default().push(face);
            }
        }
        edges
    }

    /// All edges, the smaller number first, in the order of the numbers.
    pub fn edges(&self) -> Vec<[u32; 2]> {
        self.edge_faces().into_keys().collect()
    }

    /// Whether every edge has two faces.
    pub fn is_closed(&self) -> bool {
        self.edge_faces().values().all(|faces| faces.len() == 2)
    }

    /// The rims of an open cage as closed chains of points, walked the way the faces beside them walk. The chain with the
    /// smallest number comes first and begins with it.
    pub fn rims(&self) -> Vec<Vec<u32>> {
        let edges = self.edge_faces();
        let mut next = BTreeMap::new();
        for face in 0..self.faces.len() as u32 {
            for [a, b] in self.sides(face) {
                if edges[&edge(a, b)].len() == 1 {
                    next.insert(a, b);
                }
            }
        }
        let mut rims = Vec::new();
        while let Some((&first, _)) = next.first_key_value() {
            let mut rim = Vec::new();
            let mut at = first;
            while let Some(following) = next.remove(&at) {
                rim.push(at);
                at = following;
            }
            rims.push(rim);
        }
        rims
    }

    /// The cage moved, turned or scaled. A matrix that mirrors turns the faces around, so that they look outwards again.
    pub fn moved(&self, matrix: &Matrix) -> Cage {
        let mut cage = self.clone();
        cage.points.iter_mut().for_each(|p| *p = matrix.point(*p));
        if matrix.determinant() < 0.0 { cage.reversed() } else { cage }
    }

    /// The cage with all faces turned to their other side.
    pub fn reversed(mut self) -> Cage {
        self.faces.iter_mut().for_each(|face| face.reverse());
        self
    }

    /// Several cages as one. Nothing is welded: the points of each come after those of the one before.
    pub fn together(cages: &[Cage]) -> Cage {
        let mut all = Cage::default();
        for cage in cages {
            let from = all.points.len() as u32;
            all.points.extend(&cage.points);
            // A number that names no point stays one: it must not wrap around
            let to = |i: u32| i.saturating_add(from);
            all.faces.extend(cage.faces.iter().map(|face| face.iter().map(|&i| to(i)).collect::<Vec<_>>()));
            all.creases.extend(cage.creases.iter().map(|([a, b], s)| ([to(*a), to(*b)], *s)));
            all.corners.extend(cage.corners.iter().map(|(i, s)| (to(*i), *s)));
        }
        all
    }

    /// The corners of a face. `None` for a face that is not there or has none, or one that names a point that is not there.
    fn corner_places(&self, face: u32) -> Option<Vec<Vec3>> {
        let corners = self.faces.get(face as usize)?;
        let places: Option<Vec<Vec3>> = corners.iter().map(|i| self.points.get(*i as usize).copied()).collect();
        places.filter(|places| !places.is_empty())
    }

    /// The middle of the corners of a face. The origin for a face that is not there, has no corners or names a point that
    /// is not there.
    pub fn middle(&self, face: u32) -> Vec3 {
        let Some(places) = self.corner_places(face) else { return Vec3::ZERO };
        places.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / places.len() as f64
    }

    /// The direction out of a face: that of its area, also when it is not flat. `None` for one without an area, and for a
    /// face that is not there or names a point that is not there.
    pub fn normal(&self, face: u32) -> Option<Vec3> {
        let places = self.corner_places(face)?;
        let at = |i: usize| places[i] - places[0];
        (2..places.len()).fold(Vec3::ZERO, |sum, i| sum + at(i - 1).cross(at(i))).unit()
    }
}
