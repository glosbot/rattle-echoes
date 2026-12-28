// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The point of a body that is nearest to a given one.

use super::Tree;
use super::check::NONE;
use num::Vec3;

/// The point of a surface that is nearest to a given one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    /// The nearest point itself, on a facet.
    pub point: Vec3,
    /// How far it is away, in millimetres. It has no sign: `Tree::place` tells inside from outside.
    pub distance: f64,
    /// The number of the triangle it lies on. Where several meet, one of them.
    pub triangle: u32,
}

impl Tree {
    /// The nearest point of the surface, also for a point inside the solid. It lies on the facets, which are up to
    /// 0.002 mm beside a curved surface.
    pub fn nearest(&self, p: Vec3) -> Nearest {
        let mut best = (f64::INFINITY, Vec3::ZERO, 0u32);
        self.nearest_below(0, p, &mut best);
        Nearest { point: best.1, distance: best.0.sqrt(), triangle: best.2 }
    }

    /// As `nearest`, but only when it is not farther away than this. Whether a point lies on a body is answered much
    /// quicker so, above all when it does not: then hardly any box has to be opened.
    pub fn nearest_within(&self, p: Vec3, distance: f64) -> Option<Nearest> {
        let most = distance * distance;
        if self.nodes[0].bounds.square_from(p) > most {
            return None;
        }
        let mut best = (most.next_up(), Vec3::ZERO, NONE);
        self.nearest_below(0, p, &mut best);
        (best.2 != NONE).then(|| Nearest { point: best.1, distance: best.0.sqrt(), triangle: best.2 })
    }

    /// The numbers of the triangles that come this close to a point, in rising order.
    pub(crate) fn near(&self, p: Vec3, distance: f64) -> Vec<u32> {
        let mut near = Vec::new();
        let mut open = vec![0usize];
        while let Some(node) = open.pop() {
            let here = self.nodes[node];
            if here.bounds.square_from(p) > distance * distance {
                continue;
            }
            let start = here.start as usize;
            if here.count == 0 {
                open.extend([start, node + 1]);
                continue;
            }
            let own = start..start + here.count as usize;
            let is_near = |&at: &usize| square(p - nearest_on_triangle(p, &self.triangles[at])) <= distance * distance;
            near.extend(own.filter(is_near).map(|at| self.numbers[at]));
        }
        near.sort_unstable();
        near
    }

    /// Improves `best`: the square of the distance, the point and the triangle.
    fn nearest_below(&self, node: usize, p: Vec3, best: &mut (f64, Vec3, u32)) {
        let here = self.nodes[node];
        let start = here.start as usize;
        if here.count > 0 {
            for at in start..start + here.count as usize {
                let point = nearest_on_triangle(p, &self.triangles[at]);
                let square = square(p - point);
                if square < best.0 {
                    *best = (square, point, self.numbers[at]);
                }
            }
            return;
        }
        let one = (self.nodes[node + 1].bounds.square_from(p), node + 1);
        let two = (self.nodes[start].bounds.square_from(p), start);
        for (square, next) in if one.0 <= two.0 { [one, two] } else { [two, one] } {
            if square < best.0 {
                self.nearest_below(next, p, best);
            }
        }
    }
}

pub(crate) fn square(v: Vec3) -> f64 {
    v.dot(v)
}

pub(crate) fn nearest_on_line(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let along = b - a;
    let length = square(along);
    if length > 0.0 { a + along * ((p - a).dot(along) / length).clamp(0.0, 1.0) } else { a }
}

/// The foot of p on the plane of the triangle, if it lies in the triangle. It is built from the corners, so it is a
/// point of the triangle even where the plane of a needle is known badly.
pub(super) fn foot_in_triangle(p: Vec3, [a, b, c]: &[Vec3; 3]) -> Option<Vec3> {
    let (to_b, to_c, to_p) = (*b - *a, *c - *a, p - *a);
    let normal = to_b.cross(to_c);
    let size = square(normal);
    let share_b = to_p.cross(to_c).dot(normal);
    let share_c = to_b.cross(to_p).dot(normal);
    if size > 0.0 && share_b >= 0.0 && share_c >= 0.0 && share_b + share_c <= size {
        Some(*a + to_b * (share_b / size) + to_c * (share_c / size))
    } else {
        None
    }
}

/// Also right for a triangle that is only a line or a point.
pub(crate) fn nearest_on_triangle(p: Vec3, triangle: &[Vec3; 3]) -> Vec3 {
    let [a, b, c] = *triangle;
    let mut best = nearest_on_line(p, a, b);
    let others = [Some(nearest_on_line(p, b, c)), Some(nearest_on_line(p, c, a)), foot_in_triangle(p, triangle)];
    for point in others.into_iter().flatten() {
        if square(p - point) < square(p - best) {
            best = point;
        }
    }
    best
}
