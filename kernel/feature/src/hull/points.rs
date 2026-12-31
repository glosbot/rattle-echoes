// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull of points, without rounding: which points are corners and which triangles lie between them is decided by
//! signs that are always right.
//!
//! Quickhull (Barber, Dobkin, Huhdanpaa, 1996): each triangle keeps the points in front of it; the farthest of them becomes
//! a corner, and the triangles that it sees make room for a fan around it.

use crate::outline::SAME;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3, side_of_plane};
use std::cmp::Ordering::Greater;
use std::collections::{BTreeMap, BTreeSet};

/// Points this close to a plane, in millimetres, lie in the flat face there.
const FLAT: f64 = 1e-7;

/// The corners of the hull and its triangles, which look outwards and hold numbers of points.
pub(super) struct Corners {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

/// One triangle while the hull grows.
struct Side {
    corners: [u32; 3],
    /// The triangle behind each edge; edge i runs from corner i to the next.
    beside: [usize; 3],
    /// The points in front of it that no other triangle has taken.
    front: Vec<u32>,
    gone: bool,
}

/// The hull of points. `None` when all of them lie in one plane, on one line or in one place.
pub(super) fn corners(all: &[Vec3]) -> Result<Option<Corners>> {
    if !all.iter().all(|p| p.is_finite()) {
        return Err(Error::argument("a hull of points that are not numbers"));
    }
    let points = apart(all);
    let Some(first) = first(&points) else { return Ok(None) };
    let mut sides: Vec<Side> = Vec::new();
    let [a, b, c, d] = first;
    // Each triangle of the first tetrahedron looks away from the fourth corner
    for (corners, beside) in
        [([a, b, c], [1, 2, 3]), ([b, a, d], [0, 3, 2]), ([c, b, d], [0, 1, 3]), ([a, c, d], [0, 2, 1])]
    {
        sides.push(Side { corners, beside, front: Vec::new(), gone: false });
    }
    let rest: Vec<u32> = (0..points.len() as u32).filter(|i| !first.contains(i)).collect();
    share(&points, &mut sides, &[0, 1, 2, 3], &rest);
    let mut next = 0;
    while next < sides.len() {
        if sides[next].gone || sides[next].front.is_empty() {
            next += 1;
            continue;
        }
        grow(&points, &mut sides, next)?;
    }
    let mut numbers = BTreeMap::new();
    let mut result = Corners { points: Vec::new(), triangles: Vec::new() };
    for side in sides.iter().filter(|side| !side.gone) {
        result.triangles.push(side.corners.map(|corner| {
            *numbers.entry(corner).or_insert_with(|| {
                result.points.push(points[corner as usize]);
                result.points.len() as u32 - 1
            })
        }));
    }
    Ok(Some(result))
}

/// The points without those that lie within `SAME` of an earlier one.
fn apart(all: &[Vec3]) -> Vec<Vec3> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&i, &j| all[i].x.total_cmp(&all[j].x).then(i.cmp(&j)));
    let mut gone = vec![false; all.len()];
    for (k, &i) in order.iter().enumerate() {
        for &j in order[k + 1..].iter().take_while(|&&j| all[j].x - all[i].x <= SAME) {
            if (all[i] - all[j]).length() <= SAME && !gone[i] && !gone[j] {
                gone[i.max(j)] = true;
            }
        }
    }
    all.iter().zip(gone).filter(|(_, gone)| !gone).map(|(p, _)| *p).collect()
}

