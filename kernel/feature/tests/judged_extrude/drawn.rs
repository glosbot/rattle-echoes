// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads the outlines of the cases: a list of pieces [area, border, kind, numbers...], as `ops/extrude_curves.py` says.

use feature::{Extrusion, Start};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::sync::Arc;

pub const PLAIN: Extrusion = Extrusion {
    place: Frame::WORLD,
    areas: &[],
    direction: None,
    start: Start::At(0.0),
    ends: [None, None],
    taper: [0.0; 2],
    single: &[],
    thin: None,
    solid: true,
    closes: false,
};

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn piece(kind: f64, n: &[f64]) -> Result<Segment> {
    let points = |n: &[f64]| n.chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect::<Vec<_>>();
    let place = |turn: f64| {
        let turn = turn.to_radians();
        let x = Vec3::new(turn.cos(), turn.sin(), 0.0);
        Frame { origin: Vec3::new(n[0], n[1], 0.0), x, y: Vec3::Z.cross(x), z: Vec3::Z }
    };
    Ok(match kind as u32 {
        1 => line(Vec3::new(n[0], n[1], 0.0), Vec3::new(n[2], n[3], 0.0)),
        2 => {
            let curve = Curve::Circle { frame: place(0.0), radius: n[2] };
            Segment { curve, start: n[3].to_radians(), end: n[4].to_radians() }
        }
        3 => {
            let curve = Curve::Ellipse { frame: place(n[4]), major: n[2], minor: n[3] };
            Segment { curve, start: n[5].to_radians(), end: n[6].to_radians() }
        }
        4 => {
            let points = points(&n[2..]);
            let knots = [vec![0.0; points.len()], vec![1.0; points.len()]].concat();
            let spline = Spline { degree: points.len() - 1, knots, points, weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start: n[0], end: n[1] }
        }
        5 => {
            let mut points = points(&n[2..]);
            let count = points.len();
            points.extend_from_within(0..3);
            let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start: n[0], end: n[1] }
        }
        _ => return Err(Error::argument(format!("no piece has the kind {kind}"))),
    })
}

/// The areas with their borders. The pieces are numbered from 0 in the order of the list.
pub fn areas(rows: &[Vec<f64>]) -> Result<Vec<Vec<Border>>> {
    let mut areas: Vec<Vec<Border>> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let (area, border) = (row[0] as usize, row[1] as usize);
        areas.resize_with(areas.len().max(area + 1), Vec::new);
        let borders = &mut areas[area];
        borders.resize_with(borders.len().max(border + 1), Vec::new);
        borders[border].push((i as u32, piece(row[2], &row[3..])?));
    }
    Ok(areas)
}
