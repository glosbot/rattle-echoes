// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mesh whose points have moved or whose edges have got new ones.
//!
//! Each triangle is cut where its edges have new points. If one of them would turn over in a flat face, then the whole
//! face is filled anew inside its border.

use super::fill::{Border, fill_or_overlap};
use super::grid::{Grid, Place, TIP};
use super::shape::{Edges, NONE, normal};
use crate::Mesh;
use geom::{Frame, Surface};
use num::{Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};

pub struct Change<'a> {
    pub mesh: &'a Mesh,
    pub surfaces: &'a [Surface],
    pub edges: &'a Edges,
    /// The grid that each triangle follows, if there is any.
    pub grid_of: &'a [Option<&'a Grid>],
    /// The new points on an edge, in its direction.
    pub new: BTreeMap<u32, Vec<u32>>,
    /// All points: the old ones in their new places, then the new ones.
    pub points: Vec<Vec3>,
    pub tolerance: f64,
}

impl Change<'_> {
    /// The mesh after it; or the triangles that a moved or a new point would turn over.
    pub fn make(self) -> Result<Mesh, Vec<usize>> {
        let count = self.mesh.triangles.len();
        let mut made: Vec<Option<Vec<[u32; 3]>>> = (0..count).map(|i| self.divide(i)).collect();
        // Where the new triangles of a flat face are.
        let mut home: BTreeMap<usize, usize> = BTreeMap::new();
        for i in 0..count {
            if made[i].is_some() || self.grid_of[i].is_some() {
                continue;
            }
            let Some(Surface::Plane { frame }) = self.surfaces.get(self.mesh.surfaces[i] as usize) else { continue };
            let face = self.face(i);
            if !self.is_flat(&face, frame) {
                continue;
            }
            if let Some(triangles) = self.fill(&face, frame.z) {
                for other in face {
                    made[other] = Some(Vec::new());
                    home.insert(other, i);
                }
                made[i] = Some(triangles);
            }
        }
        // Two flat faces that both leave out points of the edge between them would have an edge in common twice.
        for &edge in self.new.keys() {
            let triangles = self.edges.edges[edge as usize].triangles;
            let chain = self.chain(edge);
            let leaves_out = |t: u32| {
                let place = home.get(&(t as usize)).copied().unwrap_or(t as usize);
                let triangles = made.get(place).and_then(|made| made.as_ref());
                triangles.is_some_and(|made| made.iter().any(|t| skips(&chain, t)))
            };
            if triangles.iter().all(|&t| leaves_out(t))
                && let Some(&own) = triangles.iter().find(|&&t| !home.contains_key(&(t as usize)))
            {
                made[own as usize] = self.fan(own as usize);
            }
        }
        let folded: Vec<usize> = (0..count).filter(|&i| made[i].is_none()).collect();
        if !folded.is_empty() {
            return Err(folded);
        }
        let mut result = Mesh { points: self.points, ..Mesh::default() };
        for (triangles, &surface) in made.into_iter().flatten().zip(&self.mesh.surfaces) {
            result.surfaces.extend(triangles.iter().map(|_| surface));
            result.triangles.extend(triangles);
        }
        Ok(result)
    }

    /// The points of a side of a triangle after its first one, without the last one.
    fn between(&self, triangle: usize, k: usize) -> impl Iterator<Item = u32> {
        let edge = self.edges.of[triangle][k];
        let points = self.new.get(&edge).map_or(&[][..], |points| &points[..]);
        let is_first = self.edges.edges[edge as usize].triangles[0] == triangle as u32;
        let last = points.len().wrapping_sub(1);
        (0..points.len()).map(move |i| points[if is_first { i } else { last - i }])
    }

    /// The triangles around this one that have the same surface and follow no grid.
    fn face(&self, first: usize) -> Vec<usize> {
        let surface = self.mesh.surfaces[first];
        let mut face = vec![first];
        let mut seen = BTreeSet::from([first]);
        let mut next = 0;
        while let Some(&i) = face.get(next) {
            next += 1;
            for edge in self.edges.of[i] {
                for t in self.edges.edges[edge as usize].triangles {
                    let is_own = t != NONE && self.mesh.surfaces[t as usize] == surface;
                    if is_own && self.grid_of[t as usize].is_none() && seen.insert(t as usize) {
                        face.push(t as usize);
                    }
                }
            }
        }
        face
    }

    /// Do these triangles lie in a plane? A caller may give sides that will not be part of any result a plane that is
    /// not theirs.
    fn is_flat(&self, face: &[usize], plane: &Frame) -> bool {
        face.iter().flat_map(|&i| self.mesh.triangles[i]).all(|corner| {
            let height = plane.z.dot(self.mesh.points[corner as usize] - plane.origin);
            height.abs() <= 4.0 * self.tolerance
        })
    }

    /// The triangles inside the border of a flat face. `None` if the border crosses itself.
    fn fill(&self, face: &[usize], axis: Vec3) -> Option<Vec<[u32; 3]>> {
        let is_own: BTreeSet<usize> = face.iter().copied().collect();
        let mut area = 0.0;
        let mut border: Vec<(u32, u32)> = Vec::new();
        for &i in face {
            let t = self.mesh.triangles[i];
            let [a, b, c] = t.map(|corner| self.mesh.points[corner as usize]);
            area += (b - a).cross(c - a).dot(axis);
            for k in 0..3 {
                let [one, two] = self.edges.edges[self.edges.of[i][k] as usize].triangles;
                let other = if one as usize == i { two } else { one };
                if other != NONE && is_own.contains(&(other as usize)) {
                    continue;
                }
                let mut from = t[k];
                for to in self.between(i, k).chain([t[(k + 1) % 3]]) {
                    border.push((from, to));
                    from = to;
                }
            }
        }
        let front = if area > 0.0 { axis } else { -axis };
        inside(&self.points, &border, front)
    }

    /// The triangles that take the place of a triangle. `None` if a moved or a new point would turn one of them over.
    fn divide(&self, i: usize) -> Option<Vec<[u32; 3]>> {
        let (mesh, points, grid) = (self.mesh, &self.points, self.grid_of[i]);
        let t = mesh.triangles[i];
        let new_points = self.edges.of[i].iter().any(|edge| self.new.contains_key(edge));
        if !new_points && t.iter().all(|&corner| points[corner as usize] == mesh.points[corner as usize]) {
            return Some(vec![t]);
        }
        let front = self.front(i);
        if !new_points {
            // It may lose its height, as the ear of a flat face does whose tip moves into its base.
            let [a, b, c] = t.map(|corner| points[corner as usize]);
            let longest = [b - a, c - b, a - c].iter().map(|side| side.length()).fold(0.0, f64::max);
            let turned = (b - a).cross(c - a).dot(front) < -self.tolerance * longest;
            return if turned { None } else { Some(vec![t]) };
        }
        let is_flat = matches!(self.surfaces.get(mesh.surfaces[i] as usize), None | Some(Surface::Plane { .. }));
        if grid.is_none()
            && !is_flat
            && let Some(triangles) = self.fan(i)
        {
            return Some(triangles);
        }
        let mut triangles = Vec::new();
        for ring in strips(grid, points, self.ring(i)) {
            triangles.extend(filled(points, &ring, front)?);
        }
        Some(triangles)
    }

    /// Where a triangle looked before.
    fn front(&self, i: usize) -> Vec3 {
        let old = self.mesh.triangles[i].map(|corner| self.mesh.points[corner as usize]);
        let on = |grid: &Grid| Some(grid.frame.vector(grid.front(old.map(|p| grid.frame.local(p)))?));
        self.grid_of[i].and_then(on).unwrap_or_else(|| normal(&old))
    }

    /// The points around a triangle, the new ones too.
    fn ring(&self, i: usize) -> Vec<u32> {
        (0..3).flat_map(|k| [self.mesh.triangles[i][k]].into_iter().chain(self.between(i, k))).collect()
    }

    /// The points along an edge from one end to the other.
    fn chain(&self, edge: u32) -> Vec<u32> {
        let [from, to] = self.edges.edges[edge as usize].ends;
        let new = self.new.get(&edge).into_iter().flatten().copied();
        [from].into_iter().chain(new).chain([to]).collect()
    }

    /// The same as `divide`, with all triangles around one point and none that leaves out points of a side. Such a
    /// triangle would lie across the edge of a round face instead of in the face.
    fn fan(&self, i: usize) -> Option<Vec<[u32; 3]>> {
        let (ring, front) = (self.ring(i), self.front(i));
        let sides = self.edges.of[i].map(|edge| self.chain(edge));
        let around = |first: usize| -> Vec<[u32; 3]> {
            let at = |k: usize| ring[(first + k) % ring.len()];
            (1..ring.len() - 1).map(|k| [at(0), at(k), at(k + 1)]).collect()
        };
        let is_right = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|corner| self.points[corner as usize]);
            (b - a).cross(c - a).dot(front) > 0.0 && !sides.iter().any(|side| skips(side, t))
        };
        (0..ring.len()).map(around).find(|triangles| triangles.iter().all(is_right))
    }
}

