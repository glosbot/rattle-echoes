// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Points, polygons and distances in the plane. The unit is that of the caller: millimetres of the sign, or units of the
//! artwork.

use cad::python::{self, hypot};
use cad::{Result, Stop};

/// x to the right, y up (in the artwork down).
pub type Point = (f64, f64);

/// A straight line from one point to another.
pub type Line = (Point, Point);

/// The box around some points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Its corner with the smallest x and y.
    pub low: Point,
    /// Its corner with the largest x and y.
    pub high: Point,
}

impl Bounds {
    /// The box around these points.
    pub fn of(points: &[Point]) -> Bounds {
        let nothing = Bounds { low: (f64::INFINITY, f64::INFINITY), high: (f64::NEG_INFINITY, f64::NEG_INFINITY) };
        points.iter().fold(nothing, |all, point| Bounds {
            low: (all.low.0.min(point.0), all.low.1.min(point.1)),
            high: (all.high.0.max(point.0), all.high.1.max(point.1)),
        })
    }

    /// From left to right.
    pub fn width(&self) -> f64 {
        self.high.0 - self.low.0
    }

    /// From bottom to top.
    pub fn height(&self) -> f64 {
        self.high.1 - self.low.1
    }
}

/// How far two points are apart, with the digits of Python's `math.hypot`: the last one chooses between equal things.
pub fn distance(a: Point, b: Point) -> f64 {
    hypot(a.0 - b.0, a.1 - b.1)
}

/// The point at a part of the way from the start of a line to its end.
pub fn along(line: Line, part: f64) -> Point {
    let (from, to) = line;
    (from.0 + part * (to.0 - from.0), from.1 + part * (to.1 - from.1))
}

/// The sides of a polygon, the last one back to its first corner.
pub fn sides(polygon: &[Point]) -> impl Iterator<Item = Line> + '_ {
    polygon.iter().enumerate().map(|(i, corner)| (*corner, polygon[(i + 1) % polygon.len()]))
}

/// The area of a polygon, above zero when its corners go anticlockwise.
pub fn signed_area(polygon: &[Point]) -> f64 {
    let twice: f64 = sides(polygon).fold(0.0, |sum, (a, b)| sum + (a.0 * b.1 - b.0 * a.1));
    twice / 2.0
}

/// Whether a point lies in a polygon. On the border the answer can be either.
pub fn contains(polygon: &[Point], point: Point) -> bool {
    let mut inside = false;
    for (a, b) in sides(polygon) {
        if (a.1 > point.1) != (b.1 > point.1) && a.0 + (point.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) > point.0 {
            inside = !inside;
        }
    }
    inside
}

/// The place on a line that is nearest to some point.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    /// The place itself.
    pub at: Point,
    /// From there to the point.
    pub distance: f64,
    /// Where the perpendicular meets the line, from 0 at its start to 1 at its end. Outside of that the place is an end.
    pub part: f64,
}

/// The place on a line that is nearest to a point.
pub fn foot(point: Point, line: Line) -> Foot {
    let (from, to) = line;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let square = dx * dx + dy * dy;
    if square <= 0.0 {
        return Foot { at: from, distance: distance(point, from), part: 0.0 };
    }
    let part = ((point.0 - from.0) * dx + (point.1 - from.1) * dy) / square;
    let at = along(line, part.clamp(0.0, 1.0));
    Foot { at, distance: distance(point, at), part }
}

/// From a point to the nearest place on the border of a polygon.
pub fn distance_to_border(point: Point, polygon: &[Point]) -> f64 {
    sides(polygon).map(|side| foot(point, side).distance).fold(f64::INFINITY, f64::min)
}

/// Where two lines meet.
#[derive(Clone, Copy, Debug)]
pub struct Meeting {
    /// The place.
    pub at: Point,
    /// Where it is on the first line, from 0 at its start to 1 at its end.
    pub on_first: f64,
    /// Where it is on the second line.
    pub on_second: f64,
}

/// Where two lines meet, their ends included. None when they do not, or when they are parallel: when `parallel` is more
/// than twice the area between their directions.
pub fn meeting(first: Line, second: Line, parallel: f64) -> Option<Meeting> {
    /// A meeting may lie this part of a line beyond its end.
    const BEYOND: f64 = 1e-9;
    let ((x1, y1), (x2, y2)) = first;
    let ((x3, y3), (x4, y4)) = second;
    let between = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if between.abs() < parallel {
        return None;
    }
    let on_first = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / between;
    let on_second = ((x1 - x3) * (y1 - y2) - (y1 - y3) * (x1 - x2)) / between;
    let reached = -BEYOND..=1.0 + BEYOND;
    (reached.contains(&on_first) && reached.contains(&on_second)).then(|| Meeting {
        at: along(first, on_first),
        on_first,
        on_second,
    })
}