/// Four corners of a tetrahedron that is as thick as can be found quickly; seen from outside, the first three turn
/// counter-clockwise.
fn first(points: &[Vec3]) -> Option<[u32; 4]> {
    let farthest =
        |size: &dyn Fn(Vec3) -> f64| (0..points.len()).max_by(|&i, &j| size(points[i]).total_cmp(&size(points[j])));
    let a = farthest(&|p| -p.x)?;
    let b = farthest(&|p| (p - points[a]).length())?;
    let way = (points[b] - points[a]).unit()?;
    let c = farthest(&|p| (p - points[a]).cross(way).length())?;
    let normal = (points[b] - points[a]).cross(points[c] - points[a]).unit()?;
    let d = farthest(&|p| (p - points[a]).dot(normal).abs())?;
    // Thinner than this it is a flat area
    if (points[c] - points[a]).cross(way).length() <= SAME || (points[d] - points[a]).dot(normal).abs() <= SAME {
        return None;
    }
    let above = side_of_plane(points[a], points[b], points[c], points[d]) == Greater;
    let [a, b, c, d] = [a, b, c, d].map(|i| i as u32);
    Some(if above { [b, a, c, d] } else { [a, b, c, d] })
}

fn sees(points: &[Vec3], side: &Side, point: u32) -> bool {
    let [a, b, c] = side.corners.map(|corner| points[corner as usize]);
    side_of_plane(a, b, c, points[point as usize]) == Greater
}

/// Gives each point to the first triangle that has it in front.
fn share(points: &[Vec3], sides: &mut [Side], new: &[usize], rest: &[u32]) {
    for &point in rest {
        if let Some(&side) = new.iter().find(|&&side| sees(points, &sides[side], point)) {
            sides[side].front.push(point);
        }
    }
}

/// Makes the farthest point in front of a triangle a corner.
fn grow(points: &[Vec3], sides: &mut Vec<Side>, from: usize) -> Result<()> {
    let [a, b, c] = sides[from].corners.map(|corner| points[corner as usize]);
    let normal = (b - a).cross(c - a);
    let height = |p: &u32| (points[*p as usize] - a).dot(normal);
    let top = sides[from].front.iter().copied().max_by(|p, q| height(p).total_cmp(&height(q)));
    let top = top.ok_or_else(|| Error::broken("a hull without a farthest point"))?;
    // All triangles that the point sees hang together
    let mut seen = vec![from];
    sides[from].gone = true;
    let mut rim: BTreeMap<u32, (u32, usize)> = BTreeMap::new();
    let mut i = 0;
    while i < seen.len() {
        let side = seen[i];
        for k in 0..3 {
            let other = sides[side].beside[k];
            if sides[other].gone {
                continue;
            }
            if sees(points, &sides[other], top) {
                sides[other].gone = true;
                seen.push(other);
            } else {
                rim.insert(sides[side].corners[k], (sides[side].corners[(k + 1) % 3], other));
            }
        }
        i += 1;
    }
    let first = sides.len();
    let (&start, _) = rim.first_key_value().ok_or_else(|| Error::broken("a hull without a rim"))?;
    let mut at = start;
    let count = rim.len();
    for k in 0..count {
        let &(to, other) = rim.get(&at).ok_or_else(|| Error::broken("the rim of a hull is open"))?;
        let beside = [other, first + (k + 1) % count, first + (k + count - 1) % count];
        let back = sides[other].corners.iter().position(|&corner| corner == to);
        let back = back.ok_or_else(|| Error::broken("two sides of a hull do not share their edge"))?;
        sides[other].beside[back] = first + k;
        sides.push(Side { corners: [at, to, top], beside, front: Vec::new(), gone: false });
        at = to;
    }
    if at != start {
        return Err(Error::broken("the rim of a hull is no ring"));
    }
    let mut rest = Vec::new();
    for side in seen {
        rest.append(&mut sides[side].front);
    }
    rest.retain(|&point| point != top);
    let new: Vec<usize> = (first..sides.len()).collect();
    share(points, sides, &new, &rest);
    Ok(())
}

/// The corners of the hull that stay corners when neighbours in one plane are one flat face. `None` as for `corners`.
///
/// Sums of points come in heaps along the edges and on the faces, each a few last digits off: these make slivers.
pub(super) fn real_corners(all: &[Vec3]) -> Result<Option<Corners>> {
    let Some(mut found) = corners(all)? else { return Ok(None) };
    for _ in 0..4 {
        let (sides, _) = found.sides()?;
        let mut beside: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); found.points.len()];
        for (t, side) in found.triangles.iter().zip(&sides) {
            for corner in t {
                beside[*corner as usize].insert(*side);
            }
        }
        if beside.iter().all(|sides| sides.len() > 2) {
            break;
        }
        let real: Vec<Vec3> =
            found.points.iter().zip(&beside).filter(|(_, sides)| sides.len() > 2).map(|(p, _)| *p).collect();
        found = corners(&real)?.ok_or_else(|| Error::broken("a hull whose corners lie in one plane"))?;
    }
    Ok(Some(found))
}

