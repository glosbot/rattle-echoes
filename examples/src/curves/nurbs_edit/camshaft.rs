// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A camshaft: each cam outline is two lines, an arc and half an ellipse, joined into one NURBS curve.

use super::net;
use crate::draw::{arc, arrow, line, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "camshaft",
    name: "Camshaft",
    about: "Three cams turn on one shaft, each a third of a turn after the one before. The outline of a cam is an arc, two \
            straight flanks and an elliptical nose. Written as NURBS and joined, they are one curve, which the cam is \
            pushed up from in a single smooth face.",
    look_at: "Above the shaft stands one cam outline: the joined curve with its control points and, as arrows, its \
              direction. Switch on the four single pieces to see what it was made of.",
    variants: &[
        "several curves into one",
        "circles, ellipses, extruded and revolved surfaces as NURBS",
        "points, derivatives, cut, reversed, with more knots, with a higher degree",
    ],
    settings: &[
        Setting::length("base", "Radius of the back of the cam", 16.0, 14.0, 22.0),
        Setting::length("flank", "Length of the straight flanks", 6.0, 3.0, 16.0),
        Setting::length("nose", "Length of the nose", 30.0, 12.0, 36.0),
        Setting::length("width", "Width of a cam", 14.0, 9.0, 20.0),
    ],
    build,
};

/// Radius of the shaft, and the places of the cams along it.
const SHAFT: f64 = 9.0;
const PLACES: [f64; 3] = [-55.0, 0.0, 55.0];

/// The four pieces of the outline in the order in which they are walked.
fn pieces(base: f64, flank: f64, nose: f64) -> Result<[Segment; 4]> {
    let frame = Frame { origin: Vec3::X * flank, ..Frame::WORLD };
    // The longer half axis of an ellipse lies along x of its frame.
    let tip = if nose >= base {
        Segment { curve: Curve::Ellipse { frame, major: nose, minor: base }, start: -FRAC_PI_2, end: FRAC_PI_2 }
    } else {
        let frame = Frame { x: Vec3::Y, y: -Vec3::X, ..frame };
        Segment { curve: Curve::Ellipse { frame, major: base, minor: nose }, start: PI, end: TAU }
    };
    Ok([
        arc(Vec3::ZERO, base, FRAC_PI_2, 3.0 * FRAC_PI_2),
        line(Vec3::new(0.0, -base, 0.0), Vec3::new(flank, -base, 0.0))?,
        tip,
        line(Vec3::new(flank, base, 0.0), Vec3::new(0.0, base, 0.0))?,
    ])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (base, flank) = (values.number("base")?, values.number("flank")?);
    let (nose, width) = (values.number("nose")?, values.number("width")?);
    let parts = pieces(base, flank, nose)?;

    stage.step("Outline pieces", "Half a circle at the back, two straight flanks and half an ellipse as the nose.");
    let apart = [-Vec3::X, -Vec3::Y, Vec3::X, Vec3::Y];
    let mut loose = Vec::new();
    for (piece, way) in parts.iter().zip(apart) {
        let spline = piece.to_spline().moved(&shown(way * 7.0));
        loose.push(whole(spline));
    }
    let loose = wires(&mut stage.shapes, &loose, 1.6)?;
    stage.before("The four pieces", loose)?;

    stage.step("Joined into one", "The pieces are written as NURBS and joined end to end into one closed curve.");
    let curve = Spline::joined(&parts, 1e-6)?;
    let outline = whole(curve.clone());

    stage.step("Cams", "Each cam is pushed up from the curve around the hole for the shaft, turned by a third.");
    let looks = [Look::Steel, Look::Brass, Look::Steel];
    for (number, x) in PLACES.iter().enumerate() {
        let turn = TAU * number as f64 / 3.0 + FRAC_PI_2;
        let (sin, cos) = turn.sin_cos();
        let origin = Vec3::new(x - width / 2.0, 0.0, 0.0);
        let place = Frame { origin, x: Vec3::new(0.0, cos, sin), y: Vec3::new(0.0, -sin, cos), z: Vec3::X };
        let borders = [std::iter::once((0, outline.clone())).collect(), round_hole(Vec3::ZERO, SHAFT)];
        let cam = raise(&mut stage.shapes, &place, &borders, width)?;
        stage.show(format!("Cam {}", number + 1), looks[number], cam)?;
    }

    stage.step("Shaft", "A round shaft through the three cams.");
    let shaft = rod(&mut stage.shapes, Vec3::X * -90.0, Vec3::X * 90.0, SHAFT)?;
    stage.show("Shaft", Look::Aluminium, shaft)?;

    stage.step("The one curve", "The joined curve stands above, with its control points and its directions.");
    let line = whole(curve.moved(&shown(Vec3::ZERO)));
    let line = wires(&mut stage.shapes, [&line], 2.4)?;
    stage.show("Joined outline", Look::Blue, line)?;
    let points: Vec<Vec3> = curve.points.iter().map(|point| shown(Vec3::ZERO).point(*point)).collect();
    // The first and the last point are one and the same place.
    let beads = net(&mut stage.shapes, &points[..points.len() - 1], points.len() - 1, 3.6, 0.8)?;
    stage.mark("Control points", beads)?;
    let arrows = directions(&mut stage.shapes, &curve)?;
    stage.mark("Directions", arrows)?;

    stage.note("Control points of the joined curve", curve.points.len() as f64, "");
    let (start, end) = curve.domain();
    let sum = PI * base + 2.0 * flank + ellipse_length(nose, base) / 2.0;
    stage.proof("Length of the joined curve", curve.length(start, end), "mm", sum);
    let area = PI * base * base / 2.0 + 2.0 * base * flank + PI * base * nose / 2.0;
    stage.proof("Area inside the joined curve", area_of(&curve), "mm²", area);
    Ok(())
}

