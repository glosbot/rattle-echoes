// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along curves and with different sizes against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/bevels_curves.txt` and `bevels_sizes.txt`, made by the files of the same names in
//! `kernel/cases/judges/ops`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, topology};
use feature::{Axis, Bevel, BevelSize, Extrude, chamfer, extrude, moved, turn};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};
use sketch::Border;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A piece of an outline: [border, kind, numbers...], as `ops/bevels_curves.py` says. It is walked with the material on
/// the left, at the height z.
fn piece(row: &[f64], z: f64) -> Segment {
    let n = &row[2..];
    let points = |n: &[f64]| n.chunks(2).map(|p| v(p[0], p[1], z)).collect::<Vec<_>>();
    // A walk from the larger parameter to the smaller one is the other way round.
    let turning = |curve: Curve, from: f64, to: f64| {
        let (from, to) = (from.to_radians(), to.to_radians());
        match from < to {
            true => Segment { curve, start: from, end: to },
            false => Segment { curve, start: to, end: from }.reversed(),
        }
    };
    let frame = || Frame { origin: v(n[0], n[1], z), ..Frame::WORLD };
    match row[1] as u32 {
        1 => {
            let (a, b) = (v(n[0], n[1], z), v(n[2], n[3], z));
            let direction = (b - a).unit().expect("two points");
            Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
        }
        2 => turning(Curve::Circle { frame: frame(), radius: n[2] }, n[3], n[4]),
        3 => turning(Curve::Ellipse { frame: frame(), major: n[2], minor: n[3] }, n[4], n[5]),
        4 => {
            let knots = [vec![0.0; 4], vec![1.0; 4]].concat();
            let spline = Spline { degree: 3, knots, points: points(n), weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
        }
        _ => {
            let mut points = points(n);
            let count = points.len();
            points.extend_from_within(0..3);
            let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: count as f64 }
        }
    }
}

/// The prism over the borders of the rows, from `start` to `end`.
fn prism(shapes: &mut Shapes, rows: &[Vec<f64>], start: f64, end: f64) -> Result<Body> {
    let mut borders: Vec<Border> = Vec::new();
    for (number, row) in rows.iter().enumerate() {
        let border = row[0] as usize;
        borders.resize_with(borders.len().max(border + 1), Vec::new);
        borders[border].push((number as u32, piece(row, 0.0)));
    }
    let shape = Extrude { place: Frame::WORLD, borders: &borders, start, end, taper: [0.0; 2], solid: true };
    extrude(shapes, &shape)
}

/// How far a point lies from a piece of an outline.
fn beside(piece: &Segment, p: Vec3) -> f64 {
    let at = |share: f64| (piece.curve.point(piece.start + (piece.end - piece.start) * share) - p).length();
    let mut best = (0..=400).map(|i| f64::from(i) / 400.0).min_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap_or(0.0);
    let mut step = 1.0 / 400.0;
    while step > 1e-10 {
        let near = [best - step, best + step].map(|share| share.clamp(0.0, 1.0));
        match near.into_iter().find(|share| at(*share) < at(best)) {
            Some(share) => best = share,
            None => step /= 2.0,
        }
    }
    at(best)
}

/// The turn and the shift of a case that has them.
fn placing(case: &Case) -> Result<Option<Matrix>> {
    if case.name != "far_and_turned" {
        return Ok(None);
    }
    let [x, y, z] = case.three("axis");
    let [a, b, c] = case.three("at");
    let axis = Axis { origin: Vec3::ZERO, direction: v(x, y, z) * (1.0 / v(x, y, z).length()) };
    let turned = turn(&axis, case.number("turn").to_radians())?;
    Ok(Some(Matrix { origin: v(a, b, c), ..turned }))
}

fn bevelled(case: &Case) -> Result<Ours> {
    let (pieces, sizes) = (case.rows("pieces"), case.rows("sizes"));
    let (height, mode, kind) = (case.number("height"), case.word("mode"), case.word("body"));
    let mut shapes = Shapes::default();
    let (mut body, levels) = if kind == "boss" {
        let low = case.number("low");
        let plate = prism(&mut shapes, &case.rows("plate"), 0.0, low)?;
        let boss = prism(&mut shapes, &pieces, low, height)?;
        (body::join(&shapes, &[&plate, &boss])?, vec![low])
    } else {
        let levels = if kind == "both" { vec![height, 0.0] } else { vec![height] };
        (prism(&mut shapes, &pieces, 0.0, height)?, levels)
    };
    let place = placing(case)?;
    if let Some(matrix) = place {
        body = moved(&mut shapes, &body, &matrix)?;
    }
    // Where a point of the placed body was before it was placed.
    let back = |p: Vec3| match place {
        Some(m) => {
            let d = p - m.origin;
            v(d.dot(m.x), d.dot(m.y), d.dot(m.z))
        }
        None => p,
    };
    let parts = topology(&shapes, &body)?;
    let mut bevels: Vec<Bevel> = Vec::new();
    let mut taken = Vec::new();
    for level in levels {
        for (number, edge) in parts.edges.iter().enumerate() {
            let Segment { ref curve, start, end } = edge.curve;
            let spots = [0.13, 0.5, 0.87].map(|share| back(curve.point(start + (end - start) * share)));
            for (row, size) in pieces.iter().zip(&sizes) {
                let (a, b) = (size[0], size[1]);
                let wanted = a > 0.0 || mode == "zero" || case.kind == "refused" && b > 0.0;
                if taken.contains(&number) || !wanted {
                    continue;
                }
                let along = piece(row, level);
                if !spots.iter().all(|p| beside(&along, *p) < 1e-5) {
                    continue;
                }
                // The first distance lies on the level face.
                let normal = parts.faces[edge.faces[0] as usize].centre;
                let flipped = (back(normal).z - level).abs() > 1e-6;
                let size = match mode {
                    "two" => BevelSize::Two { first: a, second: b, flipped },
                    "angle" => BevelSize::Angle { first: a, angle: case.number("angle").to_radians(), flipped },
                    _ => BevelSize::Equal(a),
                };
                match bevels.iter_mut().find(|bevel| bevel.size == size) {
                    Some(bevel) => bevel.edges.push(number as u32),
                    None => bevels.push(Bevel { edges: vec![number as u32], size }),
                }
                taken.push(number);
            }
        }
    }
    assert!(!bevels.is_empty(), "{}: no edge of the body lies on a piece with a size", case.name);
    let done = chamfer(&mut shapes, &body, &parts, &bevels)?;
    ours::body(&shapes, &done)
}

#[test]
fn bevels_curves() {
    compare("bevels_curves", bevelled);
}

#[test]
fn bevels_sizes() {
    compare("bevels_sizes", bevelled);
}
