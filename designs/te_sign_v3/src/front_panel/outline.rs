// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The outline of a panel as it is cut: without crossings, and a little smaller than the place where it lies.

use crate::plane::{Point, distance, sides, signed_area};
use cad::python::sum;

/// The corners of a panel in their right order. In the plan a panel can cross itself where its sides were put together
/// (P5 does).
///
/// They are sorted by their direction from the middle, which is right for a panel that has a middle from which all of it
/// can be seen. When the area changes by 3 % or more it is no such panel; then it stays as it is, and Fusion refuses it.
pub fn untangled(corners: &[Point]) -> Vec<Point> {
    if !crosses_itself(corners) {
        return corners.to_vec();
    }
    let mean = |axis: fn(&Point) -> f64| sum(corners.iter().map(axis)) / corners.len() as f64;
    let middle = (mean(|corner| corner.0), mean(|corner| corner.1));
    let direction = |at: &Point| (at.1 - middle.1).atan2(at.0 - middle.0);
    let mut sorted = corners.to_vec();
    sorted.sort_by(|a, b| direction(a).total_cmp(&direction(b)));
    let (before, after) = (signed_area(corners).abs(), signed_area(&sorted).abs());
    let same = before > 0.0 && (after - before).abs() / before < 0.03;
    if same && !crosses_itself(&sorted) { sorted } else { corners.to_vec() }
}

/// The same panel with all sides `gap` further inside. Where that does not go it stays as it is: the gap only makes it
/// easier to lay the panel in, and the panels base is cut out of it all the same.
pub fn with_gap(corners: &[Point], gap: f64) -> Vec<Point> {
    let smaller = if gap > 0.0 { moved_inside(corners, gap) } else { None };
    smaller.unwrap_or_else(|| corners.to_vec())
}

fn moved_inside(corners: &[Point], gap: f64) -> Option<Vec<Point>> {
    let turned: Vec<Point>;
    let anticlockwise = signed_area(corners) > 0.0;
    let corners = if anticlockwise {
        corners
    } else {
        turned = corners.iter().rev().copied().collect();
        &turned
    };
    // Each side as a point on it and its direction.
    let mut moved = Vec::new();
    for (from, to) in sides(corners) {
        let length = distance(from, to);
        if length <= 1e-9 {
            return None;
        }
        let (x, y) = ((to.0 - from.0) / length, (to.1 - from.1) / length);
        moved.push(((from.0 - y * gap, from.1 + x * gap), (x, y)));
    }
    let mut smaller = Vec::new();
    for (index, side) in moved.iter().enumerate() {
        smaller.push(meeting(moved[(index + moved.len() - 1) % moved.len()], *side)?);
    }
    let (before, after) = (signed_area(corners), signed_area(&smaller));
    if crosses_itself(&smaller) || after <= 0.0 || after >= before {
        return None;
    }
    if !anticlockwise {
        smaller.reverse();
    }
    Some(smaller)
}

/// Where two endless lines meet, each given by a point and a direction. None when they are parallel.
fn meeting((from, along): (Point, Point), (other, other_along): (Point, Point)) -> Option<Point> {
    let cross = along.0 * other_along.1 - along.1 * other_along.0;
    if cross.abs() < 1e-12 {
        return None;
    }
    let way = ((other.0 - from.0) * other_along.1 - (other.1 - from.1) * other_along.0) / cross;
    Some((from.0 + way * along.0, from.1 + way * along.1))
}

/// Whether two sides cross that are not neighbours.
fn crosses_itself(corners: &[Point]) -> bool {
    let sides: Vec<(Point, Point)> = sides(corners).collect();
    let last = sides.len() - 1;
    (0..sides.len()).any(|first| {
        (first + 2..sides.len()).any(|other| (first, other) != (0, last) && cross(sides[first], sides[other]))
    })
}

fn cross((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    let left =
        |from: Point, to: Point, at: Point| (to.1 - from.1) * (at.0 - from.0) - (to.0 - from.0) * (at.1 - from.1) > 0.0;
    left(c, d, a) != left(c, d, b) && left(a, b, c) != left(a, b, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Point; 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];

    #[test]
    fn a_panel_that_crosses_itself_is_sorted() {
        // A hexagon in which two neighbouring corners were exchanged: the area falls by less than 3 %.
        let right = [(100.0, 0.0), (50.0, 86.0), (45.0, 88.0), (-50.0, 86.0), (-100.0, 0.0), (0.0, -86.0)];
        let mut wrong = right;
        wrong.swap(1, 2);
        assert!(crosses_itself(&wrong) && !crosses_itself(&right));
        let mut sorted = untangled(&wrong);
        let first = sorted.iter().position(|at| *at == right[0]).unwrap();
        sorted.rotate_left(first);
        assert_eq!(sorted, right);
        assert_eq!(untangled(&right), right);
    }

    #[test]
    fn a_bow_tie_stays_as_it_is() {
        // Its area is 0, so sorting would make another panel of it.
        let tie = [(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)];
        assert_eq!(untangled(&tie), tie);
    }

    #[test]
    fn a_gap_makes_a_panel_smaller_in_both_directions() {
        assert_eq!(with_gap(&SQUARE, 1.0), [(1.0, 1.0), (9.0, 1.0), (9.0, 9.0), (1.0, 9.0)]);
        let turned: Vec<Point> = SQUARE.iter().rev().copied().collect();
        assert_eq!(with_gap(&turned, 1.0), [(1.0, 9.0), (9.0, 9.0), (9.0, 1.0), (1.0, 1.0)]);
        assert_eq!(with_gap(&SQUARE, 0.0), SQUARE);
    }

    #[test]
    fn a_gap_that_does_not_go_is_left_out() {
        // With a corner in the middle of a side two neighbouring sides are parallel and meet nowhere.
        let corners = [(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert_eq!(with_gap(&corners, 1.0), corners);
        // A long notch, 1 mm wide, is wider after a gap of 1 mm; a tongue of that width turns inside out.
        let tongue = [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.0),
            (11.0, 10.0),
            (11.0, 30.0),
            (10.0, 30.0),
            (10.0, 10.0),
            (0.0, 10.0),
        ];
        assert_eq!(with_gap(&tongue, 1.0), tongue);
    }
}
