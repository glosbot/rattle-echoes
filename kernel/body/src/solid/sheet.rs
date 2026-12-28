// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One curved face of a body, whose facets get new corners and edges. The corners stay on the exact surface, the border
//! of the face stays as it is, and no edge may be farther from the surface than the facets are allowed to be.
//!
//! The face is taken out of its body, so that the work on a small face of a large body stays small, and what became of it
//! goes back at the end.

use super::bounds::{Bounds, Tree};
use super::faces::Faces;
use super::shape::NONE;
use super::walls::Wall;
use crate::Mesh;
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Sheet<'a> {
    /// The facets of the face alone. Its corners and triangles are in the order that they have in the body.
    pub mesh: Mesh,
    pub changed: bool,
    whole: &'a Mesh,
    /// The numbers in the body of the first corners and triangles; those that follow are new.
    corners: Vec<u32>,
    triangles: Vec<u32>,
    splits: Vec<Split>,
    /// The triangles that are not as they were.
    new: BTreeSet<u32>,
    /// Edges of the border that `splits` has made.
    halves: BTreeSet<(u32, u32)>,
    surface: &'a Surface,
    number: u32,
    /// The triangle that has an edge in this direction.
    of: BTreeMap<(u32, u32), u32>,
    /// A triangle of the face at each point.
    at: Vec<u32>,
    border: Vec<bool>,
    /// Points that have to stay where they are.
    bound: Vec<bool>,
    /// Edges that have to stay, the smaller end first.
    fixed: BTreeSet<(u32, u32)>,
    /// Where the triangles were at the start.
    tree: Tree,
    /// 1 if the triangles look along the normal of the surface, or -1.
    sign: f64,
    /// How far an edge may be from the surface: as far as the facets of the kernel are, or as those of this face were.
    reach: f64,
    tolerance: f64,
}

/// A new corner in an edge of the border from `a` to `b`, which the triangle of the next face has to get as well.
#[derive(Clone, Copy)]
struct Split {
    a: u32,
    b: u32,
    new: u32,
    /// The triangle in the body that has the edge the other way round; `None` where an earlier split has made it.
    beside: Option<u32>,
}

/// What became of a face, in the numbers of its body.
pub struct Change {
    number: u32,
    points: Vec<Vec3>,
    corners: Vec<u32>,
    triangles: Vec<[u32; 3]>,
    places: Vec<u32>,
    splits: Vec<Split>,
}

impl Change {
    /// Puts the face back into its body, and the new corners of its border into the triangles beside it.
    pub fn apply(self, mesh: &mut Mesh) {
        let (known, first) = (self.corners.len(), mesh.points.len() as u32);
        for (&corner, &p) in self.corners.iter().zip(&self.points) {
            mesh.points[corner as usize] = p;
        }
        mesh.points.extend_from_slice(&self.points[known..]);
        let whole = |i: u32| self.corners.get(i as usize).copied().unwrap_or_else(|| first + i - known as u32);
        for (i, t) in self.triangles.iter().enumerate() {
            let t = t.map(whole);
            match self.places.get(i) {
                Some(&place) => mesh.triangles[place as usize] = t,
                None => {
                    mesh.triangles.push(t);
                    mesh.surfaces.push(self.number);
                }
            }
        }
        // The triangles beside the border that have changed, by their edges.
        let mut beside: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for split in &self.splits {
            let [a, b, new] = [split.a, split.b, split.new].map(whole);
            // A triangle can be beside two edges, and the split of one can have given the other to a new triangle.
            let Some(u) = beside.get(&(b, a)).copied().or(split.beside) else { continue };
            let t = mesh.triangles[u as usize];
            let d = t.into_iter().find(|&corner| corner != a && corner != b).unwrap_or(NONE);
            let other = mesh.triangles.len() as u32;
            mesh.triangles[u as usize] = [a, d, new];
            mesh.triangles.push([d, b, new]);
            mesh.surfaces.push(mesh.surfaces[u as usize]);
            beside.extend([((a, d), u), ((d, new), u), ((new, a), u)]);
            beside.extend([((d, b), other), ((b, new), other), ((new, d), other)]);
        }
    }
}

