// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull of a body, and how deep a place lies below it.

use crate::Subject;
use num::{Error, Result, Vec2, Vec3, side_of_line, side_of_plane};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// The smallest convex body around some points, as the planes of its sides.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    /// The corners of its triangles, counter-clockwise from outside.
    pub triangles: Vec<[Vec3; 3]>,
    /// The normal of each different side, and how far its plane lies from the origin along it.
    planes: Vec<(Vec3, f64)>,
}

/// A triangle whose height is a smaller part of its longest side than this has no normal that means something.
const NEEDLE: f64 = 1e-9;

struct Side {
    corners: [usize; 3],
    /// The sides beyond the edges from corner 0, 1 and 2 on.
    beyond: [usize; 3],
    /// Points in front of it that no other side has taken.
    before: Vec<usize>,
    gone: bool,
}

impl Hull {
    /// Of points of which not all lie in one plane; else it is refused. The signs that decide are computed without
    /// rounding (Barber, Dobkin and Huhdanpaa, 1996, describe the order of the steps).
    pub fn of(points: &[Vec3]) -> Result<Hull> {
        if points.iter().any(|p| !p.is_finite()) {
            return Err(Error::argument("the points of a hull must be finite"));
        }
        let mut points: Vec<Vec3> = points.to_vec();
        points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)));
        points.dedup();
        let flat = || Error::refused("a hull needs points that do not all lie in one plane");
        let far =
            |rank: &dyn Fn(Vec3) -> f64| (0..points.len()).max_by(|&a, &b| rank(points[a]).total_cmp(&rank(points[b])));
        let a = 0;
        let b = far(&|p| (p - points[a]).length()).filter(|&b| b != a).ok_or_else(flat)?;
        let along = points[b] - points[a];
        let c = far(&|p| along.cross(p - points[a]).length()).ok_or_else(flat)?;
        let normal = along.cross(points[c] - points[a]);
        let d = far(&|p| normal.dot(p - points[a]).abs()).ok_or_else(flat)?;
        // The fourth corner has to lie behind the first side.
        let (b, c) = match front(&points, [a, b, c], d) {
            Ordering::Equal => return Err(flat()),
            FRONT => (c, b),
            _ => (b, c),
        };
        let mut sides = vec![
            Side::new([a, b, c], [3, 2, 1]),
            Side::new([a, c, d], [0, 2, 3]),
            Side::new([c, b, d], [0, 3, 1]),
            Side::new([b, a, d], [0, 1, 2]),
        ];
        for p in 0..points.len() {
            if let Some(side) = (0..4).find(|&s| front_of(&points, sides[s].corners, p)) {
                sides[side].before.push(p);
            }
        }
        let mut open: Vec<usize> = (0..4).collect();
        while let Some(at) = open.pop() {
            if sides[at].gone || sides[at].before.is_empty() {
                continue;
            }
            let [a, b, c] = sides[at].corners.map(|i| points[i]);
            let normal = (b - a).cross(c - a);
            let height = |&p: &usize| normal.dot(points[p] - a);
            let Some(top) = sides[at].before.iter().copied().max_by(|p, q| height(p).total_cmp(&height(q))) else {
                continue;
            };
            // Everything that the new corner sees goes away; the rim of it gets new sides.
            let mut seen = vec![at];
            sides[at].gone = true;
            let mut rim: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
            let mut next = 0;
            while next < seen.len() {
                let now = seen[next];
                next += 1;
                for k in 0..3 {
                    let other = sides[now].beyond[k];
                    if sides[other].gone {
                        continue;
                    }
                    let (from, to) = (sides[now].corners[k], sides[now].corners[(k + 1) % 3]);
                    // A new side over an edge in line with the corner would have no area.
                    if front_of(&points, sides[other].corners, top) || in_line(points[from], points[to], points[top]) {
                        sides[other].gone = true;
                        seen.push(other);
                    }
                }
            }
            for &now in &seen {
                for k in 0..3 {
                    let other = sides[now].beyond[k];
                    if !sides[other].gone {
                        rim.insert(sides[now].corners[k], (sides[now].corners[(k + 1) % 3], other));
                    }
                }
            }
            let first = sides.len();
            let broken = || Error::broken("the rim of a hull is not closed");
            let Some((&start, _)) = rim.iter().next() else { return Err(broken()) };
            let (mut from, count) = (start, rim.len());
            for k in 0..count {
                let &(to, other) = rim.get(&from).ok_or_else(broken)?;
                let (before, after) = (first + (k + count - 1) % count, first + (k + 1) % count);
                sides.push(Side::new([from, to, top], [other, after, before]));
                let place = sides[other].corners.iter().position(|&i| i == to).ok_or_else(broken)?;
                sides[other].beyond[place] = first + k;
                from = to;
            }
            if from != start {
                return Err(broken());
            }
            for now in seen {
                for p in std::mem::take(&mut sides[now].before) {
                    if p == top {
                        continue;
                    }
                    if let Some(side) = (first..first + count).find(|&s| front_of(&points, sides[s].corners, p)) {
                        sides[side].before.push(p);
                    }
                }
            }
            open.extend(first..first + count);
        }
        let left = sides.iter().filter(|side| !side.gone);
        let triangles: Vec<[Vec3; 3]> = left.map(|side| side.corners.map(|i| points[i])).collect();
        let mut planes: Vec<(Vec3, f64)> = Vec::new();
        for [a, b, c] in &triangles {
            let across = (*b - *a).cross(*c - *a);
            let longest = (*b - *a).length().max((*c - *b).length()).max((*a - *c).length());
            // The normal of a needle is rounding alone. Its neighbours stand for it, as closely as it is narrow.
            if across.length() <= NEEDLE * longest * longest {
                continue;
            }
            if let Some(normal) = across.unit() {
                planes.push((normal, normal.dot(*a)));
            }
        }
        let key = |plane: &(Vec3, f64)| [plane.0.x, plane.0.y, plane.0.z].map(|x| (x * 1e9).round() as i64);
        planes.sort_by_key(key);
        planes.dedup_by_key(|plane| key(plane));
        Ok(Hull { triangles, planes })
    }

    /// How deep a point lies below the hull, by the shortest way out of it: 0 on it. In front of it the
    /// number is below 0 and says how far the point lies before the plane of a side, which can be less than its distance.
    pub fn depth(&self, p: Vec3) -> f64 {
        self.planes.iter().map(|(normal, far)| far - normal.dot(p)).fold(f64::INFINITY, f64::min)
    }

    /// How far it is from a point in the hull to its skin in a direction. An `Argument` for a direction without a length.
    pub fn depth_along(&self, p: Vec3, way: Vec3) -> Result<f64> {
        let way = way.unit().ok_or_else(|| Error::argument("a depth needs a direction"))?;
        let ahead = self.planes.iter().filter(|(normal, _)| normal.dot(way) > 1e-12);
        let far = ahead.map(|(normal, far)| (far - normal.dot(p)) / normal.dot(way)).fold(f64::INFINITY, f64::min);
        Ok(far.max(0.0))
    }
}

