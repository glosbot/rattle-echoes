// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A dish for soap: an oval bowl whose floor goes over into its wall, in a block that is round all around.

use super::{round, same};
use crate::draw::{at, block, border, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut, measure, moved, turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "soap_dish",
    name: "Soap dish",
    about: "A dish that is easy to clean. Its bowl is an oval pocket with a flat floor and an upright wall; only the large \
            rounding between them makes it a bowl from which all water runs to the drain. The rim is an ellipse, too, and \
            the outer lower edge is rounder than the corners around which it runs.",
    look_at: "The cut one shows how far the ball of the floor reaches up the wall. Make its radius small, and the bowl \
              becomes a pocket with a dirty corner. Look at the outer corners from below: where the large rounding has no \
              more room, its two sides meet in a line.",
    variants: &[
        "ellipse, or edge between two round faces",
        "radius larger than that of the corner around which it runs",
        "circle: rim of a pin or hole",
        "chain of edges that go on into each other",
    ],
    settings: &[
        Setting::length("floor", "Radius between floor and wall of the bowl", 12.0, 2.0, 15.0),
        Setting::length("rim", "Radius of the rims", 2.0, 0.5, 2.5),
        Setting::length("below", "Radius of the outer lower edge", 15.0, 3.0, 18.0),
    ],
    build,
};

/// Half the length and depth of the dish, its height, and the radius of its corners.
const SIZE: Vec3 = Vec3::new(62.0, 44.0, 30.0);
const CORNER: f64 = 10.0;
/// Both radii of the bowl, the height of its floor, and the places of the drain holes along its middle.
const LONG: f64 = 54.0;
const SHORT: f64 = 36.0;
const FLOOR: f64 = 5.0;
const HOLES: [f64; 3] = [-14.0, 0.0, 14.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (floor, rim, below) = (values.number("floor")?, values.number("rim")?, values.number("below")?);

    stage.step(
        "Block",
        format!(
            "124 x 88 x 30 mm. The lower edge gets {below} mm around corners of {CORNER} mm, the upper one {rim} mm."
        ),
    );
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-SIZE.x, -SIZE.y), at(SIZE.x, SIZE.y), CORNER)?;
    let sharp = raise(shapes, &level(0.0), &[outline], SIZE.z)?;
    let whole = round(shapes, &sharp, &[(&|p| same(p.z, 0.0), below), (&|p| same(p.z, SIZE.z), rim)])?;
    stage.before("Block with sharp edges", sharp)?;

    stage.step("Oval pocket", "25 mm deep, with an upright wall and a flat floor, and three holes for the water.");
    let shapes = &mut stage.shapes;
    let oval = Curve::Ellipse { frame: Frame::WORLD, major: LONG, minor: SHORT };
    let oval = border([Segment { curve: oval, start: 0.0, end: TAU }]);
    let pocket = raise(shapes, &level(FLOOR), &[oval], SIZE.z - FLOOR)?;
    let holes = HOLES.map(|x| rod(shapes, at(x, 0.0) - Vec3::Z, at(x, 0.0) + Vec3::Z * 10.0, 3.0));
    let holes = holes.into_iter().collect::<Result<Vec<_>>>()?;
    let tools: Vec<&Body> = [&pocket].into_iter().chain(&holes).collect();
    let bare = cut(shapes, &whole, &tools)?;
    stage.before("Dish with a sharp bowl", bare.clone())?;

    stage.step(
        "Bowl",
        format!("A ball of {floor} mm rolls once around the floor, along an ellipse, and fills the corner."),
    );
    let on_floor = |p: Vec3| same(p.z, FLOOR) && p.x.hypot(p.y) > 20.0;
    let body = round(&mut stage.shapes, &bare, &[(&on_floor, floor)])?;
    let filled = measure(&stage.shapes, &body)?.volume - measure(&stage.shapes, &bare)?.volume;
    stage.note("Material that the ball leaves in the bowl", filled, "mm³");
    stage.note("Water that the bowl holds", PI * LONG * SHORT * (SIZE.z - FLOOR) - filled, "mm³");

    stage.step("Rims", format!("{rim} mm at the oval rim, 1 mm at the holes."));
    let oval = |p: Vec3| same(p.z, SIZE.z) && p.x.hypot(p.y) < LONG + 1.0 && p.y.abs() < SHORT + 1.0;
    let holes = |p: Vec3| same(p.z, FLOOR) && p.x.hypot(p.y) < 18.0;
    let body = round(&mut stage.shapes, &body, &[(&holes, 1.0)])?;
    let body = round(&mut stage.shapes, &body, &[(&oval, rim)])?;
    stage.show("Dish", Look::White, body.clone())?;

    stage.step("Cut open", "The front half of the same dish, turned around so that one looks into it.");
    let back = block(&mut stage.shapes, Vec3::new(-80.0, 0.0, -1.0), Vec3::new(80.0, 80.0, 60.0))?;
    let half = cut(&stage.shapes, &body, &[&back])?;
    let around = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, PI)?;
    let half = moved(&mut stage.shapes, &half, &Matrix { origin: Vec3::Y * -100.0, ..around })?;
    stage.show("Dish, cut open", Look::Blue, half)
}
