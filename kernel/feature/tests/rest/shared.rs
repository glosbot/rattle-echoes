// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines and places that the cases are built from.

use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

pub fn vector(n: &[f64]) -> Vec3 {
    Vec3::new(n[0], n[1], n[2])
}

/// A closed border of straight lines through points of the plane.
pub fn polygon(points: &[[f64; 2]]) -> Border {
    let at = |i: usize| Vec3::new(points[i % points.len()][0], points[i % points.len()][1], 0.0);
    (0..points.len())
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way / way.length() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

/// A rectangle `[x0, y0, x1, y1]` or a circle `[x, y, radius]`.
pub fn shape(numbers: &[f64]) -> Result<Border> {
    Ok(match *numbers {
        [x, y, radius] => {
            let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
            vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
        }
        _ => {
            let [x0, y0, x1, y1] = [numbers[0], numbers[1], numbers[2], numbers[3]];
            polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
        }
    })
}
