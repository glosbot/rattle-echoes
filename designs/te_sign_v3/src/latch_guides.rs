// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Marks on the outside of the wall for the draw latches that press the front layers onto the wall. They are not made; they
//! only show where a latch goes: eight of them, spread evenly around the sign.

use crate::board::Board;
use crate::body::Built;
use crate::plane::{Line, Point, along, distance, sides};
use crate::sign::Sign;
use crate::stack::Span;
use cad::python::{Value, sum, text};
use cad::*;

/// How wide a mark is along the wall, in millimetres as all below.
const WIDTH: f64 = 50.0;
/// How far it stands out from the wall.
const OUT: f64 = 15.0;
/// How far it goes into the wall.
const INTO: f64 = 2.0;
/// How far below the top of the wall it begins.
const BELOW: f64 = 60.0;

/// Builds this many marks in an empty component, from below the top of the wall to `front`, the front of the sign.
#[track_caller]
pub fn build(component: &Component, sign: &Sign, count: i64, front: f64) -> Result<Built> {
    if count < 2 {
        return Err(Stop::value(format!("latch_count must be >= 2, got {count}")));
    }
    let back = sign.wall.flush() - BELOW;
    if front - back <= 0.0 {
        let (front, back) = (text(front), text(back));
        return Err(Stop::value(format!("Latch guide span is non-positive (z_top1={front}, z0={back})")));
    }
    let board = Board::new(component, "06_latch_guides", back, front - back)?;
    let mut bodies = Vec::new();
    for (number, (at, side)) in (1..).zip(places(&sign.outline, count)) {
        let (sketch, body) = (format!("06_latch_{number:02}"), format!("latch_guide_{number:02}"));
        bodies.push(board.piece(&sketch, &mark(at, side), &body, &format!("latch guide {number}"))?);
    }
    let span = Span { back, front };
    let mut facts = vec![("count", Value::Int(count))];
    facts.extend(span.facts());
    Ok(Built { bodies, span, facts })
}

/// Where the latches sit on an outline that goes anticlockwise: the place of each, and the side on which it lies. They have
/// equal distances along the outline, and the first is half of a distance away from the first corner.
fn places(silhouette: &[Point], count: i64) -> Vec<(Point, Line)> {
    let around = sum(sides(silhouette).map(|side| distance(side.0, side.1)));
    let ways = (0..count).map(|index| (index as f64 + 0.5) * around / count as f64);
    ways.filter_map(|way| after(silhouette, way)).collect()
}

/// The place after some way along the outline, and the side on which it lies.
fn after(silhouette: &[Point], way: f64) -> Option<(Point, Line)> {
    let mut passed = 0.0;
    for side in sides(silhouette) {
        let length = distance(side.0, side.1);
        if passed + length >= way {
            return Some((along(side, (way - passed) / length), side));
        }
        passed += length;
    }
    None
}

/// The corners of a mark at a place on a side. The sign lies on the left of the side, so the outside is on its right.
fn mark((x, y): Point, (from, to): Line) -> [Point; 4] {
    let length = distance(from, to);
    let (along_x, along_y) = ((to.0 - from.0) / length, (to.1 - from.1) / length);
    let corner = |along: f64, out: f64| (x + along_x * along + along_y * out, y + along_y * along - along_x * out);
    let half = WIDTH / 2.0;
    [corner(-half, -INTO), corner(half, -INTO), corner(half, OUT), corner(-half, OUT)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artwork::Size;
    use crate::outline::outline;
    use crate::plane::contains;

    #[test]
    fn marks_stand_outside_at_equal_distances() {
        let square = [(0.0, 0.0), (400.0, 0.0), (400.0, 400.0), (0.0, 400.0)];
        let places = places(&square, 4);
        let at: Vec<Point> = places.iter().map(|place| place.0).collect();
        assert_eq!(at, [(200.0, 0.0), (400.0, 200.0), (200.0, 400.0), (0.0, 200.0)]);
        // On the lower side: 50 wide, 15 out and 2 in.
        let (at, side) = places[0];
        assert_eq!(mark(at, side), [(175.0, 2.0), (225.0, 2.0), (225.0, -15.0), (175.0, -15.0)]);
        let (at, side) = places[1];
        assert_eq!(mark(at, side)[3], (415.0, 175.0));
    }

    #[test]
    fn on_the_sign_they_stand_out() {
        // The measured sign: 6'-9 3/4" by 8'-8".
        let silhouette = outline(Size { width: 2076.45, height: 2641.6 });
        let places = places(&silhouette, 8);
        assert_eq!(places.len(), 8);
        for (at, side) in places {
            let corners = mark(at, side);
            let middle = |a: Point, b: Point| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            assert!(contains(&silhouette, middle(corners[0], corners[1])));
            assert!(!contains(&silhouette, middle(corners[2], corners[3])));
        }
    }
}
