// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that are away from each other.

use super::bounds::{Bounds, Tree};
use super::meet::Groups;
use crate::Mesh;
use num::Vec3;
use std::collections::BTreeMap;

/// Whether a plane lies between two triangles with more room than `margin`. Two triangles that are apart have such a plane
/// along one of them, along one side of each, or square to one of them through a side. Where rounding hides it, they
/// count as near.
fn between(a: &[Vec3; 3], b: &[Vec3; 3], margin: f64) -> bool {
    let sides = |t: &[Vec3; 3]| [t[1] - t[0], t[2] - t[1], t[0] - t[2]];
    let (own, other) = (sides(a), sides(b));
    let apart = |way: Vec3| {
        let Some(way) = way.unit() else { return false };
        // From a corner of the first one, so that the numbers stay small far away from the origin
        let reach = |t: &[Vec3; 3]| {
            let far = t.map(|p| (p - a[0]).dot(way));
            (far[0].min(far[1]).min(far[2]), far[0].max(far[1]).max(far[2]))
        };
        let ((low, high), (from, to)) = (reach(a), reach(b));
        from > high + margin || low > to + margin
    };
    let flat = [own[0].cross(own[1]), other[0].cross(other[1])];
    flat.into_iter().any(apart)
        || own.iter().any(|&s| other.iter().any(|&t| apart(s.cross(t))))
        || own.iter().any(|&s| apart(s.cross(flat[0])))
        || other.iter().any(|&t| apart(t.cross(flat[1])))
}

/// So many directions are tried for a plane between two whole bodies.
const TRIES: usize = 60;
/// So many pairs of triangles are looked at for each triangle of two bodies. After that they count as near: joining them
/// then takes less time than this.
const PAIRS: usize = 4;

/// Whether a plane between two sets of points is found, with more room than `margin`.
///
/// The differences between the points of one and of the other fill a convex body. The search walks on it to the place
/// nearest to the origin (Gilbert 1966); the plane is square to the way there. Without one in time it answers no.
fn is_plane_between(a: &[Vec3], b: &[Vec3], margin: f64) -> bool {
    let (Some(&first), Some(&other)) = (a.first(), b.first()) else { return true };
    let least = |points: &[Vec3], way: Vec3| {
        let near = points.iter().map(|&p| (p.dot(way), p)).min_by(|x, y| x.0.total_cmp(&y.0));
        near.map_or(Vec3::ZERO, |(_, p)| p)
    };
    let mut nearest = first - other;
    for _ in 0..TRIES {
        let length = nearest.length();
        let corner = least(a, nearest) - least(b, -nearest);
        if nearest.dot(corner) > margin * length {
            return true;
        }
        let way = corner - nearest;
        let square = way.dot(way);
        if length <= margin || square == 0.0 {
            return false;
        }
        nearest = nearest + way * (-nearest.dot(way) / square).clamp(0.0, 1.0);
    }
    false
}

fn corners(body: &Mesh, t: u32) -> [Vec3; 3] {
    body.triangles[t as usize].map(|i| body.points[i as usize])
}

/// The bodies in groups: between two of different groups there is more room than `margin`, and none lies in the other.
pub fn hanging<'a>(bodies: &[&'a Mesh], margin: f64) -> Vec<Vec<&'a Mesh>> {
    let around: Vec<Bounds> = bodies.iter().map(|body| Bounds::of(&body.points).grown(margin)).collect();
    // The boxes of the triangles of a body as soon as somebody asks for them
    let mut trees: Vec<Option<Tree>> = bodies.iter().map(|_| None).collect();
    let boxed = |body: &Mesh, t: u32| Bounds::of(&corners(body, t)).grown(margin);
    let mut groups = Groups::new(bodies.len());
    let mut near = Vec::new();
    for i in 0..bodies.len() {
        for j in (0..i).filter(|&j| around[i].meets(&around[j])) {
            if groups.of(i as u32) == groups.of(j as u32) {
                continue;
            }
            // A body can only lie in another one when its box does
            let is_in = |a: &Bounds, b: &Bounds| b.holds(a.low) && b.holds(a.high);
            let (small, large) = if bodies[i].triangles.len() < bodies[j].triangles.len() { (i, j) } else { (j, i) };
            let mut touch = || {
                if is_plane_between(&bodies[i].points, &bodies[j].points, margin) {
                    return false;
                }
                let all = |body: &Mesh| (0..body.triangles.len() as u32).map(|t| (t, boxed(body, t))).collect();
                let tree = trees[large].get_or_insert_with(|| Tree::new(all(bodies[large])));
                let mut left = PAIRS * (bodies[small].triangles.len() + bodies[large].triangles.len());
                (0..bodies[small].triangles.len() as u32).any(|t| {
                    let own = boxed(bodies[small], t);
                    near.clear();
                    if own.meets(&around[large]) {
                        tree.find(&own, &mut near);
                    }
                    let own = corners(bodies[small], t);
                    let Some(rest) = left.checked_sub(near.len()) else { return true };
                    left = rest;
                    near.iter().any(|&other| !between(&own, &corners(bodies[large], other), margin))
                })
            };
            if is_in(&around[i], &around[j]) || is_in(&around[j], &around[i]) || touch() {
                groups.join(i as u32, j as u32);
            }
        }
    }
    let mut found: BTreeMap<u32, Vec<&Mesh>> = BTreeMap::new();
    for (i, &body) in bodies.iter().enumerate() {
        found.entry(groups.of(i as u32)).or_default().push(body);
    }
    found.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn a_plane_between_points() {
        // Two slanted rows whose boxes overlap, 0.5 apart
        let row = |x: f64| [v(x, 0.0, 0.0), v(x, 9.0, 9.0), v(x, 4.0, 4.0)];
        assert!(is_plane_between(&row(0.0), &row(0.5), 0.4) && !is_plane_between(&row(0.0), &row(0.5), 0.6));
        assert!(!is_plane_between(&[v(0.0, -1.0, 0.0), v(0.0, 1.0, 0.0)], &[v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0)], 0.0));
    }

    #[test]
    fn a_plane_between_triangles() {
        let one = [v(0.0, 0.0, 0.0), v(4.0, 0.0, 0.0), v(0.0, 4.0, 0.0)];
        // Above it, beside it in its plane, and through it
        let above = |by: f64| one.map(|p| p + Vec3::Z * by);
        assert!(between(&one, &above(0.1), 0.05) && !between(&one, &above(0.04), 0.05));
        let beside = [v(2.1, 2.1, 0.0), v(9.0, 2.0, 0.0), v(9.0, 9.0, 0.0)];
        assert!(between(&one, &beside, 0.1) && !between(&one, &beside, 0.2));
        assert!(!between(&one, &[v(1.0, 1.0, -1.0), v(1.0, 1.0, 1.0), v(9.0, 9.0, 0.0)], 0.0));
        // Two sides that pass each other askew, 0.5 apart
        let (a, b) = (
            [v(-9.0, 0.0, 0.0), v(9.0, 0.0, 0.0), v(0.0, 0.0, -5.0)],
            [v(0.0, -9.0, 0.5), v(0.0, 9.0, 0.5), v(0.0, 0.0, 5.0)],
        );
        assert!(between(&a, &b, 0.4) && !between(&a, &b, 0.6));
    }
}
