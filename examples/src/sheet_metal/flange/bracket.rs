// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bracket that holds a motor: an outline with round corners, an upright flange and two stiffening lips.

use crate::draw::{at, block, circle, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Extent, Flange, Relief, ReliefShape, Rule, Sheet};
use echoes_kernel::{Body, Frame, Result, Vec3, examine};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "bracket",
    name: "Motor bracket",
    about: "A bracket for a small motor, bent from one sheet. The base has round corners and slots for screws, the motor \
            hangs on an upright flange, and two low flanges stiffen the sides. None of the flanges takes a whole edge, so a \
            relief cut beside each bend keeps the sheet next to it flat.",
    look_at: "Look beside the ends of the bends: there are the relief cuts. Choose their shape and width, lean the side \
              flanges and move the height of the upright flange. The flat pattern lies beside the bracket.",
    variants: &["flat sheet from an outline", "at an edge, with angle, height, relief and corner"],
    settings: &[
        Setting::choice("relief", "Form of the relief cuts", &["round", "straight", "pointed", "tear"]),
        Setting::length("relief_width", "Width of the relief cuts", 5.0, 3.0, 7.0),
        Setting::angle("side", "Angle of the side flanges", 90.0, 45.0, 120.0),
        Setting::length("height", "Height of the upright flange", 62.0, 56.0, 75.0),
        Setting::length("thickness", "Thickness of the sheet", 2.5, 1.5, 3.0),
    ],
    build,
};

/// The base.
const L: f64 = 96.0;
const W: f64 = 76.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (t, width) = (values.number("thickness")?, values.number("relief_width")?);
    let (height, side) = (values.number("height")?, values.angle("side")?);
    let shape = match values.choice("relief")? {
        "straight" => ReliefShape::Straight,
        "pointed" => ReliefShape::Pointed,
        "tear" => ReliefShape::Tear,
        _ => ReliefShape::Round,
    };
    let relief = Relief { shape, width, depth: width };
    let rule = Rule { relief, ..Rule::new(t) };

    stage.step("Outline", "A base of 96 x 76 mm with corners of 10 mm radius and two long slots for the screws.");
    let mut outline = vec![rounded_rectangle(at(0.0, 0.0), at(L, W), 10.0)?];
    for x in [20.0, 70.0] {
        let mut slot = rounded_rectangle(at(x, 14.0), at(x + 6.0, 36.0), 2.9)?;
        slot.reverse();
        slot.iter_mut().for_each(|(_, piece)| *piece = piece.reversed());
        outline.push(slot);
    }
    let flat = Sheet::flat(&rule, &Frame::WORLD, &outline)?;

    stage.step(
        "Upright flange",
        "A flange of 70 mm width at the back edge, a quarter turn up, with a relief at each end.",
    );
    // The straight part of the back edge is 76 mm long
    let upright = Flange { extent: Extent::Middle(62.0), ..Flange::new(height) };
    let edge = flat.edge_near(Vec3::new(L / 2.0, W, t / 2.0))?;
    let mut sheet = flat.flange(&edge, &upright)?;

    stage.step("Side flanges", "Two low flanges along the sides, each shorter than its edge.");
    let lip = Flange { angle: side, extent: Extent::Offsets(14.0, 8.0), ..Flange::new(14.0) };
    for x in [0.0, L] {
        let edge = sheet.edge_near(Vec3::new(x, 34.0, t / 2.0))?;
        let extent = if x == 0.0 { Extent::Offsets(14.0, 8.0) } else { Extent::Offsets(8.0, 14.0) };
        sheet = sheet.flange(&edge, &Flange { extent, ..lip })?;
    }
    let lips = sheet.clone();

    stage.step("Motor holes", "A hole for the hub of the motor and four for its screws, in the upright flange.");
    let axis = height - 26.0;
    let mut holes = Vec::new();
    let mut place = |x: f64, z: f64, radius: f64| -> Result<()> {
        // The underside of the sheet is the outer face of the flange, at the back of the base
        let p = sheet.flat_point(Vec3::new(x, W, z))?.0;
        holes.push(round_hole(at(p.x, p.y), radius));
        Ok(())
    };
    place(L / 2.0, axis, 11.5)?;
    for (dx, dz) in [(-15.5, -15.5), (15.5, -15.5), (15.5, 15.5), (-15.5, 15.5)] {
        place(L / 2.0 + dx, axis + dz, 1.8)?;
    }
    sheet = sheet.cut(&holes)?;
    let body = sheet.body(&mut stage.shapes)?;
    stage.show("Bracket", Look::Steel, body)?;

    // Without the holes: the folded bracket is its flat pattern and what the three bends stretch
    let folded = lips.body(&mut stage.shapes)?;
    let pattern = lips.flat_body(&mut stage.shapes)?;
    let side_length = W - 20.0 - 22.0;
    let bends = 62.0 * FRAC_PI_2 + 2.0 * side_length * side;
    let expected = volume(stage, &pattern)? + bends * t * t * (0.5 - 0.44);
    stage.proof("Volume before the motor holes", volume(stage, &folded)?, "mm³", expected);

    stage.step("Flat pattern", "The flat sheet with its reliefs, beside the bracket.");
    let pattern = sheet.flat_body(&mut stage.shapes)?;
    let aside = echoes_kernel::Matrix { origin: Vec3::X * (L + 40.0), ..echoes_kernel::Matrix::IDENTITY };
    let pattern = echoes_kernel::moved(&mut stage.shapes, &pattern, &aside)?;
    stage.show("Flat pattern", Look::Grey, pattern)?;

    stage.step("Motor", "A small motor behind the upright flange, its shaft and pulley in front of it.");
    motor(stage, axis, t)
}

fn motor(stage: &mut Stage, axis: f64, t: f64) -> Result<()> {
    let middle = |y: f64| Vec3::new(L / 2.0, y, axis);
    let body = block(
        &mut stage.shapes,
        Vec3::new(L / 2.0 - 21.0, W, axis - 21.0),
        Vec3::new(L / 2.0 + 21.0, W + 38.0, axis + 21.0),
    )?;
    stage.show("Motor", Look::Black, body)?;
    let shaft = rod(&mut stage.shapes, middle(W), middle(W - t - 24.0), 2.5)?;
    stage.show("Shaft", Look::Aluminium, shaft)?;
    let mut pulley = vec![circle(at(0.0, 0.0), 9.0)];
    pulley.push(round_hole(at(0.0, 0.0), 2.5));
    let front = Frame { origin: middle(W - t - 10.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let pulley = crate::draw::raise(&mut stage.shapes, &front, &pulley, 10.0)?;
    stage.show("Pulley", Look::Brass, pulley)?;
    let mut heads = Vec::new();
    for (dx, dz) in [(-15.5, -15.5), (15.5, -15.5), (15.5, 15.5), (-15.5, 15.5)] {
        let head = Vec3::new(L / 2.0 + dx, W - t, axis + dz);
        heads.push(rod(&mut stage.shapes, head, head - Vec3::Y * 2.5, 3.2)?);
    }
    let heads = together(&heads)?;
    stage.show("Motor screws", Look::Aluminium, heads)
}

fn volume(stage: &Stage, body: &Body) -> Result<f64> {
    Ok(examine(&stage.shapes, body)?.1?.volume)
}
