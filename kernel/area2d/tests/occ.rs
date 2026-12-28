// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The areas between curves against OpenCascade 7.8.1: invented drawings in tables.
//!
//! A table is a row of drawings (little-endian f64, mm): the number of curves, the number of areas or -1 when OpenCascade
//! failed; then each curve and each area. A line is 0, start, end, 0, 0, 0; a circle or an arc 1, centre, direction of
//! angle 0, radius (negative: clockwise), first and last angle; an ellipse 2, centre, direction of angle 0, major radius,
//! minor radius (negative: clockwise), first and last angle; a spline 3, degree, number of points, 1 with weights or 0,
//! first and last parameter, knots, points, weights. An area is its size, centre, length of its border and number of
//! loops.
//!
//! With ellipses and splines OpenCascade's own sizes are off by up to 0.00005 of themselves. There the numbers of an area
//! come from Gauss' rule along the border that OpenCascade found.

mod common;
#[path = "occ/compare.rs"]
mod compare;

use area2d::enclosed;
use compare::{Tally, Told};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

struct Drawing {
    curves: Vec<Segment>,
    /// None when OpenCascade failed.
    told: Option<Vec<Rc<Told>>>,
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let length = (b - a).length();
    Segment { curve: Curve::Line { origin: a, direction: (b - a) / length }, start: 0.0, end: length }
}

/// Of the numbers from which on: knots, points and weights.
fn spline(degree: usize, count: usize, [start, end]: [f64; 2], rest: &[f64]) -> Segment {
    let (knots, rest) = rest.split_at(count + degree + 1);
    let (points, weights) = rest.split_at(2 * count);
    let points = points.chunks_exact(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
    let spline = Spline { degree, knots: knots.to_vec(), points, weights: weights.to_vec() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// The curve at the beginning of a table, and how many numbers it takes.
fn curve(row: &[f64]) -> (Segment, usize) {
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let frame = |origin: Vec3, x: Vec3, up: f64| {
        let z = Vec3::new(0.0, 0.0, up.signum());
        Frame { origin, x, y: z.cross(x), z }
    };
    if row[0] == 3.0 {
        let (degree, count) = (row[1] as usize, row[2] as usize);
        let end = 6 + count + degree + 1 + 2 * count + row[3] as usize * count;
        return (spline(degree, count, [row[4], row[5]], &row[6..end]), end);
    }
    let (a, b) = (at(row[1], row[2]), at(row[3], row[4]));
    match row[0] {
        0.0 => (line(a, b), 8),
        1.0 => {
            let curve = Curve::Circle { frame: frame(a, b, row[5]), radius: row[5].abs() };
            (Segment { curve, start: row[6], end: row[7] }, 8)
        }
        _ => {
            let curve = Curve::Ellipse { frame: frame(a, b, row[6]), major: row[5], minor: row[6].abs() };
            (Segment { curve, start: row[7], end: row[8] }, 9)
        }
    }
}

fn drawings(path: &Path) -> Vec<Drawing> {
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let numbers: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    let mut found = Vec::new();
    let mut place = 0;
    while place < numbers.len() {
        let (count, areas) = (numbers[place] as usize, numbers[place + 1]);
        place += 2;
        let mut curves = Vec::new();
        for _ in 0..count {
            let (segment, size) = curve(&numbers[place..]);
            curves.push(segment);
            place += size;
        }
        let told = (areas >= 0.0).then(|| {
            let rows = &numbers[place..place + 5 * areas as usize];
            place += rows.len();
            let told =
                |r: &[f64]| Told { size: r[0], centre: [r[1], r[2]], length: r[3], loops: r[4] as usize, closed: None };
            rows.chunks_exact(5).map(told).map(Rc::new).collect()
        });
        found.push(Drawing { curves, told });
    }
    found
}

/// The numbers of drawings that differ in the four tables of a folder.
fn tables(folder: &str) -> [usize; 4] {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder);
    ["plate", "on_grid", "anywhere", "bent"].map(|kind| {
        let mut tally = Tally::default();
        for (number, drawing) in drawings(&folder.join(kind).with_extension("bin")).into_iter().enumerate() {
            let curves: Vec<(u32, Segment)> = (0..).zip(drawing.curves).collect();
            match drawing.told {
                Some(told) => tally.add(&format!("{kind} {number}"), enclosed(&curves), &told),
                None => tally.without += 1,
            }
        }
        tally.print(kind);
        tally.different
    })
}

#[test]
fn a_sample_agrees_with_opencascade() {
    assert_eq!(tables("tests/occ"), [0; 4]);
}

#[test]
#[ignore = "needs larger tables in out/occ, which are not part of the source"]
fn many_agree_with_opencascade() {
    assert_eq!(tables("out/occ"), [0; 4]);
}
