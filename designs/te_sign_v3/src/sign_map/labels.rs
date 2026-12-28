// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where the numbers of the strokes stand in the build book.

use crate::artwork::{LINES, Size};
use crate::plane::{Point, distance};

/// From the middle of a stroke to the middle of its number, in millimetres, at right angles to the stroke.
const AWAY: f64 = 26.0;
/// The room that a number needs, with some air around it.
const ROOM: (f64, f64) = (110.0, 48.0);
/// How far two numbers that overlap are pushed apart in one step.
const PUSH: f64 = 7.0;
/// After so many rounds the numbers stay where they are, even if some still overlap.
const ROUNDS: usize = 200;

/// The middle of each number, in the order of the strokes. No two of them should overlap: each stands to the left of its
/// stroke, and then neighbours push each other away until all have room.
pub fn labels(size: Size) -> Vec<Point> {
    let mut places: Vec<Point> = LINES.iter().map(|(from, to)| left_of(size.place(*from), size.place(*to))).collect();
    for _ in 0..ROUNDS {
        if !push_apart(&mut places) {
            break;
        }
    }
    places
}

/// The place beside the middle of a stroke, on the left when one looks from its start to its end.
fn left_of(from: Point, to: Point) -> Point {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = distance(from, to);
    let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    (middle.0 + -dy / length * AWAY, middle.1 + dx / length * AWAY)
}

/// One round over all pairs. True when a pair overlapped and was moved.
fn push_apart(places: &mut [Point]) -> bool {
    let mut moved = false;
    for first in 0..places.len() {
        for second in first + 1..places.len() {
            let (dx, dy) = (places[second].0 - places[first].0, places[second].1 - places[first].1);
            if dx.abs() >= ROOM.0 || dy.abs() >= ROOM.1 {
                continue;
            }
            let push = |apart: f64| if apart >= 0.0 { PUSH } else { -PUSH };
            // Two numbers in the same place go apart up and down.
            let same = dx == 0.0 && dy == 0.0;
            if !same && dx.abs() / ROOM.0 >= dy.abs() / ROOM.1 {
                places[first].0 -= push(dx);
                places[second].0 += push(dx);
            } else {
                places[first].1 -= push(dy);
                places[second].1 += push(dy);
            }
            moved = true;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stands_to_the_left_of_its_stroke() {
        assert_eq!(left_of((0.0, 0.0), (100.0, 0.0)), (50.0, 26.0));
        assert_eq!(left_of((0.0, 0.0), (0.0, -100.0)), (26.0, -50.0));
    }

    #[test]
    fn two_numbers_are_pushed_along_the_axis_on_which_they_are_farther_apart() {
        let mut places = [(0.0, 0.0), (100.0, 10.0)];
        assert!(push_apart(&mut places));
        assert_eq!(places, [(-7.0, 0.0), (107.0, 10.0)]);
        assert!(!push_apart(&mut places));
        let mut places = [(5.0, 5.0), (5.0, 5.0)];
        assert!(push_apart(&mut places));
        assert_eq!(places, [(5.0, -2.0), (5.0, 12.0)]);
    }

    #[test]
    fn all_numbers_of_the_sign_have_room() {
        let places = labels(Size { width: 1972.6275, height: 2509.52 });
        assert_eq!(places.len(), 73);
        for (i, a) in places.iter().enumerate() {
            for b in &places[i + 1..] {
                assert!((a.0 - b.0).abs() >= ROOM.0 || (a.1 - b.1).abs() >= ROOM.1, "{a:?} and {b:?}");
            }
        }
    }
}
