// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ribs: thin plates that stand on a body.

use super::look::{Form, Look, SAME, SMOOTH};
use crate::Subject;
use num::{Result, Vec3};

/// Two faces this far from opposite, in radians, still make a rib with draft: 5 degrees on each side.
const DRAFT: f64 = 0.175;
/// A rib is at least this many times longer than thick.
const LONG: f64 = 3.0;

/// A thin plate standing on a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Rib {
    /// Halfway up, in millimetres.
    pub thickness: f64,
    /// From the face on which it stands to its highest place, in millimetres.
    pub height: f64,
    /// Along the face on which it stands, the part where both sides face each other, in millimetres.
    pub length: f64,
    /// Both sides, and what closes the top when it belongs to the rib alone, in rising order.
    pub faces: Vec<u32>,
}

impl Subject<'_> {
    /// The ribs, sorted by the lowest number of their faces.
    ///
    /// A rib is a pair of flat faces that look away from each other, at most 5 degrees each from being parallel, that both
    /// rise in hollow corners from one flat face (or two in one plane) and are joined at the top by a face, flat or
    /// rounded. It is no higher than it is long, thinner than high and at most a third as thick as long. Where ribs cross,
    /// each piece between is one of them.
    pub fn ribs(&self) -> Result<Vec<Rib>> {
        Look::new(self)?.ribs()
    }
}

impl Look<'_, '_> {
    pub(super) fn ribs(&self) -> Result<Vec<Rib>> {
        let mut found: Vec<Rib> = Vec::new();
        for a in 0..self.number_of_faces() {
            for b in a + 1..self.number_of_faces() {
                if let Some(rib) = self.rib(a, b) {
                    found.push(rib);
                }
            }
        }
        found.sort_by_key(|rib| rib.faces.first().copied());
        Ok(found)
    }

    /// The flat faces from which a face rises in a hollow corner, straight or through a rounding.
    fn footing(&self, face: u32) -> Vec<(u32, Vec3, Vec3)> {
        let mut found = Vec::new();
        for &(other, edge) in &self.faces[face as usize].next {
            let link = self.links[edge as usize];
            if link.fold < -SMOOTH {
                if let Form::Plane { point, normal } = self.faces[other as usize].form {
                    found.push((other, point, normal));
                }
            } else if link.kink < SMOOTH && self.concave(other).unwrap_or(false) {
                for &(next, far) in &self.faces[other as usize].next {
                    if next != face
                        && self.links[far as usize].kink < SMOOTH
                        && let Form::Plane { point, normal } = self.faces[next as usize].form
                    {
                        found.push((next, point, normal));
                    }
                }
            }
        }
        found
    }

    /// The faces that close a face over a convex corner or a rounded one.
    fn tops(&self, face: u32) -> Vec<u32> {
        let convex = |&(other, edge): &(u32, u32)| {
            let link = self.links[edge as usize];
            let rounded = link.kink < SMOOTH && !self.concave(other).unwrap_or(true);
            (link.fold > SMOOTH || rounded).then_some(other)
        };
        self.faces[face as usize].next.iter().filter_map(convex).collect()
    }

    fn rib(&self, a: u32, b: u32) -> Option<Rib> {
        let (Form::Plane { point: p, normal: n }, Form::Plane { point: q, normal: m }) =
            (self.faces[a as usize].form, self.faces[b as usize].form)
        else {
            return None;
        };
        let lean = n.cross(-m).length().atan2(n.dot(-m));
        if lean > 2.0 * DRAFT {
            return None;
        }
        // The common face on which both stand, or two in one plane.
        let one = self.footing(a);
        let two = self.footing(b);
        let base = one.iter().find(|x| {
            two.iter()
                .any(|y| x.2.cross(y.2).length() < 1e-5 && x.2.dot(y.2) > 0.0 && (y.1 - x.1).dot(x.2).abs() < SAME)
        })?;
        let (_, origin, up) = *base;
        // Square to the base, the sides stand up.
        if n.dot(up).abs() > 0.2 || m.dot(up).abs() > 0.2 {
            return None;
        }
        let tops = self.tops(a);
        let top: Vec<u32> = self.tops(b).into_iter().filter(|f| tops.contains(f) && *f != base.0).collect();
        if top.is_empty() {
            return None;
        }
        let height = top.iter().chain([&a, &b]).map(|&f| self.range(f, up, origin)[1]).fold(0.0, f64::max);
        // The mean of the two normals, level, and the way along the rib.
        let across = (n - m - up * (n - m).dot(up)).unit()?;
        let along = up.cross(across);
        let spans = [a, b].map(|f| self.range(f, along, origin));
        let (from, to) = (spans[0][0].max(spans[1][0]), spans[0][1].min(spans[1][1]));
        let length = to - from;
        // Where both faces are half way up, their distance in the level.
        let middle = origin + along * (0.5 * (from + to)) + up * (0.5 * height);
        let level = |point: Vec3, normal: Vec3| -> Option<f64> {
            let slope = normal.dot(across);
            (slope.abs() > 0.5).then(|| (point - middle).dot(normal) / slope)
        };
        let thickness = level(p, n)? - level(q, m)?;
        let thin = thickness > SAME && thickness < height && thickness * LONG <= length && height <= length;
        if !thin {
            return None;
        }
        let mut faces = vec![a, b];
        // A top that reaches beyond the two sides belongs to more than the rib, as that of a wall between two recesses.
        let inside = |f: &u32| self.points(*f).all(|x| (x - p).dot(n) <= SAME && (x - q).dot(m) <= SAME);
        faces.extend(top.into_iter().filter(inside));
        faces.sort_unstable();
        Some(Rib { thickness, height, length, faces })
    }
}