/// The number of the flat face of each triangle, and a point and the normal of each of these faces.
type Sides = (Vec<usize>, Vec<(Vec3, Vec3)>);

impl Corners {
    /// The number of the flat face to which each triangle belongs, and a point and the normal of each of these faces.
    fn sides(&self) -> Result<Sides> {
        let Corners { points, triangles } = self;
        let at = |t: &[u32; 3]| t.map(|i| points[i as usize]);
        let area = |t: &[u32; 3]| {
            let [a, b, c] = at(t);
            (b - a).cross(c - a)
        };
        let mut beside: BTreeMap<[u32; 2], usize> = BTreeMap::new();
        for (number, t) in triangles.iter().enumerate() {
            for k in 0..3 {
                beside.insert([t[k], t[(k + 1) % 3]], number);
            }
        }
        // From the largest triangle on, whose plane is the most certain one
        let mut order: Vec<usize> = (0..triangles.len()).collect();
        order.sort_by(|&i, &j| area(&triangles[j]).length().total_cmp(&area(&triangles[i]).length()));
        let mut sides: Vec<Option<usize>> = vec![None; triangles.len()];
        let mut planes = Vec::new();
        for start in order {
            if sides[start].is_some() {
                continue;
            }
            let normal = area(&triangles[start]).unit();
            let normal = normal.ok_or_else(|| Error::broken("a side of a hull without an area"))?;
            let origin = points[triangles[start][0] as usize];
            sides[start] = Some(planes.len());
            let mut waiting = vec![start];
            while let Some(side) = waiting.pop() {
                let t = triangles[side];
                for k in 0..3 {
                    let other = beside.get(&[t[(k + 1) % 3], t[k]]).copied();
                    let other = other.ok_or_else(|| Error::broken("a hull with an open side"))?;
                    let [a, b, c] = at(&triangles[other]);
                    let flat = [a, b, c].iter().all(|p| (*p - origin).dot(normal).abs() <= FLAT);
                    // The last digits decide where a sliver looks
                    let long = [b - a, c - b, a - c].iter().map(|side| side.length()).fold(0.0, f64::max);
                    let looks = area(&triangles[other]).dot(normal) >= -FLAT * long;
                    if sides[other].is_none() && flat && looks {
                        sides[other] = Some(planes.len());
                        waiting.push(other);
                    }
                }
            }
            planes.push((origin, normal));
        }
        Ok((sides.into_iter().flatten().collect(), planes))
    }

    /// The hull as a body. Neighbours that lie in one plane become one flat face.
    pub fn body(self, shapes: &mut Shapes) -> Result<Body> {
        let (sides, planes) = self.sides()?;
        let mut taken: BTreeSet<u32> = BTreeSet::new();
        let mut numbers = Vec::new();
        for (origin, normal) in planes {
            let frame =
                Frame::around(origin, normal).ok_or_else(|| Error::broken("a side of a hull without a normal"))?;
            let mut surface = shapes.number(Surface::Plane { frame });
            // Two faces of a hull never lie in one plane, but they can come closer than the table tells apart
            if !taken.insert(surface) {
                surface = shapes.surfaces.len() as u32;
                shapes.surfaces.push(Surface::Plane { frame });
                taken.insert(surface);
            }
            numbers.push(surface);
        }
        let surfaces: Vec<u32> = sides.into_iter().map(|side| numbers[side]).collect();
        let mesh = Mesh { points: self.points, triangles: self.triangles, surfaces };
        mesh.check().map_err(|why| Error::broken(format!("the hull of points: {why}")))?;
        Ok(Body { mesh, solid: true })
    }
}
