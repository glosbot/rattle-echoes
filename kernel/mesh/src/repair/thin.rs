// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Takes triangles away that are thinner than a given height. No step moves the skin farther than that.
//!
//! One with a short side vanishes when the two ends of that side become one point. One whose corner lies nearly on the side
//! across from it loses that side: it is turned to join the corner with the one beyond (M. Botsch, L. Kobbelt, "A robust
//! procedure to eliminate degenerate faces from triangle meshes", 2001).

use body::Mesh;
use num::Vec3;

/// So many times all triangles are looked at.
const ROUNDS: usize = 12;

struct Net<'a> {
    mesh: &'a mut Mesh,
    /// The triangles around each point.
    around: Vec<Vec<u32>>,
    gone: Vec<bool>,
    near: f64,
}

/// The mesh is closed or not, with two triangles at a side at most. Gives back how many triangles went and how many are
/// still thinner than `near` millimetres, because taking them away would fold the skin or tear it.
pub fn remove(mesh: &mut Mesh, near: f64) -> [usize; 2] {
    let mut around = vec![Vec::new(); mesh.points.len()];
    for (i, t) in mesh.triangles.iter().enumerate() {
        t.iter().for_each(|&corner| around[corner as usize].push(i as u32));
    }
    let count = mesh.triangles.len();
    let mut net = Net { gone: vec![false; count], mesh, around, near };
    for _ in 0..ROUNDS {
        let mut changed = false;
        for t in 0..count as u32 {
            if !net.gone[t as usize] && net.is_thin(net.mesh.triangles[t as usize]) {
                changed |= net.shorten(t) || net.turn(t);
            }
        }
        if !changed {
            break;
        }
    }
    let gone = std::mem::take(&mut net.gone);
    super::points::keep(mesh, |i, _| !gone[i]);
    let left = mesh.triangles.iter().filter(|t| height(t.map(|p| mesh.points[p as usize])) < near).count();
    [gone.iter().filter(|gone| **gone).count(), left]
}

/// The smallest height of a triangle.
pub fn height([a, b, c]: [Vec3; 3]) -> f64 {
    let long = (b - a).length().max((c - b).length()).max((a - c).length());
    if long > 0.0 { (b - a).cross(c - a).length() / long } else { 0.0 }
}

