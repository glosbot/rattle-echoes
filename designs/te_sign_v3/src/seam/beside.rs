// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A line at the side of another one.

use crate::plane::{Line, Point, along, distance};
use cad::python::{hypot, text};
use cad::{Result, Stop};

/// A line with corners that runs beside another one, everywhere `distance` away from it, on the side of the point
/// `towards`. The half walls along the seam lie between the two.
pub fn beside(line: &[Point], away: f64, towards: Point) -> Result<Vec<Point>> {
    let refused = |why: String| Err(Stop::value(format!("offset_polyline_one_side: {why}")));
    if line.len() < 2 {
        return refused(format!("need >= 2 points, got {}", line.len()));
    }
    if away <= 0.0 {
        return refused(format!("dist must be > 0, got {} mm", text(away)));
    }
    let pieces: Vec<Line> = line.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if let Some(i) = pieces.iter().position(|(from, to)| distance(*from, *to) <= 1e-9) {
        return refused(format!("zero-length segment at index {i}"));
    }
    let lefts: Vec<Point> = pieces.iter().map(|piece| left_of(*piece)).collect();

    let middle = along(pieces[0], 0.5);
    let side = (towards.0 - middle.0) * lefts[0].0 + (towards.1 - middle.1) * lefts[0].1;
    if side.abs() < 1e-12 {
        return refused("toward_pt lies on the seam line (cannot pick a side)".to_string());
    }
    let away = if side > 0.0 { away } else { -away };

    let mut moved = Vec::with_capacity(line.len());
    for (i, corner) in line.iter().enumerate() {
        // An end has only one piece, a corner lies between two.
        let (before, after) = (lefts[i.saturating_sub(1)], lefts[i.min(lefts.len() - 1)]);
        let (x, y) = match way_of_corner(before, after) {
            Way::Along(x, y) => (x, y),
            Way::Back => return refused(format!("180-degree reversal at vertex {i}; cannot mitre a spike")),
            Way::TooFar(cos_half) => {
                return refused(format!("miter blow-up at vertex {i} (near-reversal, cos_half={cos_half:.4})"));
            }
        };
        moved.push((corner.0 + away * x, corner.1 + away * y));
    }
    Ok(moved)
}

/// The direction to the left of a line, 1 long.
fn left_of(line: Line) -> Point {
    let ((ax, ay), (bx, by)) = line;
    let length = distance(line.0, line.1);
    (-(by - ay) / length, (bx - ax) / length)
}

/// How a corner moves when the pieces before and after it both move by 1 to their left.
enum Way {
    /// By this much.
    Along(f64, f64),
    /// The line goes straight back at this corner, which gives no direction.
    Back,
    /// The line goes almost straight back, so that the corner would move far away. With the cosine of half the angle.
    TooFar(f64),
}

fn way_of_corner(before: Point, after: Point) -> Way {
    if before == after {
        return Way::Along(after.0, after.1);
    }
    let (x, y) = (before.0 + after.0, before.1 + after.1);
    let length = hypot(x, y);
    if length <= 1e-9 {
        return Way::Back;
    }
    let (x, y) = (x / length, y / length);
    let cos_half = x * after.0 + y * after.1;
    if cos_half < 1e-3 { Way::TooFar(cos_half) } else { Way::Along(x / cos_half, y / cos_half) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_keeps_its_distance_to_both_pieces() {
        let line = [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0)];
        let near = |a: &[Point], b: &[Point]| a.iter().zip(b).all(|(a, b)| distance(*a, *b) < 1e-9);
        let outer = beside(&line, 2.0, (-5.0, 5.0)).expect("a side");
        assert!(near(&outer, &[(-2.0, 0.0), (-2.0, 12.0), (10.0, 12.0)]), "{outer:?}");
        let inner = beside(&line, 2.0, (5.0, 5.0)).expect("the other side");
        assert!(near(&inner, &[(2.0, 0.0), (2.0, 8.0), (10.0, 8.0)]), "{inner:?}");
    }

    #[test]
    fn what_has_no_side_is_refused() {
        let text = |line: &[Point], away, towards| beside(line, away, towards).expect_err("no side").text;
        let up = [(0.0, 0.0), (0.0, 10.0)];
        assert_eq!(text(&up[..1], 1.0, (1.0, 0.0)), "offset_polyline_one_side: need >= 2 points, got 1");
        assert_eq!(text(&up, 0.0, (1.0, 0.0)), "offset_polyline_one_side: dist must be > 0, got 0.0 mm");
        assert!(text(&up, 1.0, (0.0, 3.0)).ends_with("(cannot pick a side)"));
        assert!(text(&[up[0], up[1], up[0]], 1.0, (1.0, 0.0)).contains("reversal"));
    }
}