/// A point in a polygon, at least `clearance` away from its border. Tried are the middles of the pieces that horizontal
/// lines at 13 heights have in the polygon; the one farthest from the border is taken.
pub fn point_inside(polygon: &[Point], clearance: f64) -> Result<Point> {
    const HEIGHTS: [f64; 13] = [0.5, 0.45, 0.55, 0.4, 0.6, 0.35, 0.65, 0.3, 0.7, 0.25, 0.75, 0.2, 0.8];
    let bounds = Bounds::of(polygon);
    let (mut best, mut room) = (None, -1.0);
    for part in HEIGHTS {
        let y = bounds.low.1 + (bounds.high.1 - bounds.low.1) * part;
        let mut borders: Vec<f64> = sides(polygon)
            .filter(|(a, b)| (a.1 > y) != (b.1 > y))
            .map(|(a, b)| a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1))
            .collect();
        borders.sort_by(f64::total_cmp);
        for piece in borders.as_chunks::<2>().0 {
            let middle = ((piece[0] + piece[1]) / 2.0, y);
            let distance = distance_to_border(middle, polygon);
            if distance > room {
                (best, room) = (Some(middle), distance);
            }
        }
    }
    best.filter(|_| room >= clearance).ok_or_else(|| {
        let wanted = python::text(clearance);
        Stop::value(format!("No interior point with clearance >= {wanted} mm found (best clearance {room:.2} mm)"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An L of 30 x 30 whose arms are 10 wide, anticlockwise.
    const ANGLE: [Point; 6] = [(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (10.0, 10.0), (10.0, 30.0), (0.0, 30.0)];

    #[test]
    fn a_polygon_has_an_area_a_box_and_an_inside() {
        assert_eq!(signed_area(&ANGLE), 500.0);
        let clockwise: Vec<Point> = ANGLE.iter().rev().copied().collect();
        assert_eq!(signed_area(&clockwise), -500.0);
        let bounds = Bounds::of(&ANGLE);
        assert_eq!((bounds.low, bounds.width(), bounds.height()), ((0.0, 0.0), 30.0, 30.0));
        assert!(contains(&ANGLE, (5.0, 25.0)) && contains(&ANGLE, (25.0, 5.0)));
        assert!(!contains(&ANGLE, (20.0, 20.0)) && !contains(&ANGLE, (-1.0, 5.0)));
    }

    #[test]
    fn the_nearest_place_on_a_line_is_never_beyond_its_ends() {
        let line = ((0.0, 0.0), (10.0, 0.0));
        let beside = foot((4.0, 3.0), line);
        assert_eq!((beside.at, beside.distance, beside.part), ((4.0, 0.0), 3.0, 0.4));
        let beyond = foot((13.0, 4.0), line);
        assert_eq!((beyond.at, beyond.distance, beyond.part), ((10.0, 0.0), 5.0, 1.3));
        assert_eq!(foot((3.0, 4.0), ((0.0, 0.0), (0.0, 0.0))).distance, 5.0);
        assert_eq!(distance_to_border((5.0, 25.0), &ANGLE), 5.0);
    }

    #[test]
    fn lines_meet_also_at_their_ends() {
        let level = ((0.0, 0.0), (10.0, 0.0));
        let cross = meeting(level, ((2.0, -1.0), (2.0, 3.0)), 1e-12).expect("they cross");
        assert_eq!((cross.at, cross.on_first, cross.on_second), ((2.0, 0.0), 0.2, 0.25));
        assert!(meeting(level, ((10.0, 0.0), (10.0, 5.0)), 1e-12).is_some());
        assert!(meeting(level, ((2.0, 1.0), (2.0, 3.0)), 1e-12).is_none());
        assert!(meeting(level, ((0.0, 1.0), (10.0, 1.0)), 1e-12).is_none());
    }

    #[test]
    fn a_point_inside_keeps_away_from_the_border() {
        let point = point_inside(&ANGLE, 4.0).expect("the arms are 10 wide");
        assert!(contains(&ANGLE, point) && distance_to_border(point, &ANGLE) >= 4.0);
        let stop = point_inside(&ANGLE, 8.0).expect_err("nothing is so wide");
        assert!(stop.text.starts_with("No interior point with clearance >= 8.0 mm found"), "{}", stop.text);
    }
}
