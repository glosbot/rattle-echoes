// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles that know their neighbours while sides between them vanish, are cut or turned.

use super::ground::normal;
use body::Mesh;
use num::{Error, Result, Vec3};
use std::collections::HashSet;

/// How a point may move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// In the skin around it.
    Free,
    /// Along the line that it lies on: a border, a sharp edge, or one between two groups.
    Line,
    /// Not at all: lines end or bend here.
    Corner,
}

/// What counts as a line that has to stay.
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    /// Sides where the skin bends by more than this, in radians.
    pub sharp: f64,
    /// Sides between triangles with different surface numbers.
    pub groups: bool,
}

pub struct Net {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub surfaces: Vec<u32>,
    pub gone: Vec<bool>,
    /// The triangles around each point.
    pub around: Vec<Vec<u32>>,
    pub kinds: Vec<Kind>,
    /// The sides that are lines, the smaller point first. Only asked, never walked through.
    pub lines: HashSet<[u32; 2]>,
    /// How many triangles there are.
    pub count: usize,
}

pub fn key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

impl Net {
    /// The mesh with its lines. Refused: a mesh with more than two triangles at a side, with two that run the same way
    /// there, or with a triangle that uses a point twice.
    pub fn new(mesh: &Mesh, keep: Keep) -> Result<Net> {
        crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
        let mut around = vec![Vec::new(); mesh.points.len()];
        let mut sides: Vec<(u32, u32, bool, u32)> = Vec::with_capacity(3 * mesh.triangles.len());
        for (i, t) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a == b {
                    return Err(Error::refused(format!("triangle {i} uses a point twice; repair the mesh first")));
                }
                around[a as usize].push(i as u32);
                sides.push((a.min(b), a.max(b), a < b, i as u32));
            }
        }
        sides.sort_unstable();
        let place = |t: u32| mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
        let mut lines = HashSet::new();
        // Of each point the other ends of its lines
        let mut ends: Vec<Vec<u32>> = vec![Vec::new(); mesh.points.len()];
        for same in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            let (a, b) = (same[0].0, same[0].1);
            let is_line = match *same {
                [_] => true,
                [(_, _, false, one), (_, _, true, two)] => {
                    let (n, m) = (normal(place(one)), normal(place(two)));
                    let bends = n.cross(m).length().atan2(n.dot(m)) > keep.sharp;
                    bends || (keep.groups && mesh.surfaces[one as usize] != mesh.surfaces[two as usize])
                }
                _ => {
                    let p = mesh.points[a as usize];
                    return Err(Error::refused(format!(
                        "at the side from ({}, {}, {}) triangles do not fit together two by two; repair the mesh first",
                        p.x, p.y, p.z
                    )));
                }
            };
            if is_line {
                lines.insert([a, b]);
                ends[a as usize].push(b);
                ends[b as usize].push(a);
            }
        }
        let mut net = Net {
            points: mesh.points.clone(),
            triangles: mesh.triangles.clone(),
            surfaces: mesh.surfaces.clone(),
            gone: vec![false; mesh.triangles.len()],
            around,
            kinds: Vec::new(),
            lines,
            count: mesh.triangles.len(),
        };
        net.kinds = (0..net.points.len() as u32).map(|p| net.kind(p, &ends[p as usize], keep.sharp)).collect();
        Ok(net)
    }

    /// Drops sharp lines of a few sides that end in the open skin: noise makes them, no edge of a form does. Borders and
    /// lines between groups never end so.
    pub fn drop_twigs(&mut self, sharp: f64) {
        const LONGEST: usize = 3;
        let mut ends: Vec<Vec<u32>> = vec![Vec::new(); self.points.len()];
        for &[a, b] in &self.lines {
            ends[a as usize].push(b);
            ends[b as usize].push(a);
        }
        ends.iter_mut().for_each(|own| own.sort_unstable());
        let mut loose: Vec<u32> = (0..self.points.len() as u32).filter(|&p| ends[p as usize].len() == 1).collect();
        // Each twig that goes takes at least one line with it, so this comes to an end
        while let Some(end) = loose.pop() {
            let mut twig = vec![end];
            let mut from = u32::MAX;
            let mut here = end;
            while twig.len() <= LONGEST + 1 && (here == end || ends[here as usize].len() == 2) {
                let Some(&next) = ends[here as usize].iter().find(|&&q| q != from) else { break };
                (from, here) = (here, next);
                twig.push(here);
            }
            if twig.len() > LONGEST + 1 || twig.len() < 2 {
                continue;
            }
            for side in twig.windows(2) {
                self.lines.remove(&key(side[0], side[1]));
                ends[side[0] as usize].retain(|&q| q != side[1]);
                ends[side[1] as usize].retain(|&q| q != side[0]);
            }
            if ends[here as usize].len() == 1 {
                loose.push(here);
            }
        }
        self.kinds = (0..self.points.len() as u32).map(|p| self.kind(p, &ends[p as usize], sharp)).collect();
    }

    fn kind(&self, p: u32, ends: &[u32], sharp: f64) -> Kind {
        let here = self.points[p as usize];
        let is_pinched = !self.is_one_fan(p);
        match *ends {
            _ if is_pinched => Kind::Corner,
            [] => Kind::Free,
            [a, b] => {
                let (from, to) = (here - self.points[a as usize], self.points[b as usize] - here);
                if from.cross(to).length().atan2(from.dot(to)) > sharp { Kind::Corner } else { Kind::Line }
            }
            _ => Kind::Corner,
        }
    }

    /// Whether the triangles around a point hang together by their sides.
    fn is_one_fan(&self, p: u32) -> bool {
        let all = &self.around[p as usize];
        let Some(&first) = all.first() else { return true };
        let mut seen = vec![first];
        let mut next = 0;
        while next < seen.len() {
            for q in self.triangles[seen[next] as usize].into_iter().filter(|&q| q != p) {
                for &t in all {
                    if self.triangles[t as usize].contains(&q) && !seen.contains(&t) {
                        seen.push(t);
                    }
                }
            }
            next += 1;
        }
        seen.len() == all.len()
    }

    pub fn place(&self, t: u32) -> [Vec3; 3] {
        self.triangles[t as usize].map(|corner| self.points[corner as usize])
    }

    /// The triangles at a side: two, one, or none when there is no such side.
    pub fn beside(&self, a: u32, b: u32) -> Vec<u32> {
        let has = |t: &&u32| self.triangles[**t as usize].contains(&b);
        self.around[a as usize].iter().filter(has).copied().collect()
    }

    /// The points that share a side with this one, in rising order.
    pub fn neighbours(&self, p: u32) -> Vec<u32> {
        let mut all: Vec<u32> =
            self.around[p as usize].iter().flat_map(|&t| self.triangles[t as usize]).filter(|&q| q != p).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    pub fn is_line(&self, a: u32, b: u32) -> bool {
        self.lines.contains(&key(a, b))
    }

    /// Whether making two neighbours one point leaves a skin that hangs together as before (T. Dey et al., "Topology
    /// preserving edge contraction", 1999), and more than a flat double triangle of each part.
    pub fn may_join(&self, a: u32, b: u32) -> bool {
        let shared = self.beside(a, b).len();
        let theirs = self.neighbours(b);
        let common = self.neighbours(a).into_iter().filter(|p| theirs.binary_search(p).is_ok()).count();
        let left = self.around[a as usize].len() + self.around[b as usize].len() - 2 * shared;
        // Two lines must not meet across a side that is none
        let on_lines = self.kinds[a as usize] != Kind::Free && self.kinds[b as usize] != Kind::Free;
        (1..=2).contains(&shared)
            && common == shared
            && left >= if self.is_border(a) || self.is_border(b) { 1 } else { 3 }
            && (!on_lines || self.is_line(a, b))
    }

    /// Whether some side at the point has only one triangle.
    pub fn is_border(&self, p: u32) -> bool {
        self.kinds[p as usize] != Kind::Free && self.neighbours(p).len() != self.around[p as usize].len()
    }

    /// Makes `b` one with its neighbour `a`, whose place stays to be set. Gives back the triangles that went. The caller
    /// has asked `may_join`.
    pub fn join(&mut self, a: u32, b: u32) -> Vec<u32> {
        let shared = self.beside(a, b);
        for &t in &shared {
            self.gone[t as usize] = true;
            for corner in self.triangles[t as usize] {
                self.around[corner as usize].retain(|&other| other != t);
            }
        }
        self.count -= shared.len();
        for q in self.neighbours(b) {
            if self.lines.remove(&key(b, q)) {
                self.lines.insert(key(a, q));
            }
        }
        for t in &shared {
            // Of two sides that became one, either may have been a line
            let far = self.triangles[*t as usize].into_iter().find(|&q| q != a && q != b);
            if let Some(q) = far.filter(|&q| self.lines.remove(&key(b, q))) {
                self.lines.insert(key(a, q));
            }
        }
        self.lines.remove(&key(a, b));
        for t in std::mem::take(&mut self.around[b as usize]) {
            for corner in &mut self.triangles[t as usize] {
                if *corner == b {
                    *corner = a;
                }
            }
            self.around[a as usize].push(t);
        }
        if self.kinds[b as usize] == Kind::Corner || self.kinds[a as usize] == Kind::Free {
            self.kinds[a as usize] = self.kinds[b as usize];
        }
        shared
    }

    /// Puts a point on the side from `a` to `b` and divides the triangles there. Gives back its number.
    pub fn split(&mut self, a: u32, b: u32, place: Vec3) -> u32 {
        let new = self.points.len() as u32;
        self.points.push(place);
        self.around.push(Vec::new());
        self.kinds.push(Kind::Free);
        if self.lines.remove(&key(a, b)) {
            self.lines.extend([key(a, new), key(new, b)]);
            self.kinds[new as usize] = Kind::Line;
        }
        for t in self.beside(a, b) {
            let own = self.triangles[t as usize];
            let far = own.into_iter().find(|&q| q != a && q != b).unwrap_or(a);
            let other = self.triangles.len() as u32;
            self.triangles[t as usize] = own.map(|q| if q == b { new } else { q });
            self.triangles.push(own.map(|q| if q == a { new } else { q }));
            self.surfaces.push(self.surfaces[t as usize]);
            self.gone.push(false);
            self.around[b as usize].retain(|&other| other != t);
            self.around[b as usize].push(other);
            self.around[far as usize].push(other);
            self.around[new as usize].extend([t, other]);
            self.count += 1;
        }
        new
    }

    /// The two triangles at a side and the corners across from it: the one of the triangle that runs from `a` to `b`, then
    /// the other. `None` where there are not two triangles.
    pub fn across(&self, a: u32, b: u32) -> Option<([u32; 2], [u32; 2])> {
        let [one, two] = self.beside(a, b)[..] else { return None };
        let runs = |t: u32| {
            let own = self.triangles[t as usize];
            (0..3).any(|k| own[k] == a && own[(k + 1) % 3] == b)
        };
        let (left, right) = if runs(one) { (one, two) } else { (two, one) };
        let far = |t: u32| self.triangles[t as usize].into_iter().find(|&q| q != a && q != b);
        Some(([left, right], [far(left)?, far(right)?]))
    }

    /// Turns the side from `a` to `b` so that it joins the corners across from it. The caller has asked `across` and knows
    /// that these two have no side in common.
    pub fn turn(&mut self, a: u32, b: u32, [left, right]: [u32; 2], [c, d]: [u32; 2]) {
        self.triangles[left as usize] = [a, d, c];
        self.triangles[right as usize] = [d, b, c];
        self.around[b as usize].retain(|&t| t != left);
        self.around[a as usize].retain(|&t| t != right);
        self.around[c as usize].push(right);
        self.around[d as usize].push(left);
    }

    /// The mesh of what is left, without unused points.
    pub fn mesh(&self) -> Mesh {
        let mut names = vec![u32::MAX; self.points.len()];
        let mut mesh = Mesh::default();
        for t in (0..self.triangles.len()).filter(|&t| !self.gone[t]) {
            mesh.triangles.push(self.triangles[t].map(|corner| {
                let name = &mut names[corner as usize];
                if *name == u32::MAX {
                    *name = mesh.points.len() as u32;
                    mesh.points.push(self.points[corner as usize]);
                }
                *name
            }));
            mesh.surfaces.push(self.surfaces[t]);
        }
        mesh
    }
}
