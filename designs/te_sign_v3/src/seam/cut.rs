// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A polygon that is cut in two.

use crate::plane::{Line, Point, distance, meeting, sides};

/// Lines count as parallel when the area between their directions is below this.
const PARALLEL: f64 = 1e-15;

/// Points that are as close as this are the same corner.
const SAME: f64 = 1e-6;

/// Where a line goes through the border of a polygon.
#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    /// The place.
    pub at: Point,
    /// The number of the side on which it lies.
    pub side: usize,
}

/// All places where a line goes through the border of a polygon, in the order of the sides. A corner that the line goes
/// through counts once.
pub fn crossings(line: Line, polygon: &[Point]) -> Vec<Crossing> {
    let mut found: Vec<Crossing> = Vec::new();
    for (side, border) in sides(polygon).enumerate() {
        if let Some(meeting) = meeting(line, border, PARALLEL)
            && found.iter().all(|known| distance(known.at, meeting.at) >= SAME)
        {
            found.push(Crossing { at: meeting.at, side });
        }
    }
    found
}

/// Cuts a polygon along a line that comes in at one crossing, goes over some points within and leaves at the other one.
/// The first half begins at `entry` and follows the border to `exit`, the second one begins at `exit`.
pub fn cut(polygon: &[Point], entry: Crossing, exit: Crossing, within: &[Point]) -> [Vec<Point>; 2] {
    let mut first = border(polygon, entry, exit);
    first.extend(within.iter().rev());
    let mut second = border(polygon, exit, entry);
    second.extend(within);
    [each_once(first), each_once(second)]
}

/// The border from one crossing to the other.
fn border(polygon: &[Point], from: Crossing, to: Crossing) -> Vec<Point> {
    let corners = polygon.len();
    let between = (to.side + corners - from.side) % corners;
    let passed = (1..=between).map(|i| polygon[(from.side + i) % corners]);
    [from.at].into_iter().chain(passed).chain([to.at]).collect()
}

/// Without corners that lie on the one before them.
fn each_once(corners: Vec<Point>) -> Vec<Point> {
    let mut once: Vec<Point> = Vec::new();
    for corner in corners {
        if once.last().is_none_or(|last| distance(*last, corner) > SAME) {
            once.push(corner);
        }
    }
    if let [first, .., last] = once.as_slice()
        && distance(*first, *last) <= SAME
    {
        once.pop();
    }
    once
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plane::signed_area;

    const SQUARE: [Point; 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];

    #[test]
    fn both_halves_follow_the_line_between_them() {
        let entry = crossings(((4.0, 11.0), (4.0, 8.0)), &SQUARE)[0];
        let exit = crossings(((6.0, -1.0), (6.0, 2.0)), &SQUARE)[0];
        assert_eq!((entry.side, exit.side), (2, 0));
        let [left, right] = cut(&SQUARE, entry, exit, &[(4.0, 8.0), (6.0, 2.0)]);
        assert_eq!(left, [(4.0, 10.0), (0.0, 10.0), (0.0, 0.0), (6.0, 0.0), (6.0, 2.0), (4.0, 8.0)]);
        assert_eq!(right, [(6.0, 0.0), (10.0, 0.0), (10.0, 10.0), (4.0, 10.0), (4.0, 8.0), (6.0, 2.0)]);
        assert_eq!(signed_area(&left) + signed_area(&right), 100.0);
    }

    #[test]
    fn a_line_through_a_corner_crosses_there_once() {
        let diagonal = crossings(((-1.0, -1.0), (11.0, 11.0)), &SQUARE);
        assert_eq!(diagonal.iter().map(|crossing| crossing.at).collect::<Vec<_>>(), [(0.0, 0.0), (10.0, 10.0)]);
    }
}
