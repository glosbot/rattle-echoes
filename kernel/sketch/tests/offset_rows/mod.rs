// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Draws the outlines of the cases `kernel/cases/judged/sketch-offset*.txt` and pushes areas up, so that they can be
//! measured. The test that includes it has the modules `judged` and `ours`.
//!
//! `judged.rs` finds the cases through `CARGO_MANIFEST_DIR`. `build.py` hands that to Rattle only for tests in whose
//! folder the name stands, so it has to stand here.
#![allow(dead_code)]

use crate::judged::{Case, Ours};
use crate::ours;
use body::{Body, Shapes};
use feature::{Extrude, extrude};
use num::{Result, Vec3};
use sketch::{Area, Border, Corners, Curve, CurveKind, Drawing, areas};
use std::collections::HashSet;
use std::f64::consts::FRAC_PI_4;

pub const HEIGHT: f64 = 10.0;
/// Outside of every outline.
pub const OUTSIDE: Vec3 = Vec3 { x: -4321.0, y: 54321.0, z: 0.0 };

pub fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// The centre of an arc from a to b with this bulge, the tangent of a quarter of its angle.
pub fn centre(a: Vec3, b: Vec3, bulge: f64) -> Vec3 {
    let (middle, half) = ((a + b) * 0.5, (b - a) * 0.5);
    middle + Vec3::new(-half.y, half.x, 0.0) * ((1.0 - bulge * bulge) / (2.0 * bulge))
}

/// Draws rows as `ops/sketch-offset.py` describes them.
pub fn drawn(drawing: &mut Drawing, rows: &[Vec<f64>], closed: bool) -> Vec<u32> {
    let at = |row: &[f64], i: usize| Vec3::new(row[i], row[i + 1], 0.0);
    if rows[0][0] == 3.0 {
        let line = |row: &Vec<f64>| {
            let (start, end) = (drawing.point(at(row, 1)), drawing.point(at(row, 3)));
            add(drawing, CurveKind::Line { start, end })
        };
        return rows.iter().map(line).collect();
    }
    let corners: Vec<u32> = rows.iter().map(|row| drawing.point(at(row, 1))).collect();
    let mut curves = Vec::new();
    for (i, row) in rows.iter().enumerate().take(rows.len() - usize::from(!closed)) {
        let (start, end) = (corners[i], corners[(i + 1) % rows.len()]);
        let kind = match row[0] as i32 {
            0 => CurveKind::Line { start, end },
            1 => {
                let middle = centre(drawing.points[start as usize], drawing.points[end as usize], row[3]);
                let centre = drawing.point(middle);
                let (start, end) = if row[3] > 0.0 { (start, end) } else { (end, start) };
                CurveKind::Arc { centre, start, end }
            }
            _ => {
                let points = vec![start, drawing.point(at(row, 3)), drawing.point(at(row, 5)), end];
                CurveKind::Control { points, degree: 3, closed: false }
            }
        };
        curves.push(add(drawing, kind));
    }
    curves
}

/// An ellipse in as many pieces as OpenCascade gets, because the faces are counted.
pub fn ellipse(drawing: &mut Drawing, [x, y, a, b]: [f64; 4]) -> Vec<u32> {
    let centre = drawing.point(Vec3::new(x, y, 0.0));
    let place = |i: usize| {
        let (sin, cos) = (i as f64 * FRAC_PI_4).sin_cos();
        Vec3::new(x + a * cos, y + b * sin, 0.0)
    };
    let corners: Vec<u32> = (0..8).map(|i| drawing.point(place(i))).collect();
    let piece = |i: usize| {
        let ends = Some([corners[i], corners[(i + 1) % 8]]);
        add(drawing, CurveKind::Ellipse { centre, major: Vec3::new(a, 0.0, 0.0), minor: b, ends })
    };
    (0..8).map(piece).collect()
}

pub fn corners(case: &Case) -> Corners {
    match case.word("corners") {
        "sharp" => Corners::Sharp,
        "straight" => Corners::Straight,
        "round" => Corners::Round,
        "cut" => Corners::Cut,
        other => panic!("{}: what are {other} corners?", case.name),
    }
}

/// The areas pushed up, as one body.
pub fn raised(areas: &[Area]) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let raise = |area: &Area| {
        let place = area.place;
        extrude(
            &mut shapes,
            &Extrude { place, borders: &area.borders, start: 0.0, end: HEIGHT, taper: [0.0; 2], solid: true },
        )
    };
    let bodies = areas.iter().map(raise).collect::<Result<Vec<Body>>>()?;
    match &bodies[..] {
        [] => Ok(Ours::default()),
        [body] => ours::body(&shapes, body),
        many => {
            let all: Vec<&Body> = many.iter().collect();
            ours::body(&shapes, &body::join(&shapes, &all)?)
        }
    }
}

/// The areas that these curves border alone.
pub fn within(drawing: &Drawing, new: &[u32]) -> Result<Vec<Area>> {
    let curves = new.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    let all = areas(&Drawing { curves, ..drawing.clone() })?;
    let used = |border: &Border| border.iter().map(|(curve, _)| *curve).collect::<HashSet<u32>>();
    let holes: Vec<_> = all.iter().flat_map(|area| area.borders[1..].iter().map(used)).collect();
    // What lies in a hole borders an area too, but was not swept.
    Ok(all.into_iter().filter(|area| !holes.contains(&used(&area.borders[0]))).collect())
}
