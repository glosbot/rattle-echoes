// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The front of a small car: the bonnet is made longer at the nose, gets an inner skin below it, and each wheel arch
//! gets its lining.

use super::front::{self, HALF};
use super::{half_round, sheet};
use crate::draw::{arc, at, border, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    moved,
    surface::{
        SplineSurface, Surface,
        patches::{Border, Going, extended, offset},
    },
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "bonnet",
    name: "Car bonnet with inner skin and wheel arch linings",
    about: "The front end of a small car. The bonnet was drawn too short: the operation makes it longer until it \
            reaches down over the nose. A real bonnet has a second, inner sheet below the outer one, a fixed distance \
            away. Below the fenders the same is done to the round wheel arches, where the result is exact.",
    look_at: "The outer skin is lifted off the inner one. Red is what was added to the drawn blue part. Change the \
              length of the nose and the way it goes on, then lower the lift to close the bonnet.",
    variants: &["extend", "offset, exact", "offset, fitted within a distance", "cut to a range, split"],
    settings: &[
        Setting::length("reach", "Added length of the nose", 30.0, 10.0, 40.0),
        Setting::choice("way", "How the nose goes on", &["with the same bend", "straight on"]),
        Setting::length("depth", "Distance between the two skins", 6.0, 3.0, 10.0),
        Setting::length("lift", "Outer skin lifted by", 20.0, 0.0, 50.0),
    ],
    build,
};

/// The middle of the wheels in y and z, and the radius of the fender above them.
const WHEEL: (f64, f64) = (-8.0, 20.0);
const FENDER: f64 = 29.0;
/// How far the fitted inner skin may lie from the true one, in mm.
const WITHIN: f64 = 0.01;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (reach, depth, lift) = (values.number("reach")?, values.number("depth")?, values.number("lift")?);
    let going = if values.choice("way")? == "straight on" { Going::Straight } else { Going::Bent };

    stage.step("The drawn bonnet", "A curved sheet of 116 x 100 mm, highest in the middle and falling to the front.");
    let drawn = bonnet();
    let skin = sheet(&mut stage.shapes, drawn.clone())?;
    stage.before("The bonnet as it was drawn", skin)?;

    stage.step(
        "Make it longer",
        "Every line along the bonnet goes on past the front edge, by the added length at least.",
    );
    let long = extended(&drawn, Border::HighV, reach, going)?;
    let (start, old) = drawn.domain_v();
    let end = long.domain_v().1;
    let mut moved_by = 0.0f64;
    for i in 0..=20 {
        for j in 0..=20 {
            let (u, v) = (f64::from(i) / 20.0, start + (old - start) * f64::from(j) / 20.0);
            moved_by = moved_by.max((long.point(u, v) - drawn.point(u, v)).length());
        }
    }
    stage.proof("Largest move of the old part", moved_by, "mm", 0.0);
    let grown = (0..=32).map(|i| long.line_at_u(f64::from(i) / 32.0).length(old, end));
    stage.proof("Growth of the shortest line along the bonnet", grown.fold(f64::INFINITY, f64::min), "mm", reach);
    let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
    for (name, look, range) in
        [("Outer skin, as drawn", Look::Blue, (start, old)), ("Outer skin, added nose", Look::Red, (old, end))]
    {
        let body = sheet(&mut stage.shapes, long.piece((0.0, 1.0), range))?;
        let body = moved(&mut stage.shapes, &body, &up)?;
        stage.show(name, look, body)?;
    }

    stage.step(
        "Inner skin",
        "A second surface at a fixed distance below the first. A free surface has no exact partner: the operation fits \
         one that stays within a hundredth of a millimetre.",
    );
    let outer = Surface::Spline(Arc::new(long.clone()));
    // The front of this surface looks down, so a distance above 0 goes down
    let inner = offset(&outer, depth, WITHIN)?;
    let mut worst = 0.0f64;
    for i in 0..=20 {
        for j in 0..=40 {
            let (u, v) = (f64::from(i) / 20.0, start + (end - start) * f64::from(j) / 40.0);
            let (point, normal) = outer.point_and_normal(u, v);
            let normal = normal.ok_or_else(|| Error::broken("the bonnet has no front here"))?;
            worst = worst.max((inner.surface.point(u, v) - point - normal * depth).length());
        }
    }
    stage.note("Largest distance of the fitted skin from the true one", inner.gap, "mm");
    stage.note("Largest distance at 861 other places", worst, "mm");
    let Surface::Spline(inner) = inner.surface else { return Err(Error::broken("the offset is no spline surface")) };
    let inner = (*inner).clone();
    let body = sheet(&mut stage.shapes, inner.clone())?;
    stage.show("Inner skin", Look::Aluminium, body)?;

    stage.step("Sides", "Each side plate reaches up to the inner skin and leaves room for a wheel.");
    let side = side_plate(stage, &inner)?;
    stage.show("Side plates", Look::Blue, side)?;

    stage.step(
        "Wheel arches",
        "Above each wheel a half cylinder of 29 mm radius, and below it its lining, 5 mm inside. The offset of a \
         cylinder is a cylinder again, so this one is exact.",
    );
    let (mut fenders, mut linings) = (Vec::new(), Vec::new());
    for left in [HALF + 0.2, -HALF - 18.2] {
        let frame = Frame { origin: Vec3::new(left, WHEEL.0, WHEEL.1), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let round = Surface::Cylinder { frame, radius: FENDER };
        let lining = offset(&round, -5.0, WITHIN)?;
        if left > 0.0 {
            stage.note("Error of the exact offset", lining.gap, "mm");
            let area = lining.surface.area((0.0, PI), (0.0, 18.0));
            stage.proof("Area of one lining", area, "mm²", PI * (FENDER - 5.0) * 18.0);
        }
        fenders.push(half_round(&mut stage.shapes, round, 2.0)?);
        linings.push(half_round(&mut stage.shapes, lining.surface, 1.2)?);
    }
    stage.show("Fenders", Look::Blue, together(&fenders)?)?;
    stage.show("Wheel arch linings", Look::Black, together(&linings)?)?;

    stage.step("Wheels", "Two wheels with hubs under the fenders.");
    let (mut tyres, mut hubs) = (Vec::new(), Vec::new());
    for out in [1.0, -1.0] {
        let hub = |x: f64| Vec3::new(out * x, WHEEL.0, WHEEL.1);
        tyres.push(rod(&mut stage.shapes, hub(55.0), hub(69.0), 18.0)?);
        hubs.push(rod(&mut stage.shapes, hub(69.2), hub(73.0), 8.0)?);
    }
    stage.show("Tyres", Look::Black, together(&tyres)?)?;
    stage.show("Hubs", Look::Aluminium, together(&hubs)?)?;

    front::build(stage, &inner)
}

