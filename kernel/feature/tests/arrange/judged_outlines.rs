// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The layouts that the judges have looked at, measured with our exact distances.

use crate::judged::{Case, Ours};
use area2d::{Area, Border};
use feature::{Placed, clearance};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn line(a: Vec3, b: Vec3) -> Result<Segment> {
    let way = b - a;
    let direction = way.unit().ok_or_else(|| Error::argument("a side without length"))?;
    Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: way.length() })
}

/// One border of a row of `shapes`, see the file of the cases.
fn border(row: &[f64]) -> Result<Border> {
    let n = &row[3..];
    let frame = || Frame { origin: at(n[0], n[1]), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    let round = |curve| vec![(0, Segment { curve, start: 0.0, end: TAU })];
    let through = |corners: &[Vec3]| (1..corners.len()).map(|i| Ok((0, line(corners[i - 1], corners[i])?))).collect();
    let pairs = |n: &[f64]| n.chunks(2).map(|p| at(p[0], p[1])).collect::<Vec<Vec3>>();
    Ok(match row[2] as u32 {
        0 => {
            let mut corners = pairs(n);
            corners.push(corners[0]);
            return through(&corners);
        }
        1 => round(Curve::Circle { frame: frame(), radius: n[2] }),
        2 => round(Curve::Ellipse { frame: frame(), major: n[2], minor: n[3] }),
        _ => {
            let spline = Spline {
                degree: 3,
                knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
                points: pairs(&n[..8]),
                weights: Vec::new(),
            };
            let mut corners = pairs(&n[6..]);
            corners.push(at(n[0], n[1]));
            let mut border = vec![(0, Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 })];
            let rest: Result<Border> = through(&corners);
            border.extend(rest?);
            border
        }
    })
}

/// The sum of the areas of the copies and the smallest distance between two of them.
fn layout(case: &Case) -> Result<Ours> {
    let shapes = case.rows("shapes");
    let mut copies: Vec<Vec<Border>> = Vec::new();
    let mut sum = 0.0;
    for place in case.rows("places") {
        let part = place[0] as u32;
        let borders =
            shapes.iter().filter(|row| row[0] as u32 == part).map(|row| border(row)).collect::<Result<Vec<_>>>()?;
        let size: f64 = area2d::join(&wound(&borders)?)?.iter().map(|a| a.size).sum();
        sum += size;
        let (sin, cos) = place[1].to_radians().sin_cos();
        let side = if place[2] > 0.5 { -1.0 } else { 1.0 };
        let matrix =
            Matrix { x: at(cos * side, sin * side), y: at(-sin, cos), z: Vec3::Z, origin: at(place[3], place[4]) };
        let placed = Placed {
            part: 0,
            copy: 0,
            plate: 0,
            angle: 0.0,
            mirrored: false,
            shift: Vec2::new(place[3], place[4]),
            matrix,
        };
        let outline = Area { borders, size, centre: Vec2::new(0.0, 0.0) };
        copies.push(placed.borders(&outline)?);
    }
    let mut least = f64::INFINITY;
    for i in 0..copies.len() {
        for j in i + 1..copies.len() {
            least = least.min(clearance(&copies[i], &copies[j])?);
        }
    }
    Ok(Ours::numbers(&[("volume", sum), ("distance", least)]))
}

/// The holes against the outer border, as `join` wants them: each is turned when it runs the same way.
fn wound(borders: &[Border]) -> Result<Vec<Border>> {
    let way = |border: &Border| {
        let points: Vec<Vec3> = border
            .iter()
            .flat_map(|(_, s)| (0..8).map(move |k| s.curve.point(s.start + (s.end - s.start) * f64::from(k) / 8.0)))
            .collect();
        (1..points.len()).map(|i| (points[i - 1] - points[0]).cross(points[i] - points[0]).z).sum::<f64>() > 0.0
    };
    Ok(borders
        .iter()
        .enumerate()
        .map(|(i, border)| {
            if way(border) == (i == 0) {
                border.clone()
            } else {
                border.iter().rev().map(|(n, s)| (*n, s.reversed())).collect()
            }
        })
        .collect())
}

#[test]
fn measure_arrange() {
    crate::judged::compare("measure_arrange", layout);
}
