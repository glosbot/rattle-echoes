// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval tin of pastilles: tin, lid and every pastille are elliptical cylinders.

use crate::draw::{border, level, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, measure,
    solid::{Extrude, extrude},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "oval_tin",
    name: "Oval tin of pastilles",
    about: "A small oval tin with a lid that slides over its rim. The tin is an elliptical cylinder with a smaller one \
            taken out, and so is the lid. The pastilles inside are flat elliptical cylinders too.",
    look_at: "Lift the lid to see the pastilles. Make the tin longer or wider and more or fewer of them fit.",
    variants: &["elliptical cylinder"],
    settings: &[
        Setting::length("long", "Length of the tin", 130.0, 100.0, 170.0),
        Setting::length("wide", "Width of the tin", 84.0, 64.0, 100.0),
        Setting::length("deep", "Height of the tin", 30.0, 22.0, 45.0),
        Setting::length("lift", "How high the lid is lifted", 62.0, 0.0, 80.0),
    ],
    build,
};

/// The thickness of the sheet, and the room between tin and lid.
const SHEET: f64 = 1.6;
const PLAY: f64 = 0.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (a, b) = (values.number("long")? / 2.0, values.number("wide")? / 2.0);
    let (deep, lift) = (values.number("deep")?, values.number("lift")?);
    let middle = Vec3::ZERO;

    stage.step(
        "Tin",
        format!("An ellipse of {} x {} mm, {deep} mm high, hollowed with a smaller one.", 2.0 * a, 2.0 * b),
    );
    let whole = oval(&mut stage.shapes, middle, [a, b], 0.0, deep)?;
    let volume = measure(&stage.shapes, &whole)?.volume;
    stage.proof("Volume of the full oval", volume, "mm³", PI * a * b * deep);
    stage.before("Tin before it is hollowed", whole.clone())?;
    let hollow = oval(&mut stage.shapes, middle, [a - SHEET, b - SHEET], SHEET, deep + 1.0)?;
    stage.tool("Oval that hollows the tin", hollow.clone())?;
    let tin = cut(&stage.shapes, &whole, &[&hollow])?;
    let volume = measure(&stage.shapes, &tin)?.volume;
    let room = PI * (a - SHEET) * (b - SHEET) * (deep - SHEET);
    stage.proof("Sheet metal in the tin", volume, "mm³", PI * a * b * deep - room);
    stage.show("Tin", Look::Blue, tin)?;

    stage.step("Lid", "A slightly larger oval, open at the bottom, that reaches 8 mm down over the tin.");
    let (inner, outer) = ([a + PLAY, b + PLAY], [a + PLAY + SHEET, b + PLAY + SHEET]);
    let top = deep + SHEET + lift;
    let cap = oval(&mut stage.shapes, middle, outer, deep - 8.0 + lift, top)?;
    let under = oval(&mut stage.shapes, middle, inner, deep - 9.0 + lift, deep + lift)?;
    let lid = cut(&stage.shapes, &cap, &[&under])?;
    stage.show("Lid", Look::Blue, lid)?;

    stage.step("Decoration", "A thin oval band on the lid and an oval medallion in the middle.");
    let band = oval(&mut stage.shapes, middle, [0.84 * a, 0.8 * b], top, top + 1.0)?;
    let open = oval(&mut stage.shapes, middle, [0.84 * a - 4.0, 0.8 * b - 4.0], top - 1.0, top + 2.0)?;
    let band = cut(&stage.shapes, &band, &[&open])?;
    stage.show("Oval band", Look::Brass, band)?;
    let medal = oval(&mut stage.shapes, middle, [0.4 * a, 0.36 * b], top, top + 2.0)?;
    stage.show("Medallion", Look::Brass, medal)?;

    stage.step("Pastilles", "Flat ovals of 17 x 12 mm, in rows that leave a little room between them.");
    let room = [a - SHEET - 10.0, b - SHEET - 7.5];
    let mut kinds = [Vec::new(), Vec::new()];
    for row in -6..=6 {
        for column in -6..=6 {
            let shift = if row % 2 == 0 { 0.0 } else { 9.5 };
            let at = Vec3::new(19.0 * f64::from(column) + shift, 13.5 * f64::from(row), 0.0);
            if (at.x / room[0]).powi(2) + (at.y / room[1]).powi(2) <= 1.0 {
                let one = oval(&mut stage.shapes, at, [8.5, 6.0], SHEET, SHEET + 8.0)?;
                kinds[usize::from((row + column + 12) % 3 == 0)].push(one);
            }
        }
    }
    let [white, green] = kinds;
    stage.note("Pastilles", (white.len() + green.len()) as f64, "");
    stage.show("White pastilles", Look::White, together(&white)?)?;
    stage.show("Green pastilles", Look::Green, together(&green)?)
}

/// An elliptical cylinder that stands upright: its ellipse around a point, pushed up from one height to another.
fn oval(shapes: &mut Shapes, at: Vec3, [major, minor]: [f64; 2], from: f64, to: f64) -> Result<Body> {
    let frame = Frame { origin: at, ..Frame::WORLD };
    let edge = Segment { curve: Curve::Ellipse { frame, major, minor }, start: 0.0, end: TAU };
    let borders = [border([edge])];
    let step = Extrude { place: level(0.0), borders: &borders, start: from, end: to, taper: [0.0; 2], solid: true };
    extrude(shapes, &step)
}