/// Does a triangle join two points of a chain that do not follow each other?
fn skips(chain: &[u32], t: &[u32; 3]) -> bool {
    let places = t.map(|corner| chain.iter().position(|&point| point == corner));
    let far = |a: Option<usize>, b: Option<usize>| a.zip(b).is_some_and(|(a, b)| a.abs_diff(b) > 1);
    far(places[0], places[1]) || far(places[1], places[2]) || far(places[2], places[0])
}

/// Cuts the area inside a ring of points along the lines of a grid. All these lines have points on the ring.
fn strips(grid: Option<&Grid>, points: &[Vec3], ring: Vec<u32>) -> Vec<Vec<u32>> {
    let Some(grid) = grid else {
        return vec![ring];
    };
    let local: Vec<Vec3> = ring.iter().map(|&i| grid.frame.local(points[i as usize])).collect();
    let mut left: Vec<(u32, Place)> = ring.iter().map(|&point| (point, TIP)).collect();
    let around: Vec<usize> = (0..ring.len()).filter(|&i| !grid.is_tip(local[i])).collect();
    let Some(&first) = around.first() else {
        return vec![ring];
    };
    let (mut at, mut low, mut high) = (grid.place(local[first]), Place::MAX, Place::MIN);
    for (i, &own) in around.iter().enumerate() {
        left[own].1 = at;
        (low, high) = (low.min(at), high.max(at));
        at += grid.steps(local[own], local[around[(i + 1) % around.len()]]);
    }
    if at != left[first].1 {
        return vec![ring];
    }
    let mut parts = Vec::new();
    for line in (low + 1..high).filter(|place| place % 2 == 0) {
        let on: Vec<usize> = (0..left.len()).filter(|&i| left[i].1 == line || left[i].1 == TIP).collect();
        let [a, b] = on[..] else {
            continue;
        };
        let inner = left[a..=b].to_vec();
        let outer = [&left[b..], &left[..=a]].concat();
        let (below, above) = if inner.iter().any(|p| p.1 < line) { (inner, outer) } else { (outer, inner) };
        if below.len() > 2 && above.len() > 2 {
            parts.push(below.iter().map(|p| p.0).collect());
            left = above;
        }
    }
    parts.push(left.iter().map(|p| p.0).collect());
    parts
}