/// A side plate on each side. Its top follows the inner skin, so that nothing shows between the two.
fn side_plate(stage: &mut Stage, inner: &SplineSurface) -> Result<Body> {
    let (start, end) = inner.domain_v();
    let under: Vec<Vec3> = (0..=16)
        .map(|i| {
            let v = start + (end - start) * f64::from(i) / 16.0;
            let p = inner.point(front::across(inner, -HALF, v), v);
            at(p.y, p.z - 0.2)
        })
        .collect();
    let (back, nose) = (under[0], under[16]);
    let (y, z) = WHEEL;
    let (bottom, reach) = (-2.0, FENDER - 4.0);
    let (chin, rear) = (at(nose.x, bottom), at(back.x, bottom));
    let top = Spline::through(&under, None, None).map_err(Error::refused)?;
    let (from, to) = top.domain();
    let outline = border([
        line(chin, at(y - reach, bottom))?,
        line(at(y - reach, bottom), at(y - reach, z))?,
        arc(at(y, z), reach, PI, 0.0),
        line(at(y + reach, z), at(y + reach, bottom))?,
        line(at(y + reach, bottom), rear)?,
        line(rear, back)?,
        Segment { curve: Curve::Spline(Arc::new(top)), start: from, end: to },
        line(nose, chin)?,
    ]);
    let mut plates = Vec::new();
    for x in [HALF - 3.0, -HALF] {
        let place = Frame { origin: Vec3::new(x, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        plates.push(raise(&mut stage.shapes, &place, std::slice::from_ref(&outline), 3.0)?);
    }
    together(&plates)
}

/// u runs across the car, v from the windshield towards the nose.
fn bonnet() -> SplineSurface {
    // For each row of points: y and the height in the middle
    let rows = [(68.0, 76.0), (34.0, 79.0), (0.0, 76.0), (-30.0, 67.0)];
    let mut points = Vec::new();
    for (x, drop) in [(-56.0, 8.0), (-28.0, -3.0), (28.0, -3.0), (56.0, 8.0)] {
        points.extend(rows.iter().map(|&(y, z)| Vec3::new(x, y, z - drop)));
    }
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    SplineSurface { degree_u: 3, degree_v: 3, knots_u: knots.clone(), knots_v: knots, points, weights: Vec::new() }
}
