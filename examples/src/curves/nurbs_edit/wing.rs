// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model wing: its section, sent with far too many control points, is made lean before the ribs are cut from it.

use super::{net, sheet};
use crate::draw::{raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    surface::{SplineSurface, thicken},
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "wing",
    name: "Ribs of a model wing",
    about: "A wing section often comes from another program as a spline of degree 5 with many knots. Before the ribs are \
            cut, the degree goes down to 3 and needless knots are taken out, never moving the curve by more than the \
            tolerance. The same lean curve, cut at the nose and pushed along the span, is the skin over the front.",
    look_at: "The two drawings above the wing are the control points before and after: many beads against few. Open the \
              tolerance and the lean net loses more.",
    variants: &[
        "take knots out, lower the degree, within a tolerance",
        "circles, ellipses, extruded and revolved surfaces as NURBS",
        "points, derivatives, cut, reversed, with more knots, with a higher degree",
    ],
    settings: &[
        Setting {
            key: "tolerance",
            name: "Tolerance",
            kind: crate::Kind::Number { default: 0.05, low: 0.02, high: 0.5, step: 0.01, unit: "mm" },
        },
        Setting::length("chord", "Chord of the wing", 180.0, 140.0, 220.0),
        Setting::count("ribs", "Ribs", 5, 3, 7),
        Setting::factor("thick", "Thickness as a share of the chord", 0.15, 0.1, 0.18),
    ],
    build,
};

/// Length of the wing and width of a rib.
const SPAN: f64 = 220.0;
const RIB: f64 = 4.0;
const SKIN: f64 = 1.2;

/// The section from the sharp back end over the top to the nose and back under it, in the x and y of a sketch.
fn section(chord: f64, thick: f64) -> Result<Spline> {
    let half = 22;
    let mut points = Vec::new();
    for number in 0..=2 * half {
        let side = if number <= half { 1.0 } else { -1.0 };
        // Close points at the nose and the back end.
        let x = (1.0 + (PI * f64::from(number) / f64::from(half)).cos()) / 2.0;
        let y =
            5.0 * thick * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1036 * x.powi(4));
        let middle = 0.12 * x * (1.0 - x);
        points.push(Vec3::new(chord * x, chord * (middle + side * y.max(0.0)), 0.0));
    }
    Spline::through(&points, None, None).map_err(Error::refused)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tolerance, chord) = (values.number("tolerance")?, values.number("chord")?);
    let (ribs, thick) = (values.count("ribs")?, values.number("thick")?);

    stage.step("Section as it came", "A smooth wing section as a spline of degree 5 with many knots.");
    let heavy = section(chord, thick)?.raised(5);

    stage.step("Made lean", "Degree 3 and as few knots as the tolerance allows.");
    let lean = heavy.lowered(3, tolerance / 2.0)?.without_knots(tolerance / 2.0)?;
    let apart = heavy.most_apart(&lean)?;

    stage.step("Ribs", "Each rib is pushed up from the lean curve, with holes for the two spars and to save weight.");
    // The section stands upright, x along the chord; the wing runs away from the viewer.
    let holes = [(0.27, 0.07, 0.29), (0.52, 0.055, 0.25), (0.73, 0.04, 0.17)];
    let borders: Vec<_> = std::iter::once(std::iter::once((0, whole(lean.clone()))).collect())
        .chain(holes.map(|(x, y, r)| round_hole(Vec3::new(x * chord, y * chord * 0.6, 0.0), r * thick * chord)))
        .collect();
    let mut all = Vec::new();
    for number in 0..ribs {
        let y = (SPAN - RIB) * f64::from(number) / f64::from(ribs - 1);
        let origin = Vec3::new(0.0, y + RIB, 0.0);
        let place = Frame { origin, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        all.push(raise(&mut stage.shapes, &place, &borders, RIB)?);
    }
    stage.show("Ribs", Look::Wood, together(&all)?)?;

    stage.step("Spars", "Two round spars through the first two holes of all ribs.");
    let mut spars = Vec::new();
    for (x, y, r) in &holes[..2] {
        let (x, z) = (x * chord, y * chord * 0.6);
        let (from, to) = (Vec3::new(x, -8.0, z), Vec3::new(x, SPAN + 8.0, z));
        spars.push(rod(&mut stage.shapes, from, to, r * thick * chord)?);
    }
    stage.show("Spars", Look::Black, together(&spars)?)?;

    stage.step(
        "Front skin",
        "The lean curve is cut at the nose and a little behind, and pushed along the span into an exact NURBS surface.",
    );
    let (start, end) = lean.domain();
    let nose = nose_of(&lean);
    let front = lean.piece(start + (nose - start) * 0.55, nose + (end - nose) * 0.2);
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };
    let surface = SplineSurface::extruded(&front.moved(&upright), Vec3::Y * SPAN);
    let skin = sheet(&mut stage.shapes, surface.reversed_u(), 0.006)?;
    let skin = thicken(&mut stage.shapes, &skin, SKIN, false)?;
    stage.show("Front skin", Look::Clear, skin)?;

    stage.step("Control points", "The nets of the curve before and after, drawn above the wing.");
    for (name, curve, height, look) in
        [("Control points as it came", &heavy, 195.0, Look::Grey), ("Lean control points", &lean, 130.0, Look::Blue)]
    {
        let place = Matrix { origin: Vec3::new(0.0, 0.0, height), ..upright };
        let points: Vec<Vec3> = curve.points.iter().map(|point| place.point(*point)).collect();
        let beads = net(&mut stage.shapes, &points, points.len(), 2.6, 0.6)?;
        stage.mark(name, beads)?;
        // Without the last bit before the sharp end, where a wire cannot turn around.
        let (start, end) = curve.domain();
        let open = curve.piece(start, end - (end - start) * 0.05);
        let line = whole(open.moved(&place));
        let line = wires(&mut stage.shapes, [&line], 1.5)?;
        stage.show(format!("Curve, {}", name.to_lowercase()), look, line)?;
    }

    stage.note("Control points as it came", heavy.points.len() as f64, "");
    stage.note("Control points made lean", lean.points.len() as f64, "");
    stage.note("Farthest the curve moved", apart, "mm");
    stage.proof("Within the tolerance (1 is yes)", f64::from(u8::from(apart <= tolerance)), "", 1.0);
    Ok(())
}

/// The parameter where the curve is farthest to the front, which is where x is least.
fn nose_of(curve: &Spline) -> f64 {
    curve.nearest(Vec3::new(-1000.0, 0.0, 0.0))
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}