/// The triangles inside a ring of points, which look the way of `front`. `None` if the ring crosses itself.
fn filled(points: &[Vec3], ring: &[u32], front: Vec3) -> Option<Vec<[u32; 3]>> {
    let (flat, up) = shadow(front);
    let places: Vec<Vec2> = ring.iter().map(|&i| flat(points[i as usize])).collect();
    let count = ring.len() as u32;
    let borders: Vec<Border> = (0..count).map(|i| Border { from: i, to: (i + 1) % count, count: 1 }).collect();
    let (triangles, clean) = fill_or_overlap(&places, &borders);
    let right = clean && triangles.len() == ring.len() - 2 && triangles.iter().all(|t| (t.1 > 0) == (up > 0.0));
    let turn = |t: [u32; 3]| if up > 0.0 { t } else { [t[0], t[2], t[1]] };
    if right { Some(triangles.iter().map(|t| turn(t.0).map(|i| ring[i as usize])).collect()) } else { None }
}

/// The triangles inside a border of one or several rings, which look the way of `front`; the area is to the left of the
/// border for whoever looks against `front`. `None` if the border crosses itself.
fn inside(points: &[Vec3], border: &[(u32, u32)], front: Vec3) -> Option<Vec<[u32; 3]>> {
    let mut used: Vec<u32> = border.iter().map(|side| side.0).collect();
    used.sort_unstable();
    used.dedup();
    let place = |point: u32| used.binary_search(&point).ok().map(|place| place as u32);
    let (flat, up) = shadow(front);
    let places: Vec<Vec2> = used.iter().map(|&i| flat(points[i as usize])).collect();
    let border = border.iter().map(|&(from, to)| Some(Border { from: place(from)?, to: place(to)?, count: 1 }));
    let (triangles, clean) = fill_or_overlap(&places, &border.collect::<Option<Vec<_>>>()?);
    let is_right = clean && triangles.iter().all(|t| t.1 == if up > 0.0 { 1 } else { -1 });
    let turn = |t: [u32; 3]| if up > 0.0 { t } else { [t[0], t[2], t[1]] };
    is_right.then(|| triangles.iter().map(|t| turn(t.0).map(|i| used[i as usize])).collect())
}

/// How to look at something flat along the axis that is nearest to its normal, and the normal's part along this axis.
fn shadow(front: Vec3) -> (fn(Vec3) -> Vec2, f64) {
    let (x, y, z) = (front.x.abs(), front.y.abs(), front.z.abs());
    if z >= x && z >= y {
        (|p| Vec2::new(p.x, p.y), front.z)
    } else if x >= y {
        (|p| Vec2::new(p.y, p.z), front.x)
    } else {
        (|p| Vec2::new(p.z, p.x), front.y)
    }
}
