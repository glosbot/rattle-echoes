// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points and straight pieces, decided without rounding faults.

use num::{Vec2, side_of_line};

/// 1 when c lies left of the way from a to b, -1 when it lies right of it, 0 when it is exactly in line.
pub fn turn(a: Vec2, b: Vec2, c: Vec2) -> i8 {
    side_of_line(a, b, c) as i8
}

/// Does p lie on the straight piece from a to b, its ends not counted?
pub fn between(p: Vec2, a: Vec2, b: Vec2) -> bool {
    p != a && p != b && in_box(p, a, b) && turn(a, b, p) == 0
}

pub fn in_box(p: Vec2, a: Vec2, b: Vec2) -> bool {
    p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
}

/// Do the straight pieces a b and c d cross in a point that is no end of either?
pub fn cross_inside(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0
}

/// From left to right, and from below when both lie on one vertical line.
pub fn before(a: Vec2, b: Vec2) -> bool {
    a.x < b.x || a.x == b.x && a.y < b.y
}

/// How far p lies from the line through a and b.
pub fn height(a: Vec2, b: Vec2, p: Vec2) -> f64 {
    if a == b { (p - a).length() } else { ((b - a).cross(p - a) / (b - a).length()).abs() }
}

/// How far one of two pieces that cross would have to move, at one end, to let the other one pass.
pub fn crossing_depth(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f64 {
    height(a, b, c).min(height(a, b, d)).min(height(c, d, a)).min(height(c, d, b))
}

/// The area inside a closed loop of points: positive when it runs counter-clockwise.
pub fn area_of(points: &[Vec2]) -> f64 {
    let Some(&first) = points.first() else { return 0.0 };
    points.windows(2).map(|p| (p[0] - first).cross(p[1] - first)).sum::<f64>() / 2.0
}
