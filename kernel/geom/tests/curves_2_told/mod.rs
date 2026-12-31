// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests against `cases/judged/curves-2_*.txt` share.

use geom::{Conic, Curve, CurveEnd, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// What a case gives for the two ends of a curve: rows of four numbers, of which the first says whether there is one.
#[allow(dead_code)]
pub fn given(ways: Vec<Vec<f64>>, bends: Vec<Vec<f64>>) -> [CurveEnd; 2] {
    let one = |row: &[f64]| (row[0] == 1.0).then(|| at(row, 1));
    [0, 1].map(|i| CurveEnd { direction: one(&ways[i]), bend: one(&bends[i]) })
}

/// `count` places that part a curve into pieces of the same length, as one row of numbers.
pub fn way(segment: &Segment, count: usize) -> Result<Vec<f64>> {
    let places = segment.evenly(count)?;
    Ok(places.into_iter().map(|t| segment.curve.point(t)).flat_map(|p| [p.x, p.y, p.z]).collect())
}

/// A spline over its whole domain.
pub fn all_of(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

pub fn at(d: &[f64], i: usize) -> Vec3 {
    Vec3::new(d[i], d[i + 1], d[i + 2])
}

#[allow(dead_code)]
/// A spline over its whole domain. Its points stand as x, y, z and the weight.
pub fn whole(degree: usize, knots: Vec<f64>, fours: &[f64]) -> Result<Segment> {
    let points: Vec<Vec3> = fours.chunks(4).map(|c| at(c, 0)).collect();
    let mut weights: Vec<f64> = fours.chunks(4).map(|c| c[3]).collect();
    if weights.iter().all(|w| *w == weights[0]) {
        weights.clear();
    }
    let spline = Spline { degree, knots, points, weights };
    spline.check().map_err(Error::refused)?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

#[allow(dead_code)]
/// A piece from a row of the file: its kind, 1 when it is walked backwards, and what the kind needs.
pub fn piece(row: &[f64]) -> Result<Segment> {
    let d = &row[2..];
    let segment = match row[0] as usize {
        0 => {
            let way = at(d, 3) - at(d, 0);
            let direction = way.unit().ok_or_else(|| Error::refused("a line from a point to itself"))?;
            Segment { curve: Curve::Line { origin: at(d, 0), direction }, start: 0.0, end: way.length() }
        }
        1 => Segment::arc_through([at(d, 0), at(d, 3), at(d, 6)])?,
        2 => {
            let count = d.len() / 4;
            let mut knots = vec![0.0; count];
            knots.extend(vec![1.0; count]);
            whole(count - 1, knots, d)?
        }
        3 => {
            let count = d[1] as usize;
            whole(d[0] as usize, d[2..2 + count].to_vec(), &d[2 + count..])?
        }
        4 => {
            let frame = Frame::new(at(d, 0), at(d, 3), at(d, 6)).ok_or_else(|| Error::refused("no frame"))?;
            Segment { curve: Curve::Ellipse { frame, major: d[9], minor: d[10] }, start: d[11], end: d[12] }
        }
        _ => Conic::new(at(d, 0), at(d, 3), at(d, 6), d[9])?.segment(),
    };
    Ok(if row[1] == 1.0 { segment.reversed() } else { segment })
}
