// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One drawn surface, two parts: a bearing bush that goes into a bore, or a sleeve that goes over a shaft.

use super::front::arrows;
use crate::draw::{at, block, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3, cut, measure, moved,
    solid::{Revolve, revolve},
    surface::{reverse, thicken},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "bush",
    name: "Bearing bush or wear sleeve from one surface",
    about: "A surface with a collar is drawn at exactly the size of a fit. Thickened as it is, it grows outwards: a \
            sleeve that slides over a shaft. Turned around first, the same surface grows inwards: a bush that slides \
            into a bore.",
    look_at: "Cut in half. Left the surface as drawn, red arrows on its front: its sleeve goes down onto the shaft, \
              collar on the shoulder. Right it is turned around: its bush goes up into the housing above it, collar \
              against the underside.",
    variants: &["the other side becomes the front"],
    settings: &[
        Setting::length("fit", "Diameter of the fit", 60.0, 44.0, 80.0),
        Setting::length("wall", "Thickness of the part", 5.0, 3.0, 8.0),
        Setting::length("collar", "Width of the collar", 14.0, 10.0, 22.0),
    ],
    build,
};

/// The length of the tube, how far the two sides stand from the middle, and the heights of the pieces.
const LONG: f64 = 55.0;
const APART: f64 = 80.0;
const PART_AT: f64 = 100.0;
const BUSH_AT: f64 = -15.0;
const SHEET_AT: f64 = 210.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let radius = values.number("fit")? / 2.0;
    let wall = values.number("wall")?;
    let outer = radius + wall + values.number("collar")?;

    stage.step(
        "Draw the surface",
        "Half a tube of the diameter of the fit with a flat collar, without any thickness. Cut open to look inside.",
    );
    // The profile in the plane of radius and height: down the tube, then out along the collar.
    let side = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or(Error::argument("no plane"))?;
    let profile = border([line(at(outer, 0.0), at(radius, 0.0))?, line(at(radius, 0.0), at(radius, LONG))?]);
    let round = Revolve {
        place: side,
        borders: &[profile],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
        start: 0.0,
        end: PI,
        solid: false,
    };
    let drawn = revolve(&mut stage.shapes, &round)?;

    stage.step("Turn one around", "A copy of the surface gets its other side as front. Nothing moves.");
    let turned = reverse(&drawn)?;

    stage.step(
        "Give both a thickness",
        "The wall grows towards the front: outwards from the surface as drawn, inwards from the turned one.",
    );
    let sleeve = thicken(&mut stage.shapes, &drawn, wall, false)?;
    let bush = thicken(&mut stage.shapes, &turned, wall, false)?;
    let size = |stage: &Stage, body: &Body| measure(&stage.shapes, body).map(|size| size.volume);
    let square = |r: f64| r * r;
    // Half a ring between two radii has the area PI / 2 times the difference of their squares.
    let half_ring = |low: f64, high: f64| PI / 2.0 * (square(high) - square(low));
    let grown_out = half_ring(radius, radius + wall) * LONG + half_ring(radius + wall, outer) * wall;
    let grown_in = half_ring(radius - wall, radius) * (LONG + wall) + half_ring(radius, outer) * wall;
    let made = size(stage, &sleeve)?;
    stage.proof("Volume of the sleeve, grown outwards", made, "mm³", grown_out);
    let made = size(stage, &bush)?;
    stage.proof("Volume of the bush, grown inwards", made, "mm³", grown_in);

    stage.step("Set them out", "Left the surface as drawn and its sleeve, right the turned surface and its bush.");
    // Angle around the axis and share of the length: at the two cut ends and a little way round, where one sees them.
    let places: Vec<Vec3> = [(5.0f64, 0.25), (5.0, 0.8), (40.0, 0.22), (175.0, 0.25), (175.0, 0.8), (160.0, 0.4)]
        .iter()
        .map(|(angle, up)| {
            let (sin, cos) = angle.to_radians().sin_cos();
            Vec3::new(radius * cos, radius * sin, LONG * up)
        })
        .collect();
    for (name, x, sheet) in [("as drawn", -APART, &drawn), ("turned around", APART, &turned)] {
        let shown = lifted(stage, sheet, x, SHEET_AT)?;
        stage.show(format!("Surface {name}"), Look::Yellow, shown.clone())?;
        let on: Vec<Vec3> = places.iter().map(|p| *p + Vec3::new(x, 0.0, SHEET_AT)).collect();
        let red = arrows(&mut stage.shapes, &shown, &on, 20.0, 2.4)?;
        stage.show(format!("Front {name}"), Look::Red, red)?;
    }
    let sleeve = lifted(stage, &sleeve, -APART, PART_AT)?;
    stage.show("Wear sleeve", Look::Copper, sleeve)?;
    let bush = lifted(stage, &bush, APART, BUSH_AT)?;
    stage.show("Bearing bush", Look::Brass, bush)?;

    stage.step(
        "What they fit",
        "The sleeve goes down onto a shaft until its collar rests on the shoulder. The bush goes up into a housing.",
    );
    let half = outer + 10.0;
    let shapes = &mut stage.shapes;
    let case = block(shapes, Vec3::new(-half, 0.0, -10.0), Vec3::new(half, half, LONG))?;
    let bore = rod(shapes, Vec3::Z * -20.0, Vec3::Z * (LONG + 10.0), radius)?;
    let case = cut(shapes, &case, &[&bore])?;
    let case = lifted(stage, &case, APART, PART_AT)?;
    stage.show("Housing, cut in half", Look::Steel, case)?;
    let foot = rod(&mut stage.shapes, Vec3::new(-APART, 0.0, -15.0), Vec3::new(-APART, 0.0, -3.0), radius + 8.0)?;
    let shaft = rod(&mut stage.shapes, Vec3::new(-APART, 0.0, -3.0), Vec3::new(-APART, 0.0, LONG + 12.0), radius)?;
    stage.show("Shaft collar", Look::Steel, foot)?;
    stage.show("Shaft", Look::Aluminium, shaft)
}

fn lifted(stage: &mut Stage, body: &Body, x: f64, z: f64) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: Vec3::new(x, 0.0, z), ..Matrix::IDENTITY })
}