impl<'a> Sheet<'a> {
    /// `None` if the triangles of the face look both ways, or if they do not hang together as they should.
    pub fn new(whole: &'a Mesh, faces: &Faces, wall: &Wall<'a>, tolerance: f64) -> Option<Sheet<'a>> {
        let number = wall.number;
        let triangles = faces.triangles(number).to_vec();
        let corners = faces.corners(whole, number);
        let own = |corner: u32| corners.binary_search(&corner).map_or(NONE, |i| i as u32);
        let mesh = Mesh {
            points: corners.iter().map(|&corner| whole.points[corner as usize]).collect(),
            triangles: triangles.iter().map(|&t| whole.triangles[t as usize].map(own)).collect(),
            surfaces: vec![number; triangles.len()],
        };
        let (mut of, mut at) = (BTreeMap::new(), vec![NONE; mesh.points.len()]);
        let mut items = Vec::new();
        let mut area = [0.0; 2];
        let reach = wall.reach.max(geom::DISTANCE);
        for (i, t) in mesh.triangles.iter().enumerate() {
            let corners = t.map(|corner| mesh.points[corner as usize]);
            for k in 0..3 {
                if of.insert((t[k], t[(k + 1) % 3]), i as u32).is_some() {
                    return None;
                }
                at[t[k] as usize] = i as u32;
            }
            let across = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let along = across.dot(normal(wall.surface, (corners[0] + corners[1] + corners[2]) / 3.0)?);
            area[usize::from(along < 0.0)] += along.abs();
            items.push((i as u32, Bounds::of(&corners).grown(1.5 * reach)));
        }
        if area[0].min(area[1]) > 1e-6 * area[0].max(area[1]) {
            return None;
        }
        let mut border = vec![false; mesh.points.len()];
        for &(a, b) in of.keys() {
            if !of.contains_key(&(b, a)) {
                border[a as usize] = true;
                border[b as usize] = true;
            }
        }
        Some(Sheet {
            changed: false,
            whole,
            corners,
            triangles,
            splits: Vec::new(),
            new: BTreeSet::new(),
            halves: BTreeSet::new(),
            surface: wall.surface,
            number,
            of,
            at,
            border,
            bound: vec![false; mesh.points.len()],
            fixed: BTreeSet::new(),
            tree: Tree::new(items),
            sign: if area[0] >= area[1] { 1.0 } else { -1.0 },
            reach,
            tolerance,
            mesh,
        })
    }

    /// What became of the face; `None` if it is as it was.
    pub fn change(mut self) -> Option<Change> {
        if !self.changed {
            return None;
        }
        self.come_close();
        let Sheet { mesh, corners, triangles, splits, number, .. } = self;
        let Mesh { points, triangles: made, .. } = mesh;
        Some(Change { number, points, corners, triangles: made, places: triangles, splits })
    }

    /// Gives new facets that are too far from the surface a corner there. A forced edge can leave such facets beside it.
    fn come_close(&mut self) {
        for _ in 0..8 {
            let mut places = Vec::new();
            for &t in &std::mem::take(&mut self.new) {
                let [a, b, c] = self.mesh.triangles[t as usize];
                let [p, q, r] = [a, b, c].map(|corner| self.p(corner));
                // An edge of the border belongs to the next face as well.
                let sides =
                    [(a, b), (b, c), (c, a)].into_iter().filter(|&(from, to)| self.of.contains_key(&(to, from)));
                let middles = sides.map(|(from, to)| (self.p(from) + self.p(to)) / 2.0).chain([(p + q + r) / 3.0]);
                let far = middles.map(|p| (self.surface.nearest(p), p)).map(|(foot, p)| (foot.distance.abs(), p));
                if let Some((off, p)) = far.max_by(|a, b| a.0.total_cmp(&b.0))
                    && off > self.reach
                {
                    places.push(self.foot(p, 0.0));
                }
            }
            if places.is_empty() {
                break;
            }
            for p in places {
                self.add(p);
            }
        }
    }

    /// The number that a corner of the body has here.
    pub fn number_of(&self, corner: u32) -> Option<u32> {
        self.corners.binary_search(&corner).ok().map(|i| i as u32)
    }

    /// The nearest point of the exact surface; the point itself if it lies on it.
    pub fn foot(&self, p: Vec3, tolerance: f64) -> Vec3 {
        let foot = self.surface.nearest(p);
        if foot.distance.abs() <= tolerance { p } else { self.surface.point(foot.u, foot.v) }
    }

    /// The corners of the face.
    pub fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.at.iter().zip(&self.mesh.points).filter(|(at, _)| **at != NONE).map(|(_, p)| *p)
    }

    /// The edges of the face, those inside of it once.
    pub fn edges(&self) -> Vec<(u32, u32)> {
        self.of.keys().copied().filter(|&(a, b)| a < b || !self.of.contains_key(&(b, a))).collect()
    }

    /// Is there an edge between two corners, in either direction?
    pub fn has_edge(&self, a: u32, b: u32) -> bool {
        self.of.contains_key(&(a, b)) || self.of.contains_key(&(b, a))
    }

    /// The edges at which the face ends.
    pub fn ends(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        let is_end = |&&(a, b): &&(u32, u32)| !self.of.contains_key(&(b, a));
        self.of.keys().filter(is_end).map(|&(a, b)| (self.p(a), self.p(b)))
    }

    fn p(&self, i: u32) -> Vec3 {
        self.mesh.points[i as usize]
    }

    /// The normal of the surface near a point, on the side to which the triangles look.
    fn front(&self, p: Vec3) -> Option<Vec3> {
        normal(self.surface, p).map(|normal| normal * self.sign)
    }

    /// How far the middle of an edge is from the surface.
    fn off(&self, a: u32, b: u32) -> f64 {
        self.surface.nearest((self.p(a) + self.p(b)) / 2.0).distance.abs()
    }

    /// The third corner of a triangle.
    fn tip(&self, t: u32, a: u32, b: u32) -> u32 {
        let t = self.mesh.triangles[t as usize];
        t.into_iter().find(|&corner| corner != a && corner != b).unwrap_or(NONE)
    }

    /// Does a triangle look to the front, and is it no needle?
    fn is_good(&self, [a, b, c]: [u32; 3]) -> bool {
        let [a, b, c] = [a, b, c].map(|i| self.p(i));
        let across = (b - a).cross(c - a);
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        let Some(front) = self.front((a + b + c) / 3.0) else { return false };
        across.dot(front) > 0.5 * across.length() && across.length() > 0.01 * self.tolerance * longest
    }

    /// The triangle in which a point of the surface lies, and how far inside of each of its sides.
    fn find(&self, p: Vec3) -> Option<(u32, [f64; 3])> {
        let front = self.front(p)?;
        // How far a point is inside of each side; `None` where a triangle looks away, far round the surface.
        let sides = |t: u32| -> Option<[f64; 3]> {
            let t = self.mesh.triangles[t as usize];
            let [a, b, c] = t.map(|corner| self.p(corner));
            if (b - a).cross(c - a).dot(front) <= 0.0 {
                return None;
            }
            Some([(a, b), (b, c), (c, a)].map(|(from, to)| {
                let side = front.cross(to - from);
                side.dot(p - from) / side.length().max(f64::MIN_POSITIVE)
            }))
        };
        let least = |inside: &[f64; 3]| (0..3).fold(0, |least, k| if inside[k] < inside[least] { k } else { least });
        let mut near = Vec::new();
        self.tree.find(&Bounds { low: p, high: p }, &mut near);
        // The way begins where the point is inside or almost so. The boxes of long triangles hold many other points.
        let mut starts: Vec<(f64, u32)> =
            near.into_iter().filter_map(|t| sides(t).map(|inside| (inside[least(&inside)], t))).collect();
        starts.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, start) in starts.into_iter().take(12) {
            let mut at = start;
            for _ in 0..1000 {
                let Some(inside) = sides(at) else { break };
                let k = least(&inside);
                let t = self.mesh.triangles[at as usize];
                if inside[k] >= -self.tolerance {
                    // Beyond the end of a needle a point is close to the lines of all three sides, but not inside.
                    let [from, to] = [t[k], t[(k + 1) % 3]].map(|corner| self.p(corner));
                    let (way, along) = (to - from, (p - from).dot(to - from));
                    let (length, near) = (way.length(), 2.0 * self.tolerance);
                    if inside[k] > 0.0 || along >= -near * length && along <= (length + near) * length {
                        return Some((at, inside));
                    }
                    break;
                }
                let Some(&next) = self.of.get(&(t[(k + 1) % 3], t[k])) else { break };
                at = next;
            }
        }
        None
    }

    fn set(&mut self, i: u32, t: [u32; 3]) {
        if i as usize == self.mesh.triangles.len() {
            self.mesh.triangles.push(t);
            self.mesh.surfaces.push(self.number);
        } else {
            self.mesh.triangles[i as usize] = t;
        }
        for k in 0..3 {
            self.of.insert((t[k], t[(k + 1) % 3]), i);
            self.at[t[k] as usize] = i;
        }
        self.new.insert(i);
        self.changed = true;
    }

    /// The triangles around a point that is not on the border.
    fn around(&self, point: u32) -> Option<Vec<u32>> {
        let first = self.at[point as usize];
        let (mut found, mut at) = (Vec::new(), first);
        loop {
            found.push(at);
            let t = self.mesh.triangles[at as usize];
            let k = t.iter().position(|&corner| corner == point)?;
            at = *self.of.get(&(point, t[(k + 2) % 3]))?;
            if at == first {
                return Some(found);
            }
            if found.len() > self.mesh.triangles.len() {
                return None;
            }
        }
    }

    /// Gives the face a corner at a point of its surface, and returns its number. `None` if the point is not on the face
    /// or if it lies on its border, where the next face would need it as well.
    pub fn add(&mut self, p: Vec3) -> Option<u32> {
        self.put(p, false)
    }

    /// Like `add`, and on the border the triangle of the next face gets the corner as well.
    pub fn add_also_at_the_end(&mut self, p: Vec3) -> Option<u32> {
        self.put(p, true)
    }

    fn put(&mut self, p: Vec3, may_split: bool) -> Option<u32> {
        let (t, inside) = self.find(p)?;
        let [a, b, c] = self.mesh.triangles[t as usize];
        let far = |i: u32| (self.p(i) - p).length();
        let nearest = [a, b, c].into_iter().fold(a, |best, i| if far(i) < far(best) { i } else { best });
        if far(nearest) <= 4.0 * self.tolerance {
            self.bound[nearest as usize] = true;
            return Some(nearest);
        }
        let wide = (8.0 * geom::DISTANCE * super::kiss::roundness(self.surface, p)).sqrt();
        if far(nearest) < 0.15 * wide && self.pull(nearest, p) {
            return Some(nearest);
        }
        let k = (0..3).fold(0, |least, k| if inside[k] < inside[least] { k } else { least });
        let [a, b, c] = [0, 1, 2].map(|i| self.mesh.triangles[t as usize][(k + i) % 3]);
        let over = self.of.get(&(b, a)).copied();
        let on_edge = inside[k] <= 4.0 * self.tolerance;
        let is_end = on_edge && over.is_none();
        let new = self.mesh.points.len() as u32;
        if is_end {
            if !may_split {
                return None;
            }
            self.split_beside(a, b, new)?;
        }
        self.mesh.points.push(p);
        self.at.push(NONE);
        self.border.push(is_end);
        self.bound.push(true);
        let mut first = vec![[b, c, new], [c, a, new]];
        let mut places = vec![t];
        match over {
            Some(u) if on_edge => {
                let d = self.tip(u, a, b);
                first.extend([[a, d, new], [d, b, new]]);
                self.of.remove(&(a, b));
                self.of.remove(&(b, a));
                self.fixed.remove(&(a.min(b), a.max(b)));
                places.push(u);
            }
            None if on_edge => {
                self.of.remove(&(a, b));
            }
            _ => first.push([a, b, new]),
        }
        let mut open = Vec::new();
        for (i, t) in first.into_iter().enumerate() {
            let place = places.get(i).copied().unwrap_or(self.mesh.triangles.len() as u32);
            self.set(place, t);
            open.push((t[0], t[1]));
        }
        self.settle(open);
        Some(new)
    }

    /// The triangle on the other side of the edge from a to b, which belongs to another face, will get the point `new` in
    /// it. `None` where the body ends.
    fn split_beside(&mut self, a: u32, b: u32, new: u32) -> Option<()> {
        let beside = if self.halves.contains(&(a, b)) {
            None
        } else {
            let [from, to] = [b, a].map(|i| self.corners.get(i as usize).copied());
            let (from, to) = (from?, to?);
            let is_beside = |t: &[u32; 3]| (0..3).any(|k| t[k] == from && t[(k + 1) % 3] == to);
            let u = self.whole.triangles.iter().position(is_beside)?;
            if self.whole.surfaces[u] == self.number {
                return None;
            }
            Some(u as u32)
        };
        self.splits.push(Split { a, b, new, beside });
        self.halves.extend([(a, new), (new, b)]);
        Some(())
    }

    /// Moves a free corner to a point nearby, if the triangles around it allow that.
    fn pull(&mut self, i: u32, p: Vec3) -> bool {
        if self.border[i as usize] || self.bound[i as usize] {
            return false;
        }
        let Some(around) = self.around(i) else { return false };
        let old = self.p(i);
        self.mesh.points[i as usize] = p;
        let is_fine = around.iter().all(|&t| {
            let t = self.mesh.triangles[t as usize];
            self.is_good(t) && t.iter().all(|&corner| corner == i || self.off(i, corner) <= self.reach)
        });
        if is_fine {
            self.bound[i as usize] = true;
            self.new.extend(around);
            self.changed = true;
        } else {
            self.mesh.points[i as usize] = old;
        }
        is_fine
    }

    /// Puts the other diagonal into the two triangles at an edge, and returns it.
    fn flip(&mut self, a: u32, b: u32) -> Option<(u32, u32)> {
        let (t, u) = (*self.of.get(&(a, b))?, *self.of.get(&(b, a))?);
        let (c, d) = (self.tip(t, a, b), self.tip(u, a, b));
        let is_there = self.of.contains_key(&(c, d)) || self.of.contains_key(&(d, c));
        // Between two points of the border another face may have an edge.
        if c == d || is_there || self.border[c as usize] && self.border[d as usize] {
            return None;
        }
        let new = [[a, d, c], [d, b, c]];
        if !new.iter().all(|&t| self.is_good(t)) {
            return None;
        }
        self.of.remove(&(a, b));
        self.of.remove(&(b, a));
        self.set(t, new[0]);
        self.set(u, new[1]);
        Some((c, d))
    }

    /// Flips edges as long as that brings them nearer to the surface.
    fn settle(&mut self, mut open: Vec<(u32, u32)>) {
        while let Some((a, b)) = open.pop() {
            let (Some(&t), Some(&u)) = (self.of.get(&(a, b)), self.of.get(&(b, a))) else { continue };
            if self.fixed.contains(&(a.min(b), a.max(b))) {
                continue;
            }
            let (c, d) = (self.tip(t, a, b), self.tip(u, a, b));
            if self.off(c, d) < self.off(a, b) - 1e-3 * geom::DISTANCE && self.flip(a, b).is_some() {
                open.extend([(b, c), (c, a), (a, d), (d, b)]);
            }
        }
    }

    /// Makes the straight way between two corners an edge that stays. Nothing happens where another fixed edge, the
    /// border or a corner is in the way, or where the edge would be too far from the surface. Tells whether it is there.
    pub fn force(&mut self, a: u32, b: u32) -> bool {
        let key = (a.min(b), a.max(b));
        if a == b || self.fixed.contains(&key) {
            return a != b;
        }
        if self.of.contains_key(&(a, b)) || self.of.contains_key(&(b, a)) {
            self.fixed.insert(key);
            return true;
        }
        if self.off(a, b) > self.reach {
            return false;
        }
        // A corner just beside the new edge would make a triangle that stands up from the surface.
        let wide = 0.1 * (self.p(b) - self.p(a)).length();
        let mut found = self.crossed(a, b);
        for _ in 0..4 {
            let Err(Some(on_the_way)) = found else { break };
            if !self.push(a, b, on_the_way, wide) {
                break;
            }
            found = self.crossed(a, b);
        }
        let Some(crossed) = found.ok().or_else(|| self.crossed(b, a).ok()) else { return false };
        for i in crossed.iter().flat_map(|&(x, y)| [x, y]) {
            if self.left(a, b, i).abs() < wide {
                self.push(a, b, i, wide);
            }
        }
        let mut open = VecDeque::from(crossed);
        let (mut left, mut new) = (50 * open.len() + 50, Vec::new());
        while let Some((c, d)) = open.pop_front() {
            left -= 1;
            if left == 0 {
                break;
            }
            match self.flip(c, d) {
                None => open.push_back((c, d)),
                Some((c, d)) if self.is_across(a, b, c, d) => open.push_back((c, d)),
                Some(edge) => new.push(edge),
            }
        }
        let is_there = self.of.contains_key(&(a, b)) || self.of.contains_key(&(b, a));
        if is_there {
            self.fixed.insert(key);
        }
        self.settle(new);
        is_there
    }

    /// Moves a free corner aside from the way between two others.
    fn push(&mut self, a: u32, b: u32, i: u32, wide: f64) -> bool {
        let left = self.left(a, b, i);
        let side = self.front(self.p(i)).and_then(|front| front.cross(self.p(b) - self.p(a)).unit());
        let Some(side) = side else { return false };
        let aside = self.foot(self.p(i) + side * (1.5 * wide * left.signum() - left), 0.0);
        let is_moved = self.pull(i, aside);
        if is_moved {
            self.bound[i as usize] = false;
        }
        is_moved
    }

    /// How far a point is to the left of the way from a to b, seen from the front.
    fn left(&self, a: u32, b: u32, p: u32) -> f64 {
        self.front((self.p(a) + self.p(b)) / 2.0).map_or(0.0, |front| self.left_of(front, a, b, p))
    }

    fn left_of(&self, front: Vec3, a: u32, b: u32, p: u32) -> f64 {
        let side = front.cross(self.p(b) - self.p(a));
        side.dot(self.p(p) - self.p(a)) / side.length().max(f64::MIN_POSITIVE)
    }

    /// Does the edge from c to d cross the way from a to b?
    fn is_across(&self, a: u32, b: u32, c: u32, d: u32) -> bool {
        if [a, b].contains(&c) || [a, b].contains(&d) {
            return false;
        }
        // Both from the same side: seen from the middle of a long edge, the short way can lie beside it.
        let Some(front) = self.front((self.p(a) + self.p(b)) / 2.0) else { return false };
        let left = |a: u32, b: u32, p: u32| self.left_of(front, a, b, p);
        left(a, b, c) * left(a, b, d) < 0.0 && left(c, d, a) * left(c, d, b) < 0.0
    }

    /// The edges on the straight way from one corner to another. If a corner lies on the way, that one.
    fn crossed(&self, a: u32, b: u32) -> Result<Vec<(u32, u32)>, Option<u32>> {
        let least = 0.01 * self.tolerance;
        let way = self.p(b) - self.p(a);
        let is_ahead = |x: u32, y: u32| {
            let (left, right) = (self.left(a, b, y), self.left(a, b, x));
            let cut = self.p(x) + (self.p(y) - self.p(x)) * (right / (right - left));
            right < -least && left > least && (cut - self.p(a)).dot(way) > 0.0
        };
        // The triangle at a through which the way begins: its far side runs from the right to the left.
        let start = if self.border[a as usize] { None } else { self.around(a) };
        let far_sides: Vec<(u32, u32)> = start
            .ok_or(None)?
            .into_iter()
            .filter_map(|t| {
                let t = self.mesh.triangles[t as usize];
                let k = t.iter().position(|&corner| corner == a)?;
                Some((t[(k + 1) % 3], t[(k + 2) % 3]))
            })
            .collect();
        let is_on = |i: u32| {
            let along = (self.p(i) - self.p(a)).dot(way);
            self.left(a, b, i).abs() <= least && along > 0.0 && along < way.dot(way)
        };
        let first = far_sides.iter().find(|(x, y)| is_ahead(*x, *y));
        let on_the_way = || far_sides.iter().map(|side| side.0).find(|&i| is_on(i));
        let &(mut x, mut y) = first.ok_or_else(on_the_way)?;
        let mut found = Vec::new();
        for _ in 0..1000 {
            if self.fixed.contains(&(x.min(y), x.max(y))) {
                return Err(None);
            }
            found.push((x, y));
            let z = self.tip(*self.of.get(&(y, x)).ok_or(None)?, x, y);
            if z == b {
                return Ok(found);
            }
            let left = self.left(a, b, z);
            if left > least {
                y = z;
            } else if left < -least {
                x = z;
            } else {
                return Err(if is_on(z) { Some(z) } else { None });
            }
        }
        Err(None)
    }
}

fn normal(surface: &Surface, p: Vec3) -> Option<Vec3> {
    let foot = surface.nearest(p);
    surface.normal(foot.u, foot.v)
}
