// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines as rows of numbers, as `cases/judges/ops/revolve_outline.py` describes them.

use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use sketch::Border;
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn line(row: &[f64]) -> Segment {
    let (a, b) = (at(row[0], row[1]), at(row[2], row[3]));
    let curve = Curve::Line { origin: a, direction: (b - a).unit().expect("two points") };
    Segment { curve, start: 0.0, end: (b - a).length() }
}

/// A circle or an ellipse. Its longer radius has to lie along x.
fn oval([x, y]: [f64; 2], [a, b]: [f64; 2], turn: f64, ends: &[f64]) -> Segment {
    let quarter = if b > a { FRAC_PI_2 } else { 0.0 };
    let (sin, cos) = (turn.to_radians() + quarter).sin_cos();
    let frame = Frame { origin: at(x, y), x: at(cos, sin), y: at(-sin, cos), z: Vec3::Z };
    let curve = match a == b {
        true => Curve::Circle { frame, radius: a },
        false => Curve::Ellipse { frame, major: a.max(b), minor: a.min(b) },
    };
    Segment { curve, start: ends[0].to_radians() - quarter, end: ends[1].to_radians() - quarter }
}

/// A clamped spline with even knots.
fn spline(degree: usize, numbers: &[f64]) -> Segment {
    let points: Vec<Vec3> = numbers.chunks(2).map(|p| at(p[0], p[1])).collect();
    let last = points.len() - degree;
    let inner = (0..=last).map(|k| k as f64);
    let ends = |k: usize| std::iter::repeat_n(k as f64, degree);
    let knots = ends(0).chain(inner).chain(ends(last)).collect();
    let curve = Curve::Spline(Arc::new(Spline { degree, knots, points, weights: Vec::new() }));
    Segment { curve, start: 0.0, end: last as f64 }
}

fn piece(row: &[f64]) -> Segment {
    let rest = &row[1..];
    match row[0] as usize {
        1 => line(rest),
        2 => oval([rest[0], rest[1]], [rest[2]; 2], 0.0, &rest[3..]),
        3 => oval([rest[0], rest[1]], [rest[2], rest[3]], rest[4], &rest[5..]),
        4 => spline(rest.len() / 2 - 1, rest),
        5 => spline(rest[0] as usize, &rest[1..]),
        other => panic!("there is no piece of kind {other}"),
    }
}

pub fn outline(rows: &[Vec<f64>]) -> Border {
    rows.iter().enumerate().map(|(i, row)| (i as u32, piece(row))).collect()
}
