// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A transition from a square duct to a round pipe: the wall is the hull of a square plate and a disc, less a smaller
//! such hull.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut, join, moved,
    solid::{Hulled, hull},
};

pub(super) const EXAMPLE: Example = Example {
    key: "duct",
    name: "Square to round duct transition",
    about: "A sheet of air duct that changes its cross section. Outside it is the convex hull of a square plate and a \
            disc above it: four flat triangles and four slanted round cones that pass into them without a kink. The \
            inside is the same, a wall's thickness smaller, and both flanges have their screw holes.",
    look_at: "The cut-open copy beside it shows the even wall. Change the pipe's radius, the height and the wall.",
    variants: &[
        "of points and of flat-faced bodies, exact",
        "of round bodies (balls, cylinders), with exact round faces",
    ],
    settings: &[
        Setting::length("side", "Side of the square duct", 90.0, 70.0, 120.0),
        Setting::length("pipe", "Radius of the round pipe", 25.0, 18.0, 32.0),
        Setting::length("height", "Height of the transition", 70.0, 45.0, 100.0),
        Setting::length("wall", "Thickness of the wall", 2.5, 1.5, 4.0),
    ],
    build,
};

/// Height of the two flanges and of the straight neck under the round one.
const FLANGE: f64 = 4.0;
const NECK: f64 = 10.0;

fn square(shapes: &mut Shapes, side: f64, from: f64, to: f64) -> Result<Body> {
    let half = side / 2.0;
    block(shapes, Vec3::new(-half, -half, from), Vec3::new(half, half, to))
}

fn disc(shapes: &mut Shapes, radius: f64, from: f64, to: f64) -> Result<Body> {
    rod(shapes, Vec3::Z * from, Vec3::Z * to, radius)
}

fn holes(shapes: &mut Shapes, plate: &Body, places: &[Vec3], radius: f64) -> Result<Body> {
    let mut tools = Vec::new();
    for at in places {
        tools.push(rod(shapes, *at - Vec3::Z * (2.0 * FLANGE), *at + Vec3::Z * (2.0 * FLANGE), radius)?);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    cut(shapes, plate, &tools)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, pipe) = (values.number("side")?, values.number("pipe")?);
    let (height, wall) = (values.number("height")?, values.number("wall")?);

    stage.step("Outer hull", "A square plate at the bottom and the disc of the pipe's neck at the top.");
    let plate = square(&mut stage.shapes, side, 0.0, FLANGE)?;
    let neck = disc(&mut stage.shapes, pipe, height - NECK, height)?;
    stage.tool("Square plate", plate.clone())?;
    stage.tool("Disc", neck.clone())?;
    let outer = hull(&mut stage.shapes, &[Hulled::Body(&plate), Hulled::Body(&neck)])?;
    stage.before("Outer hull", outer.clone())?;

    stage.step("Hollow", "The same hull a wall smaller, a little longer at both ends, is taken out.");
    let plate = square(&mut stage.shapes, side - 2.0 * wall, -0.5, FLANGE)?;
    let neck = disc(&mut stage.shapes, pipe - wall, height - NECK, height + 0.5)?;
    let inner = hull(&mut stage.shapes, &[Hulled::Body(&plate), Hulled::Body(&neck)])?;
    let shell = cut(&stage.shapes, &outer, &[&inner])?;

    stage.step("Flanges", "A square flange below with eight screw holes, a round one above with six.");
    let below = square(&mut stage.shapes, side + 20.0, 0.0, FLANGE)?;
    let opening = square(&mut stage.shapes, side - 2.0 * wall, -1.0, FLANGE + 1.0)?;
    let below = cut(&stage.shapes, &below, &[&opening])?;
    let reach = side / 2.0 + 5.0;
    let mut places = Vec::new();
    for x in [-reach, 0.0, reach] {
        for y in [-reach, 0.0, reach] {
            if x != 0.0 || y != 0.0 {
                places.push(Vec3::new(x, y, 0.0));
            }
        }
    }
    let below = holes(&mut stage.shapes, &below, &places, 2.5)?;
    let above = disc(&mut stage.shapes, pipe + 10.0, height - FLANGE, height)?;
    let opening = disc(&mut stage.shapes, pipe - wall, height - FLANGE - 1.0, height + 1.0)?;
    let above = cut(&stage.shapes, &above, &[&opening])?;
    let round: Vec<Vec3> = (0..6)
        .map(|i| {
            let a = f64::from(i) * std::f64::consts::TAU / 6.0;
            Vec3::new(a.cos(), a.sin(), 0.0) * (pipe + 5.5) + Vec3::Z * height
        })
        .collect();
    let above = holes(&mut stage.shapes, &above, &round, 2.0)?;
    let body = join(&stage.shapes, &[&shell, &below, &above])?;
    stage.show("Transition", Look::Aluminium, body.clone())?;

    stage.step("Cut open", "Half of it, moved aside: the wall is even all the way up.");
    let front = block(&mut stage.shapes, Vec3::new(-200.0, -200.0, -1.0), Vec3::new(200.0, 0.0, 200.0))?;
    let half = cut(&stage.shapes, &body, &[&front])?;
    let aside = Matrix { origin: Vec3::X * (side + 45.0), ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Transition, cut open", Look::Blue, half)
}
