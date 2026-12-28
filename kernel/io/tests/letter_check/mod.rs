// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Measures the areas of letters with formulas of its own.

use geom::{Curve, Segment};
use num::Vec3;
use sketch::Area;

/// The points that give a line, a parabola or a cubic curve its shape, from its start to its end. Letters that were
/// joined have pieces of curves.
fn points(segment: &Segment) -> Vec<Vec3> {
    match &segment.curve {
        Curve::Line { .. } => vec![segment.start_point(), segment.end_point()],
        Curve::Spline(spline) => {
            let (from, to) = (segment.start.min(segment.end), segment.start.max(segment.end));
            let mut points = spline.piece(from, to).points;
            if segment.end < segment.start {
                points.reverse();
            }
            points
        }
        other => panic!("{other:?}"),
    }
}

/// The area inside a border, measured on the segments themselves in small steps of the exact formula for polynomials.
fn size(border: &[(u32, Segment)]) -> f64 {
    let mut sum = 0.0;
    for (_, segment) in border {
        let points = points(segment);
        let (start, end) = (points[0], points[points.len() - 1]);
        sum += (start.x * end.y - start.y * end.x) / 2.0;
        let p: Vec<Vec3> = points.iter().map(|&p| p - start).collect();
        let cross = |a: usize, b: usize| p[a].x * p[b].y - p[a].y * p[b].x;
        sum += match p.len() {
            2 => 0.0,
            3 => cross(1, 2) / 3.0,
            4 => 0.15 * (cross(1, 2) + cross(1, 3) + 2.0 * cross(2, 3)),
            count => panic!("{count} points"),
        };
    }
    sum
}

/// Closed borders, the outer one counter-clockwise, holes clockwise, and the right size.
pub fn check(areas: &[Area], what: &str) {
    for area in areas {
        let mut sum = 0.0;
        for (i, border) in area.borders.iter().enumerate() {
            let mut last = border[border.len() - 1].1.end_point();
            for (_, segment) in border {
                let gap = (segment.start_point() - last).length();
                assert!(gap < 1e-9, "{what}: border {i} has a gap of {gap:e}");
                last = segment.end_point();
            }
            let size = size(border);
            assert_eq!(size > 0.0, i == 0, "{what}: border {i} runs the wrong way");
            sum += size;
        }
        assert!((sum - area.size).abs() < 1e-9 * area.size, "{what}: {} and {sum}", area.size);
    }
}
