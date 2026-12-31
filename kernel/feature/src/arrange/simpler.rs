// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Polygons made simpler for the search, only ever by adding material: what no part can use is filled up.

use num::{Vec2, side_of_line};
use std::cmp::Ordering;

/// The numbers of the corners of the convex hull, counter-clockwise, those on its sides too (Andrew, "Another efficient
/// algorithm for convex hulls in two dimensions", 1979).
fn hull(points: &[Vec2]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| points[a].x.total_cmp(&points[b].x).then(points[a].y.total_cmp(&points[b].y)));
    let mut found: Vec<usize> = Vec::with_capacity(points.len() + 1);
    for _ in 0..2 {
        let start = found.len();
        for &i in &order {
            while found.len() >= start + 2
                && side_of_line(points[found[found.len() - 2]], points[found[found.len() - 1]], points[i])
                    == Ordering::Less
            {
                found.pop();
            }
            found.push(i);
        }
        found.pop();
        order.reverse();
    }
    found
}

/// The width of a polygon where it is narrowest: the smallest distance of two parallel lines that hold it.
pub fn width(points: &[Vec2]) -> f64 {
    let corners = hull(points);
    let mut least = f64::INFINITY;
    for i in 0..corners.len() {
        let (a, b) = (points[corners[i]], points[corners[(i + 1) % corners.len()]]);
        let length = (b - a).length();
        if length > 0.0 {
            let far = corners.iter().map(|&c| (b - a).cross(points[c] - a).abs() / length).fold(0.0, f64::max);
            least = least.min(far);
        }
    }
    if least.is_finite() { least } else { 0.0 }
}

/// Fills what is too small for every part: holes whose box is narrower than `room`, and bays of the outer border whose
/// mouth is shorter than `room` (the teeth of a wheel). `room` is the width of the narrowest part and twice the gap.
pub fn fill(loops: &mut Vec<Vec<Vec2>>, room: f64) {
    let Some(outer) = loops.first_mut() else { return };
    let mut corners = hull(outer);
    corners.sort_unstable();
    let count = outer.len();
    let mut keep = vec![true; count];
    for (k, &from) in corners.iter().enumerate() {
        let to = corners[(k + 1) % corners.len()];
        if (outer[to] - outer[from]).length() < room {
            let mut i = (from + 1) % count;
            while i != to {
                keep[i] = false;
                i = (i + 1) % count;
            }
        }
    }
    if keep.iter().any(|k| !k) && keep.iter().filter(|k| **k).count() >= 3 {
        let mut kept = keep.iter();
        outer.retain(|_| kept.next() == Some(&true));
    }
    let mut number = 0;
    loops.retain(|ring| {
        number += 1;
        let wide = |of: fn(&Vec2) -> f64| {
            let (low, high) =
                ring.iter().map(of).fold((f64::MAX, f64::MIN), |(l, h), x| (f64::min(l, x), f64::max(h, x)));
            high - low >= room
        };
        number == 1 || (wide(|p| p.x) && wide(|p| p.y))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(corners: &[[f64; 2]]) -> Vec<Vec2> {
        corners.iter().map(|c| Vec2::new(c[0], c[1])).collect()
    }

    #[test]
    fn width_is_where_it_is_narrowest() {
        let slanted = ring(&[[0.0, 0.0], [30.0, 40.0], [26.0, 43.0], [-4.0, 3.0]]);
        assert!((width(&slanted) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn only_narrow_bays_and_holes_are_filled() {
        // A bay with a mouth of 4 and a depth of 6 in the upper side, a hole of 3 x 3 and one of 10 x 10.
        let outer =
            ring(&[[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [22.0, 30.0], [20.0, 24.0], [18.0, 30.0], [0.0, 30.0]]);
        let small = ring(&[[2.0, 2.0], [2.0, 5.0], [5.0, 5.0], [5.0, 2.0]]);
        let large = ring(&[[10.0, 10.0], [10.0, 20.0], [20.0, 20.0], [20.0, 10.0]]);
        let mut loops = vec![outer.clone(), small.clone(), large.clone()];
        fill(&mut loops, 3.5);
        assert_eq!(loops, vec![outer.clone(), large.clone()]);
        let mut loops = vec![outer, small, large.clone()];
        fill(&mut loops, 5.0);
        assert_eq!(loops[0].len(), 6);
        assert_eq!(loops[1], large);
    }
}
