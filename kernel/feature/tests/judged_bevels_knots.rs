// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along ellipses and splines that meet other bevels, against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/bevels_knots.txt`, made by `kernel/cases/judges/ops/bevels_knots.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, topology};
use feature::{Bevel, BevelCorner, BevelSize, Extrude, chamfer_with, extrude};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A piece of an outline: [border, kind, numbers...], as `ops/bevels_help` says. It is walked with the material on the
/// left, at the height z.
fn piece(row: &[f64], z: f64) -> Segment {
    let n = &row[2..];
    let frame = || Frame { origin: v(n[0], n[1], z), ..Frame::WORLD };
    // A walk from the larger parameter to the smaller one is the other way round.
    let turning = |curve: Curve, from: f64, to: f64| {
        let (from, to) = (from.to_radians(), to.to_radians());
        match from < to {
            true => Segment { curve, start: from, end: to },
            false => Segment { curve, start: to, end: from }.reversed(),
        }
    };
    match row[1] as u32 {
        1 => {
            let (a, b) = (v(n[0], n[1], z), v(n[2], n[3], z));
            let direction = (b - a).unit().expect("two points");
            Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
        }
        2 => turning(Curve::Circle { frame: frame(), radius: n[2] }, n[3], n[4]),
        3 => turning(Curve::Ellipse { frame: frame(), major: n[2], minor: n[3] }, n[4], n[5]),
        _ => {
            let points = n.chunks(2).map(|p| v(p[0], p[1], z)).collect();
            let knots = [vec![0.0; 4], vec![1.0; 4]].concat();
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
        }
    }
}

/// The borders of the rows; a `hole` is walked the other way round.
fn outline(rows: &[Vec<f64>], hole: bool) -> Border {
    let mut border: Border = rows.iter().enumerate().map(|(i, row)| (i as u32, piece(row, 0.0))).collect();
    if hole {
        border = border.into_iter().rev().map(|(number, side)| (number + 8, side.reversed())).collect();
    }
    border
}

fn prism(shapes: &mut Shapes, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    let shape = Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true };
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

/// The body before the bevels, and the heights of the rims that get them.
fn body(case: &Case, shapes: &mut Shapes, pieces: &[Vec<f64>]) -> Result<(Body, Vec<f64>)> {
    let height = case.number("height");
    let own = outline(pieces, false);
    Ok(match case.word("body") {
        "pocket" => {
            let borders = [outline(&case.rows("plate"), false), outline(pieces, true)];
            (prism(shapes, &borders, 0.0, height)?, vec![height])
        }
        "foot" => {
            let plate = prism(shapes, &[outline(&case.rows("plate"), false)], -case.number("low"), 0.0)?;
            let block = prism(shapes, &[own], 0.0, height)?;
            (body::join(shapes, &[&plate, &block])?, vec![0.0])
        }
        "pin" => {
            let plate = prism(shapes, &[own], 0.0, height)?;
            let [x, y, radius] = case.three("pin");
            let frame = Frame { origin: v(x, y, 0.0), ..Frame::WORLD };
            let circle = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
            let pin = prism(shapes, &[vec![(0, circle)]], case.number("bottom"), case.number("top"))?;
            (body::join(shapes, &[&plate, &pin])?, vec![height])
        }
        "all" => (prism(shapes, &[own], 0.0, height)?, vec![height, 0.0]),
        _ => (prism(shapes, &[own], 0.0, height)?, vec![height]),
    })
}

/// Adds an edge to the bevel of its size.
fn add(bevels: &mut Vec<Bevel>, edge: usize, size: BevelSize) {
    match bevels.iter_mut().find(|bevel| bevel.size == size) {
        Some(bevel) => bevel.edges.push(edge as u32),
        None => bevels.push(Bevel { edges: vec![edge as u32], size }),
    }
}

fn bevelled(case: &Case) -> Result<Ours> {
    let (pieces, sizes) = (case.rows("pieces"), case.rows("sizes"));
    let (mode, vertical) = (case.word("mode"), case.number("vertical"));
    let mut shapes = Shapes::default();
    let (body, levels) = body(case, &mut shapes, &pieces)?;
    let parts = topology(&shapes, &body)?;
    let mut bevels: Vec<Bevel> = Vec::new();
    let mut taken = Vec::new();
    for level in levels {
        for (number, edge) in parts.edges.iter().enumerate() {
            let Segment { ref curve, start, end } = edge.curve;
            let spots = [0.13, 0.5, 0.87].map(|share| curve.point(start + (end - start) * share));
            for (row, size) in pieces.iter().zip(&sizes) {
                let (a, b) = (size[0], size[1]);
                let wanted = a > 0.0 || mode == "zero";
                if taken.contains(&number) || !wanted || !spots.iter().all(|p| beside(&piece(row, level), *p) < 1e-5) {
                    continue;
                }
                // The first distance lies on the level face.
                let flipped = (parts.faces[edge.faces[0] as usize].centre.z - level).abs() > 1e-6;
                let size = match mode {
                    "two" => BevelSize::Two { first: a, second: b, flipped },
                    _ => BevelSize::Equal(a),
                };
                add(&mut bevels, number, size);
                taken.push(number);
            }
        }
    }
    if vertical > 0.0 {
        for (number, edge) in parts.edges.iter().enumerate() {
            if matches!(edge.curve.curve, Curve::Line { direction, .. } if direction.z.abs() > 0.5) {
                add(&mut bevels, number, BevelSize::Equal(vertical));
            }
        }
    }
    assert!(!bevels.is_empty(), "{}: no edge of the body lies on a piece with a size", case.name);
    let corner = if case.word("corner") == "mitre" { BevelCorner::Mitre } else { BevelCorner::Tip };
    let done = chamfer_with(&mut shapes, &body, &parts, &bevels, corner)?;
    ours::body(&shapes, &done)
}

#[test]
fn bevels_knots() {
    compare("bevels_knots", bevelled);
}
