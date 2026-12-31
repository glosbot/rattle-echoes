// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points of a plane: their convex rim, the smallest rectangle and the smallest circle around them.

use num::{Vec2, side_of_line};
use std::cmp::Ordering;

/// The corners of the convex hull, counter-clockwise, as numbers of the points (Andrew's monotone chain).
pub(super) fn rim(points: &[Vec2]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| points[a].x.total_cmp(&points[b].x).then(points[a].y.total_cmp(&points[b].y)));
    order.dedup_by(|&mut a, &mut b| points[a] == points[b]);
    if order.len() < 3 {
        return order;
    }
    let mut hull: Vec<usize> = Vec::with_capacity(order.len() + 1);
    for half in 0..2 {
        let start = hull.len();
        let turns = |hull: &[usize], p: usize| {
            let n = hull.len();
            side_of_line(points[hull[n - 2]], points[hull[n - 1]], points[p]) != Ordering::Greater
        };
        let mut add = |p: usize| {
            while hull.len() >= start + 2 && turns(&hull, p) {
                hull.pop();
            }
            hull.push(p);
        };
        if half == 0 {
            order.iter().for_each(|&p| add(p));
        } else {
            order.iter().rev().for_each(|&p| add(p));
        }
        hull.pop();
    }
    hull
}

/// The direction of one side (length 1) of the rectangle flush with a side of the hull that makes `cost(width, height)`
/// smallest (rotating calipers, Toussaint 1983). `hull` are the corners of a convex polygon, counter-clockwise.
pub(super) fn rectangle(hull: &[Vec2], cost: &dyn Fn(f64, f64) -> f64) -> Vec2 {
    let n = hull.len();
    let mut best = Vec2::new(1.0, 0.0);
    let mut best_cost = f64::INFINITY;
    if n < 3 {
        let along = if n == 2 { (hull[1] - hull[0]).unit() } else { None };
        return along.unwrap_or(best);
    }
    // The corners that lie farthest along the side, across it and against it.
    let mut at = [0usize; 3];
    let mut found = false;
    for i in 0..n {
        let Some(side) = (hull[(i + 1) % n] - hull[i]).unit() else { continue };
        let across = Vec2::new(-side.y, side.x);
        let ways = [side, across, Vec2::new(-side.x, -side.y)];
        for (at, way) in at.iter_mut().zip(ways) {
            if !found {
                for j in 0..n {
                    if way.dot(hull[j]) > way.dot(hull[*at]) {
                        *at = j;
                    }
                }
            } else {
                for _ in 0..n {
                    if way.dot(hull[(*at + 1) % n]) >= way.dot(hull[*at]) { *at = (*at + 1) % n } else { break }
                }
            }
        }
        found = true;
        let width = side.dot(hull[at[0]] - hull[at[2]]);
        let height = across.dot(hull[at[1]] - hull[i]);
        let value = cost(width, height);
        if value < best_cost {
            best_cost = value;
            best = side;
        }
    }
    best
}

/// A circle.
#[derive(Clone, Copy)]
pub(super) struct Circle {
    pub centre: Vec2,
    pub radius: f64,
}

impl Circle {
    fn holds(&self, p: Vec2) -> bool {
        (p - self.centre).length() <= self.radius * (1.0 + 1e-12) + 1e-12
    }

    fn of_two(a: Vec2, b: Vec2) -> Circle {
        let centre = (a + b) / 2.0;
        Circle { centre, radius: (a - centre).length().max((b - centre).length()) }
    }

    /// The smallest circle with three points: through all, or the one of the farthest two when they are in line.
    fn of_three(a: Vec2, b: Vec2, c: Vec2) -> Circle {
        for (p, q, r) in [(a, b, c), (b, c, a), (c, a, b)] {
            let circle = Circle::of_two(p, q);
            if circle.holds(r) {
                return circle;
            }
        }
        let (u, v) = (b - a, c - a);
        let twice = 2.0 * u.cross(v);
        let (uu, vv) = (u.dot(u), v.dot(v));
        let centre = a + Vec2::new(v.y * uu - u.y * vv, u.x * vv - v.x * uu) / twice;
        let radius = (a - centre).length().max((b - centre).length()).max((c - centre).length());
        Circle { centre, radius }
    }
}

/// The smallest circle around the points (Welzl 1991, in its three loops). The points should come in a mixed order.
pub(super) fn circle(points: &[Vec2]) -> Circle {
    let mut found = Circle { centre: points.first().copied().unwrap_or(Vec2::ZERO), radius: 0.0 };
    for i in 1..points.len() {
        if found.holds(points[i]) {
            continue;
        }
        found = Circle { centre: points[i], radius: 0.0 };
        for j in 0..i {
            if found.holds(points[j]) {
                continue;
            }
            found = Circle::of_two(points[i], points[j]);
            for k in 0..j {
                if !found.holds(points[k]) {
                    found = Circle::of_three(points[i], points[j], points[k]);
                }
            }
        }
    }
    found
}
