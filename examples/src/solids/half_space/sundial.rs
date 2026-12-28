// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A garden sundial whose slanted face is one cut with a plane through a round column.

use crate::draw::{circle, level, raise, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, join, measure, moved,
    solid::{End, cone, cuboid, sphere},
    split::{Knife, split},
    surface::sew,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "sundial",
    name: "Garden sundial",
    about: "A sundial that lies parallel to the equator. A round stone column is cut with one plane, at the slant that \
            the place on earth asks for. The cut face carries the hour lines, and the rod stands square on it.",
    look_at: "The piece that was cut away stands to the right, turned over, with the same oval face. Move the latitude and \
              watch the knife take a steeper or a flatter cut.",
    variants: &["as a knife that divides a body"],
    settings: &[
        Setting::angle("latitude", "Latitude of the place", 50.0, 30.0, 65.0),
        Setting::length("radius", "Radius of the column", 80.0, 60.0, 100.0),
        Setting::length("height", "Height of the middle of the face", 170.0, 130.0, 240.0),
        Setting::length("rod", "Length of the rod", 90.0, 50.0, 130.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let latitude = values.number("latitude")?;
    let (radius, height) = (values.number("radius")?, values.number("height")?);
    let rod = values.number("rod")?;
    // A dial parallel to the equator leans by 90 degrees less the latitude.
    let tilt = (90.0 - latitude).to_radians();
    let normal = Vec3::new(0.0, -tilt.sin(), tilt.cos());
    let middle = Vec3::new(0.0, 0.0, height);
    let face = Frame::new(middle, normal, Vec3::X).ok_or_else(|| Error::argument("no face"))?;
    // Tall enough that the whole oval of the cut stays below the flat top.
    let top = height + radius * tilt.tan() + 25.0;

    stage.step("Plinth", "Two round stone steps.");
    let low = raise(&mut stage.shapes, &level(-30.0), &[circle(Vec3::ZERO, radius + 45.0)], 15.0)?;
    let high = raise(&mut stage.shapes, &level(-15.0), &[circle(Vec3::ZERO, radius + 20.0)], 15.0)?;
    let plinth = join(&stage.shapes, &[&low, &high])?;
    stage.show("Plinth", Look::Grey, plinth)?;

    stage.step("Column", format!("A round column of {radius} mm radius, {top:.0} mm high, with a flat top."));
    let blank = raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::ZERO, radius)], top)?;
    stage.before("Column before the cut", blank.clone())?;

    stage.step(
        "Cut",
        format!(
            "A plane that leans by {:.0} degrees goes through the column at {height} mm height and divides it in two.",
            90.0 - latitude
        ),
    );
    let parts = split(&mut stage.shapes, &blank, Knife::Plane(&face))?;
    let [column, cut_off] = <[Body; 2]>::try_from(parts).map_err(|_| Error::broken("the column is not in two"))?;
    let reach = radius + 25.0;
    let knife = sheet(&mut stage.shapes, &face, reach, reach / tilt.cos())?;
    stage.tool("Knife plane", knife)?;
    // A plane through the middle of the axis takes as much from the one side as it leaves on the other.
    let volume = measure(&stage.shapes, &column)?.volume;
    stage.proof("Stone left in the column", volume, "mm³", PI * radius * radius * height);
    let rest = measure(&stage.shapes, &cut_off)?.volume;
    stage.proof("Stone cut away", rest, "mm³", PI * radius * radius * (top - height));
    stage.show("Column", Look::White, column)?;

    // Turned over: what was on top now stands on the ground, and the cut face looks up like that of the dial.
    let beside = Matrix {
        y: -Vec3::Y,
        z: -Vec3::Z,
        origin: Vec3::new(2.0 * radius + 75.0, 0.0, top - 30.0),
        ..Matrix::IDENTITY
    };
    let cut_off = moved(&mut stage.shapes, &cut_off, &beside)?;
    stage.show("Piece cut away", Look::Grey, cut_off)?;

    stage.step(
        "Hour lines",
        "Thirteen lines at every 15 degrees, one for each hour from six to six. Noon is the longest.",
    );
    let mut lines = Vec::new();
    for hour in 0..13 {
        let angle = PI * (1.0 + f64::from(hour) / 12.0);
        let along = face.vector(Vec3::new(angle.cos(), angle.sin(), 0.0));
        let inner = if hour == 6 {
            0.32
        } else if hour % 3 == 0 {
            0.5
        } else {
            0.62
        };
        let (from, to) = (inner * radius, 0.9 * radius);
        let place = Frame::new(middle + along * ((from + to) / 2.0) + normal, normal, along);
        let place = place.ok_or_else(|| Error::argument("no hour line"))?;
        let width = if hour == 6 { 5.0 } else { 2.5 };
        lines.push(cuboid(&mut stage.shapes, &place, Vec3::new(to - from, width, 2.0))?);
    }
    stage.show("Hour lines", Look::Black, together(&lines)?)?;

    stage.step("Rod", "It stands square on the face, so it points at the pole of the sky. Its shadow tells the hour.");
    let tip = middle + normal * rod;
    let shaft = cone(&mut stage.shapes, End { centre: middle, radius: 4.0 }, End { centre: tip, radius: 2.5 })?;
    let ball = sphere(&mut stage.shapes, tip, 9.0)?;
    let gnomon = join(&stage.shapes, &[&shaft, &ball])?;
    stage.show("Rod", Look::Brass, gnomon)
}

/// The knife as a flat sheet that one can see: half as wide as `x`, and as deep as `y`.
fn sheet(shapes: &mut Shapes, face: &Frame, x: f64, y: f64) -> Result<Body> {
    let corner = |a: f64, b: f64| face.point(Vec3::new(a * x, b * y, 0.0));
    sew(shapes, &[vec![vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)]]])
}
