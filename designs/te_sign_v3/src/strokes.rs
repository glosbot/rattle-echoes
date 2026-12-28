// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The strokes of the drawing as wood: a strip along each piece of a stroke and a disc at each corner.
//!
//! Two strips that meet at an angle leave a notch at the outside of the corner. The disc fills it. All lengths are in
//! millimetres.

use crate::artwork::Size;
use crate::plane::{Line, Point, contains, distance, foot, sides};
use crate::trace::Trace;

/// The four corners of a strip. The first two lie on the left side of its line.
pub type Strip = [Point; 4];

/// A round disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    /// Its middle.
    pub middle: Point,
    /// Its radius.
    pub radius: f64,
}

/// A strip along a line, to both sides of it as wide as `half_width`. `beyond` says how far it goes on behind the start
/// and behind the end of the line. None for a line without length.
pub fn strip(line: Line, half_width: f64, beyond: (f64, f64)) -> Option<Strip> {
    let ((ax, ay), (bx, by)) = line;
    let length = distance(line.0, line.1);
    if length <= 1e-9 {
        return None;
    }
    let (along_x, along_y) = ((bx - ax) / length, (by - ay) / length);
    let (side_x, side_y) = (-along_y * half_width, along_x * half_width);
    let (ax, ay) = (ax - along_x * beyond.0, ay - along_y * beyond.0);
    let (bx, by) = (bx + along_x * beyond.1, by + along_y * beyond.1);
    Some([
        (ax + side_x, ay + side_y),
        (bx + side_x, by + side_y),
        (bx - side_x, by - side_y),
        (ax - side_x, ay - side_y),
    ])
}

/// Strips along all pieces of a net. At a node that several pieces share, each goes on by half of its width; a free end is
/// cut off flush.
pub fn strips(trace: &Trace, size: Size, width: f64) -> Vec<Strip> {
    let half = width / 2.0;
    let beyond = |end: Point| if trace.degree_at(end) >= 2 { half } else { 0.0 };
    let along = trace.edges.iter().filter_map(|edge| {
        let (from, to) = edge.line;
        strip((size.place(from), size.place(to)), half, (beyond(from), beyond(to)))
    });
    along.collect()
}

/// Whether a line touches a polygon or begins or ends in it. `near` is how close already counts, as an area.
pub fn touches_polygon(line: Line, polygon: &[Point], near: f64) -> bool {
    sides(polygon).any(|side| touches_line(line, side, near)) || contains(polygon, line.0) || contains(polygon, line.1)
}

/// Whether a line comes within `near` of a disc.
pub fn touches_disc(line: Line, disc: Disc, near: f64) -> bool {
    foot(disc.middle, line).distance <= disc.radius + near
}

/// Whether two lines cross or touch.
fn touches_line(first: Line, second: Line, near: f64) -> bool {
    // On which side of a line a point is: twice the area of the triangle that they form.
    let side = |line: Line, point: Point| {
        let ((ax, ay), (bx, by)) = line;
        (bx - ax) * (point.1 - ay) - (by - ay) * (point.0 - ax)
    };
    let beside = |line: Line, point: Point| {
        let ((ax, ay), (bx, by)) = line;
        let within = |a: f64, b: f64, value: f64| a.min(b) - near <= value && value <= a.max(b) + near;
        within(ax, bx, point.0) && within(ay, by, point.1)
    };
    let apart = |a: f64, b: f64| (a > near && b < -near) || (a < -near && b > near);

    let ends = [(second, first.0), (second, first.1), (first, second.0), (first, second.1)];
    let [a, b, c, d] = ends.map(|(line, point)| side(line, point));
    (apart(a, b) && apart(c, d))
        || ends.into_iter().zip([a, b, c, d]).any(|((line, point), area)| area.abs() <= near && beside(line, point))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_goes_on_behind_both_ends() {
        let strip = strip(((0.0, 0.0), (10.0, 0.0)), 2.0, (1.0, 3.0));
        assert_eq!(strip, Some([(-1.0, 2.0), (13.0, 2.0), (13.0, -2.0), (-1.0, -2.0)]));
        assert_eq!(super::strip(((1.0, 1.0), (1.0, 1.0)), 2.0, (1.0, 1.0)), None);
    }

    #[test]
    fn strips_overlap_at_a_corner_and_end_flush_when_free() {
        let size = Size { width: 738.502, height: 945.0 };
        let trace = Trace::of_strokes(&[2, 31]);
        let strips = strips(&trace, size, 38.1);
        assert_eq!(strips.len(), 2);
        let corner = trace.nodes.iter().find(|node| node.degree == 2).expect("both strokes meet");
        assert!(strips.iter().all(|strip| contains(strip, size.place(corner.at))));
        // The free end of S02 is the middle of the strip's short side.
        let (free, short) = (size.place(trace.edges[0].line.0), strips[0]);
        assert!(distance(free, ((short[0].0 + short[3].0) / 2.0, (short[0].1 + short[3].1) / 2.0)) < 1e-9);
    }

    #[test]
    fn a_line_touches_what_it_crosses_ends_in_or_grazes() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let touches = |from, to| touches_polygon((from, to), &square, 1e-6);
        assert!(touches((-5.0, 5.0), (15.0, 5.0)) && touches((4.0, 4.0), (6.0, 6.0)));
        assert!(touches((10.0, -5.0), (10.0, 15.0)) && touches((10.0, 10.0), (20.0, 20.0)));
        assert!(!touches((11.0, -5.0), (11.0, 15.0)));
        let disc = Disc { middle: (0.0, 0.0), radius: 5.0 };
        assert!(touches_disc(((-9.0, 5.0), (9.0, 5.0)), disc, 1e-6));
        assert!(!touches_disc(((6.0, 0.0), (9.0, 0.0)), disc, 1e-6));
    }
}
