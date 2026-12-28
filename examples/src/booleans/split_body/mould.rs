// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A casting mould for a chess pawn: a block with the hollow of the pawn in it, divided by a parting surface.

use crate::draw::{arc, at, block, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3, cut, join, measure, moved,
    solid::{End, Extrude, cone, extrude, sphere},
    split::{Knife, split},
    turn,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "mould",
    name: "Casting mould for a pawn",
    about: "Two halves of a mould that close around a chess pawn. The parting surface is flat around the hollow and \
            steps up at both ends, so that the halves find their place. It can reach through the block, or \
            end inside it: then it goes on in its own shape.",
    look_at: "In front lies the pawn that comes out, behind it the lower half, and at the back the upper half turned over. \
              Switch on both parting surfaces: the narrow one ends inside the block, the wide one reaches through.",
    variants: &["by a surface that reaches through", "by a surface that ends inside and is made longer"],
    settings: &[
        Setting::length("width", "Width of the narrow parting surface", 40.0, 30.0, 55.0),
        Setting::length("step", "Height of the steps", 10.0, 4.0, 14.0),
        Setting::length("head", "Radius of the pawn's head", 12.0, 9.0, 14.0),
    ],
    build,
};

/// Half the block along x and y, its height, and the height of the flat part of the parting.
const HALF: Vec3 = Vec3::new(70.0, 30.0, 52.0);
const MIDDLE: f64 = 26.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, step, head) = (values.number("width")?, values.number("step")?, values.number("head")?);

    stage.step("Pawn", "A foot, a waisted body, a collar and a head, joined: what the mould has to make.");
    let axis = Vec3::Z * MIDDLE;
    let foot = rod(&mut stage.shapes, axis - Vec3::X * 45.0, axis - Vec3::X * 36.0, 18.0)?;
    let end = |x: f64, radius: f64| End { centre: axis + Vec3::X * x, radius };
    let neck = cone(&mut stage.shapes, end(-36.0, 14.0), end(12.0, 7.0))?;
    let collar = rod(&mut stage.shapes, axis + Vec3::X * 12.0, axis + Vec3::X * 17.0, 12.0)?;
    let ball = sphere(&mut stage.shapes, axis + Vec3::X * (15.0 + head), head)?;
    let pawn = join(&stage.shapes, &[&foot, &neck, &collar, &ball])?;

    stage.step("Block", "A block of 140 x 60 x 52 mm with the pawn cut out of its middle.");
    let whole = block(&mut stage.shapes, -Vec3::new(HALF.x, HALF.y, 0.0), HALF)?;
    let hollow = cut(&stage.shapes, &whole, &[&pawn])?;
    stage.before("Block with the hollow", hollow.clone())?;

    stage.step(
        "Parting surface",
        format!("A surface {width} mm wide, flat at the middle and {step} mm higher at both ends."),
    );
    let sheet = parting(stage, width, step)?;
    stage.tool("Parting surface", sheet.clone())?;

    stage.step(
        "Two halves",
        "The block is divided along the surface, which is made longer to the sides if it ends inside.",
    );
    let halves = split(&mut stage.shapes, &hollow, Knife::Body { body: &sheet, extend: true })?;
    stage.proof("Number of halves", halves.len() as f64, "", 2.0);
    let [mut lower, mut upper] = <[Body; 2]>::try_from(halves).map_err(|_| Error::broken("not two halves"))?;
    if measure(&stage.shapes, &lower)?.centre.z > measure(&stage.shapes, &upper)?.centre.z {
        std::mem::swap(&mut lower, &mut upper);
    }
    let sum = measure(&stage.shapes, &lower)?.volume + measure(&stage.shapes, &upper)?.volume;
    stage.proof("Volume of both halves", sum, "mm³", measure(&stage.shapes, &hollow)?.volume);

    stage.step(
        "The same with a wide surface",
        "A surface wider than the block reaches through and gives the same halves.",
    );
    let wide = parting(stage, 2.0 * HALF.y + 16.0, step)?;
    let through = split(&mut stage.shapes, &hollow, Knife::Body { body: &wide, extend: false })?;
    stage.tool("Wide parting surface", wide)?;
    let mut bottom = f64::INFINITY;
    let mut volume = 0.0;
    for half in &through {
        let size = measure(&stage.shapes, half)?;
        if size.centre.z < bottom {
            bottom = size.centre.z;
            volume = size.volume;
        }
    }
    stage.proof("Volume of the lower half", measure(&stage.shapes, &lower)?.volume, "mm³", volume);

    stage.step("Open the mould", "The upper half is turned over and laid behind, the cast pawn is set beside.");
    let lower = shifted(stage, &lower, Vec3::new(0.0, -40.0, 0.0))?;
    stage.show("Lower half", Look::Steel, lower)?;
    let over = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, PI)?;
    let turned = moved(&mut stage.shapes, &upper, &Matrix { origin: Vec3::new(0.0, 40.0, HALF.z), ..over })?;
    stage.show("Upper half, turned over", Look::Aluminium, turned)?;
    let cast = shifted(stage, &pawn, Vec3::new(85.0, -105.0, 18.0 - MIDDLE))?;
    stage.show("Cast pawn", Look::Brass, cast)
}

/// The parting surface: an outline in the x-z plane, pushed along y to both sides.
fn parting(stage: &mut Stage, width: f64, step: f64) -> Result<Body> {
    let (flat, up, far) = (48.0, 62.0, HALF.x + 8.0);
    let high = MIDDLE + step;
    // Each step is an S of two arcs of one radius, which leaves and arrives without a kink.
    let run = up - flat;
    let radius = (run * run + step * step) / (4.0 * step);
    let angle = 2.0 * step.atan2(run);
    let (top, down) = (FRAC_PI_2, 3.0 * FRAC_PI_2);
    let outline = border([
        line(at(-far, high), at(-up, high))?,
        arc(at(-up, high - radius), radius, top, top - angle),
        arc(at(-flat, MIDDLE + radius), radius, down - angle, down),
        line(at(-flat, MIDDLE), at(flat, MIDDLE))?,
        arc(at(flat, MIDDLE + radius), radius, down, down + angle),
        arc(at(up, high - radius), radius, top + angle, top),
        line(at(up, high), at(far, high))?,
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let borders = [outline];
    let half = width / 2.0;
    let sheet = Extrude { place, borders: &borders, start: -half, end: half, taper: [0.0; 2], solid: false };
    extrude(&mut stage.shapes, &sheet)
}

fn shifted(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