/// The place above the shaft where the flat drawing stands, seen from the front.
fn shown(by: Vec3) -> Matrix {
    Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(-10.0, 0.0, 66.0) + Vec3::new(by.x, 0.0, by.y) }
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// Arrows along the first derivative at eight places.
fn directions(shapes: &mut Shapes, curve: &Spline) -> Result<echoes_kernel::Body> {
    let (start, end) = curve.domain();
    let matrix = shown(Vec3::ZERO);
    let mut arrows = Vec::new();
    for number in 0..8 {
        let t = start + (end - start) * (f64::from(number) + 0.5) / 8.0;
        let [point, way, _] = curve.derivatives(t);
        let way = way.unit().ok_or_else(|| Error::argument("the curve stands still"))?;
        // Just outside the curve, so that the arrow runs beside it.
        let from = point + way.cross(Vec3::Z) * 7.0;
        arrows.push(arrow(shapes, matrix.point(from), matrix.point(from + way * 12.0), 1.4)?);
    }
    together(&arrows)
}

/// The area inside a closed curve in the xy plane: half the integral of x dy - y dx.
fn area_of(curve: &Spline) -> f64 {
    let (start, end) = curve.domain();
    let steps = 4000;
    let h = (end - start) / f64::from(steps);
    let part = |t: f64| {
        let [p, d, _] = curve.derivatives(t);
        (p.x * d.y - p.y * d.x) / 2.0
    };
    // Two places of Gauss in each step, which lie inside it and so never on a knot between two pieces.
    let offset = 0.5 / 3.0_f64.sqrt();
    let inner = |k: i32| {
        let middle = start + h * (f64::from(k) + 0.5);
        (part(middle - h * offset) + part(middle + h * offset)) * h / 2.0
    };
    (0..steps).map(inner).sum()
}

/// The length of a whole ellipse, by the quick row of the arithmetic and geometric mean.
fn ellipse_length(a: f64, b: f64) -> f64 {
    let (mut x, mut y, mut sum, mut weight) = (a.max(b), a.min(b), 0.0, 0.5);
    let first = x;
    sum += weight * (x * x - y * y);
    for _ in 0..8 {
        let half = (x - y) / 2.0;
        (x, y) = ((x + y) / 2.0, (x * y).sqrt());
        weight *= 2.0;
        sum += weight * half * half;
    }
    TAU * (first * first - sum) / x
}