impl Net<'_> {
    fn at(&self, p: u32) -> Vec3 {
        self.mesh.points[p as usize]
    }

    fn is_thin(&self, t: [u32; 3]) -> bool {
        height(t.map(|p| self.at(p))) < self.near
    }

    fn normal(&self, t: [u32; 3]) -> Vec3 {
        let [a, b, c] = t.map(|p| self.at(p));
        (b - a).cross(c - a)
    }

    /// The triangles at a side.
    fn beside(&self, a: u32, b: u32) -> Vec<u32> {
        let has = |t: &&u32| self.mesh.triangles[**t as usize].contains(&b);
        self.around[a as usize].iter().filter(has).copied().collect()
    }

    /// Makes the ends of the shortest side one point when they are close enough.
    fn shorten(&mut self, t: u32) -> bool {
        let corners = self.mesh.triangles[t as usize];
        let long = |k: usize| (self.at(corners[(k + 1) % 3]) - self.at(corners[k])).length();
        let k = (1..3).fold(0, |best, k| if long(k) < long(best) { k } else { best });
        if long(k) >= self.near {
            return false;
        }
        let (a, b) = (corners[k], corners[(k + 1) % 3]);
        // The point goes whose loss changes the skin less: one in a flat side rather than a corner
        let ways = if self.change(a, b) < self.change(b, a) { [(b, a), (a, b)] } else { [(a, b), (b, a)] };
        ways.into_iter().any(|(stays, goes)| self.collapse(stays, goes))
    }

    /// How far `stays` lies beside the planes of the triangles around `goes`.
    fn change(&self, goes: u32, stays: u32) -> f64 {
        let around = self.around[goes as usize].iter().map(|&t| self.mesh.triangles[t as usize]);
        around
            .filter(|&t| !self.is_thin(t))
            .filter_map(|t| self.normal(t).unit())
            .map(|normal| normal.dot(self.at(stays) - self.at(goes)).abs())
            .fold(0.0, f64::max)
    }

    /// Moves a point onto its neighbour, unless that folds the skin or joins parts that hang together elsewhere.
    fn collapse(&mut self, stays: u32, goes: u32) -> bool {
        let shared = self.beside(stays, goes);
        let neighbours = |p: u32| -> Vec<u32> {
            let mut all: Vec<u32> = self.around[p as usize]
                .iter()
                .flat_map(|&t| self.mesh.triangles[t as usize])
                .filter(|&q| q != p)
                .collect();
            all.sort_unstable();
            all.dedup();
            all
        };
        let theirs = neighbours(goes);
        let common = neighbours(stays).into_iter().filter(|p| theirs.binary_search(p).is_ok()).count();
        if common != shared.len() || shared.len() != 2 {
            return false;
        }
        let rest: Vec<u32> = self.around[goes as usize].iter().copied().filter(|t| !shared.contains(t)).collect();
        // Nothing is left of a part with four triangles
        if rest.is_empty() || self.around[stays as usize].len() <= shared.len() {
            return false;
        }
        for &t in &rest {
            let old = self.mesh.triangles[t as usize];
            let new = old.map(|p| if p == goes { stays } else { p });
            if !self.is_thin(old) && (self.normal(old).dot(self.normal(new)) <= 0.0 || self.is_thin(new)) {
                return false;
            }
        }
        for &t in &shared {
            self.gone[t as usize] = true;
            for corner in self.mesh.triangles[t as usize] {
                self.around[corner as usize].retain(|&other| other != t);
            }
        }
        for &t in &rest {
            for corner in &mut self.mesh.triangles[t as usize] {
                if *corner == goes {
                    *corner = stays;
                }
            }
            self.around[stays as usize].push(t);
        }
        self.around[goes as usize].clear();
        true
    }

    /// Turns the longest side when the corner across lies nearly on it.
    fn turn(&mut self, t: u32) -> bool {
        let corners = self.mesh.triangles[t as usize];
        let long = |k: usize| (self.at(corners[(k + 1) % 3]) - self.at(corners[k])).length();
        let k = (1..3).fold(0, |best, k| if long(k) > long(best) { k } else { best });
        let [a, b, c] = [0, 1, 2].map(|i| corners[(k + i) % 3]);
        let beside = self.beside(a, b);
        let [one, two] = beside[..] else { return false };
        let other = if one == t { two } else { one };
        let theirs = self.mesh.triangles[other as usize];
        let Some(&d) = theirs.iter().find(|&&p| p != a && p != b) else { return false };
        if height(corners.map(|p| self.at(p))) >= self.near {
            return false;
        }
        // The two must run against each other, and the new side must not be there already
        let against = (0..3).any(|j| theirs[j] == b && theirs[(j + 1) % 3] == a);
        if !against || d == c || !self.beside(c, d).is_empty() {
            return false;
        }
        // The corner goes onto the side first, so that a sharp edge there stays where it is
        let (from, before) = (self.at(a), self.at(c));
        let way = self.at(b) - from;
        self.mesh.points[c as usize] = from + way * ((before - from).dot(way) / way.dot(way));
        let turned = self.turned(corners, theirs, [[a, d, c], [d, b, c]]);
        let Some(new) = turned else {
            self.mesh.points[c as usize] = before;
            return false;
        };
        self.mesh.triangles[t as usize] = new[0];
        self.mesh.triangles[other as usize] = new[1];
        self.mesh.surfaces[t as usize] = self.mesh.surfaces[other as usize];
        self.around[b as usize].retain(|&i| i != t);
        self.around[a as usize].retain(|&i| i != other);
        self.around[d as usize].push(t);
        self.around[c as usize].push(other);
        true
    }

    /// Two new triangles, when they are better than a thin one and its neighbour.
    fn turned(&self, thin: [u32; 3], theirs: [u32; 3], new: [[u32; 3]; 2]) -> Option<[[u32; 3]; 2]> {
        let normal = self.normal(theirs);
        let was_thin = self.is_thin(theirs);
        for own in new {
            // Each step must end in something better, or two thin neighbours could turn for ever
            if !was_thin && (self.normal(own).dot(normal) <= 0.0 || self.is_thin(own)) {
                return None;
            }
        }
        if was_thin {
            let thinnest = |all: [[u32; 3]; 2]| {
                all.map(|t| height(t.map(|p| self.at(p)))).into_iter().fold(f64::INFINITY, f64::min)
            };
            if thinnest(new) <= thinnest([thin, theirs]) {
                return None;
            }
        }
        Some(new)
    }
}