impl Side {
    fn new(corners: [usize; 3], beyond: [usize; 3]) -> Side {
        Side { corners, beyond, before: Vec::new(), gone: false }
    }
}

/// The sign that a point before a side has, for these corners.
fn front(points: &[Vec3], corners: [usize; 3], p: usize) -> Ordering {
    let [a, b, c] = corners.map(|i| points[i]);
    side_of_plane(a, b, c, points[p])
}

/// Whether a point lies before a side, on the side from which its corners go counter-clockwise.
fn front_of(points: &[Vec3], corners: [usize; 3], p: usize) -> bool {
    front(points, corners, p) == FRONT
}

const FRONT: Ordering = Ordering::Greater;

/// Whether three points lie on one line, without rounding.
fn in_line(a: Vec3, b: Vec3, c: Vec3) -> bool {
    let is_flat = |pick: fn(Vec3) -> Vec2| side_of_line(pick(a), pick(b), pick(c)) == Ordering::Equal;
    is_flat(|p| Vec2::new(p.x, p.y)) && is_flat(|p| Vec2::new(p.y, p.z)) && is_flat(|p| Vec2::new(p.z, p.x))
}

impl Subject<'_> {
    /// The convex hull of the body. How deep a place lies in a pocket is [`Hull::depth`] there. It is made of the facets,
    /// so a round outside can be up to 0.002 mm too small.
    pub fn hull(&self) -> Result<Hull> {
        Hull::of(&self.body.mesh.points)
    }
}
