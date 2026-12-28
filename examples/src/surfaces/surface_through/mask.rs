// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A face mask near points that have no order, as a scanner gives them.

use super::{between, sheet, shifted};
use crate::draw::{at, border, dots};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, common,
    curve::{Curve, Segment, Spline},
    cut,
    sketch::Border,
    solid::{End, Extrude, cone, extrude},
    surface::{Surface, patches::near_points},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "mask",
    name: "Theatre mask from scattered points",
    about: "A scanner gives points on a face in no order. The operation lays the smoothest surface that passes every one \
            of them within the tolerance. A second surface \
            behind it makes it solid. It is cut to the outline of a mask and given two eye \
            holes. A tight tolerance keeps the nose and the lips, a wide one smooths them away.",
    look_at: "The orange dots are the given points, and the mask runs between them. Widen the tolerance and watch the face \
              grow soft. More points give it more to hold on to.",
    variants: &["near points without an order, within a tolerance"],
    settings: &[
        Setting::length("within", "Tolerance", 1.5, 0.5, 2.0),
        Setting::count("points", "Scanned points", 420, 300, 600),
        Setting::length("nose", "Height of the nose", 11.0, 6.0, 14.0),
    ],
    build,
};

/// Half the width and half the height of the mask, and of the region where points are.
const MASK: (f64, f64) = (42.0, 56.0);
const SCAN: (f64, f64) = (46.0, 61.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (within, count, nose) = (values.number("within")?, values.count("points")?, values.number("nose")?);
    // Spread over the oval along a spiral, which leaves no two points together and no order to use.
    let points: Vec<Vec3> = (0..count)
        .map(|i| {
            let share = ((f64::from(i) + 0.5) / f64::from(count)).sqrt();
            let angle = f64::from(i) * 2.399_963_229_728_653;
            let (x, z) = (SCAN.0 * share * angle.cos(), SCAN.1 * share * angle.sin());
            Vec3::new(x, -depth(x, z, nose), z)
        })
        .collect();
    stage.step("Scanned points", "Points all over a face, in no order.");
    let marks = dots(&mut stage.shapes, &points, 1.4)?;
    stage.mark("Given points", marks)?;

    stage.step("Surface near the points", "The smoothest surface that passes all of them within the tolerance.");
    let laid = near_points(&points, None, within)?;
    let surface = Surface::Spline(Arc::new(laid.surface.clone()));
    let too_far = points.iter().filter(|&&p| surface.nearest(p).distance.abs() > within).count();
    stage.proof("Points farther away than the tolerance", too_far as f64, "", 0.0);
    stage.note("Greatest distance from a point", laid.gap, "mm");
    let skin = sheet(&mut stage.shapes, &laid.surface)?;
    stage.tool("Surface", skin.clone())?;

    stage.step(
        "Thick and to size",
        "A second surface 1.5 mm behind makes it a solid, which is cut to an oval with two eye holes.",
    );
    let wall = between(&mut stage.shapes, &laid.surface, &shifted(&laid.surface, Vec3::Y * 1.5))?;
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let around = [oval(MASK.0, MASK.1)?];
    let step = Extrude { place: upright, borders: &around, start: -30.0, end: 60.0, taper: [0.0; 2], solid: true };
    let oval = extrude(&mut stage.shapes, &step)?;
    let mask = common(&stage.shapes, &[&wall, &oval])?;
    let mut holes = Vec::new();
    for side in [-1.0, 1.0] {
        let eye = |y: f64| Vec3::new(side * 16.0, y, 12.0);
        let far = End { centre: eye(-60.0), radius: 6.5 };
        holes.push(cone(&mut stage.shapes, far, End { centre: eye(20.0), radius: 6.5 })?);
    }
    let mask = cut(&stage.shapes, &mask, &[&holes[0], &holes[1]])?;
    stage.show("Mask", Look::White, mask)?;
    Ok(())
}

/// How far a face comes forward at a place: a dome with a nose, lips, a chin, brows and hollows for the eyes.
fn depth(x: f64, z: f64, nose: f64) -> f64 {
    let bump = |cx: f64, cz: f64, rx: f64, rz: f64| (-(((x - cx) / rx).powi(2) + ((z - cz) / rz).powi(2))).exp();
    let dome = 26.0 * (1.0 - (x / 56.0).powi(2) - (z / 76.0).powi(2)).max(0.0).sqrt();
    let ridge = nose * bump(0.0, -7.0, 6.0, 8.0) + nose * 0.6 * bump(0.0, 4.0, 4.5, 11.0);
    let eyes = -5.0 * (bump(-16.0, 12.0, 10.0, 8.0) + bump(16.0, 12.0, 10.0, 8.0));
    let brows = 3.0 * (bump(-17.0, 24.0, 12.0, 5.0) + bump(17.0, 24.0, 12.0, 5.0));
    let mouth =
        4.0 * bump(0.0, -24.0, 13.0, 4.0) + 3.0 * bump(0.0, -33.0, 11.0, 4.0) - 2.5 * bump(0.0, -28.5, 14.0, 2.5);
    dome + ridge + eyes + brows + mouth + 3.5 * bump(0.0, -47.0, 13.0, 8.0)
}

/// An oval in the plane of a sketch, a little narrower at the chin.
fn oval(half_width: f64, half_height: f64) -> Result<Border> {
    let points: Vec<Vec3> = (0..24)
        .map(|i| {
            let angle = std::f64::consts::TAU * f64::from(i) / 24.0;
            let (x, y) = (angle.cos(), angle.sin());
            at(half_width * x * (1.0 + 0.1 * y), half_height * y)
        })
        .collect();
    let spline = Spline::through_closed(&points).map_err(Error::argument)?;
    let (start, end) = spline.domain();
    Ok(border([Segment { curve: Curve::Spline(Arc::new(spline)), start, end }]))
}
