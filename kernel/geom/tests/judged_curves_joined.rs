// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Several curves joined into one spline, against `cases/judged/curves_joined.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::told;
use geom::{Conic, Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

fn at(d: &[f64], i: usize) -> Vec3 {
    Vec3::new(d[i], d[i + 1], d[i + 2])
}

/// A spline over its whole domain. Its points stand as x, y, z and the weight.
fn whole(degree: usize, knots: Vec<f64>, fours: &[f64]) -> Result<Segment> {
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

/// A piece from a row of the file: its kind, 1 when it is walked backwards, and what the kind needs.
fn piece(row: &[f64]) -> Result<Segment> {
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

fn joined(pieces: &[Segment], gap: f64) -> Result<Spline> {
    let spline = Spline::joined(pieces, gap)?;
    spline.check().map_err(Error::refused)?;
    Ok(spline)
}

#[test]
fn curves_joined() {
    judged::compare("curves_joined", |case| {
        let pieces = case.rows("pieces").iter().map(|row| piece(row)).collect::<Result<Vec<_>>>()?;
        let spline = joined(&pieces, case.number("gap"))?;
        let (start, end) = spline.domain();
        let degree = spline.degree;
        let mut ours = told(&Segment { curve: Curve::Spline(Arc::new(spline)), start, end }, 5)?;
        ours.values.push(("degree".into(), vec![degree as f64]));
        Ok::<_, Error>(ours)
    });
}

fn line(a: [f64; 2], b: [f64; 2]) -> Segment {
    let (a, b) = (Vec3::new(a[0], a[1], 0.0), Vec3::new(b[0], b[1], 0.0));
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

/// OpenCascade cannot be asked about these.
#[test]
fn a_gap_that_is_none_or_no_curve_is_refused() {
    let pieces = [line([0.0, 0.0], [1.0, 0.0]), line([1.0, 0.0], [1.0, 1.0])];
    for gap in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(Spline::joined(&pieces, gap).is_err());
    }
    assert!(Spline::joined(&[], 1.0).is_err());
}

/// Where ends are apart both move to the middle: this is promised by us, not by the judges.
#[test]
fn ends_that_are_apart_meet_in_the_middle() {
    let pieces = [line([0.0, 0.0], [10.0, 0.0]), line([10.0, 0.5], [10.0, 10.0])];
    let spline = Spline::joined(&pieces, 1.0).unwrap();
    assert_eq!(spline.points.len(), 3);
    assert!((spline.points[1] - Vec3::new(10.0, 0.25, 0.0)).length() < 1e-12);
    assert!((spline.points[0]).length() < 1e-12);
    assert!((spline.points[2] - Vec3::new(10.0, 10.0, 0.0)).length() < 1e-12);
}

/// A joint has no more knots than it needs: two parts of one line are a line of two points.
#[test]
fn a_line_in_two_parts_is_one_line() {
    let spline = Spline::joined(&[line([0.0, 0.0], [3.0, 4.0]), line([3.0, 4.0], [9.0, 12.0])], 1e-9).unwrap();
    assert_eq!((spline.degree, spline.points.len()), (1, 2));
}
