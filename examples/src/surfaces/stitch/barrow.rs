// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wheelbarrow: five flat sheets sewn to one open tray, which is then given its thickness.

use super::sheets::{plate, shifted};
use crate::draw::{rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Result, Vec3, join, measure, moved, solid::torus, surface::stitch, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "barrow",
    name: "Wheelbarrow tray sewn from five sheets",
    about: "The tray of a wheelbarrow is cut from flat sheet: a floor, two sides, a nose and a back. Sewing makes one \
            surface body of them, open at the top. Its free border is where the rim tube goes.",
    look_at: "Left the five sheets as they are cut, lying flat, right the finished barrow. The red tube lies on the only borders \
              that found no partner. Make the walls flare more: the sheets change and still fit.",
    variants: &["to an open surface body"],
    settings: &[
        Setting::length("length", "Length of the floor", 260.0, 220.0, 320.0),
        Setting::length("flare", "How far the walls lean out", 60.0, 25.0, 85.0),
        Setting::length("height", "Height of the tray", 120.0, 80.0, 150.0),
    ],
    build,
};

/// Half the width of the floor, the height at which it lies, and the radius of the rim tube.
const HALF: f64 = 80.0;
const FLOOR: f64 = 150.0;
const TUBE: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let length = values.number("length")?;
    let flare = values.number("flare")?;
    let height = values.number("height")?;
    let wide = HALF + flare;
    // The nose leans out more than the back.
    let (nose, back) = (flare * 1.3, flare * 0.6);

    stage.step("Cut five sheets", "A floor and four walls, each a flat sheet on its own.");
    let low = |x: f64, y: f64| Vec3::new(x, y, FLOOR);
    let high = |x: f64, y: f64| Vec3::new(x, y, FLOOR + height);
    let shapes = &mut stage.shapes;
    let floor = plate(shapes, &[low(0.0, -HALF), low(0.0, HALF), low(length, HALF), low(length, -HALF)])?;
    let left = plate(shapes, &[low(0.0, -HALF), low(length, -HALF), high(length + nose, -wide), high(-back, -wide)])?;
    let right = plate(shapes, &[low(length, HALF), low(0.0, HALF), high(-back, wide), high(length + nose, wide)])?;
    let front =
        plate(shapes, &[low(length, -HALF), low(length, HALF), high(length + nose, wide), high(length + nose, -wide)])?;
    let rear = plate(shapes, &[low(0.0, HALF), low(0.0, -HALF), high(-back, -wide), high(-back, wide)])?;
    let sheets = [floor, left, right, front, rear];

    // Each wall turns about its lower edge until it lies flat beside the floor: the shapes that are cut.
    let flat = |lean: f64| height.atan2(lean);
    let apart = [
        ("Floor sheet", None, Vec3::ZERO, Look::Green),
        ("Left side sheet", Some((low(0.0, -HALF), Vec3::X, flat(flare))), Vec3::new(0.0, -25.0, 0.0), Look::Blue),
        ("Right side sheet", Some((low(0.0, HALF), Vec3::X, -flat(flare))), Vec3::new(0.0, 25.0, 0.0), Look::Blue),
        ("Nose sheet", Some((low(length, 0.0), Vec3::Y, flat(nose))), Vec3::new(25.0, 0.0, 0.0), Look::Yellow),
        ("Back sheet", Some((low(0.0, 0.0), Vec3::Y, -flat(back))), Vec3::new(-25.0, 0.0, 0.0), Look::Yellow),
    ];
    let beside = Vec3::new(-(length + 2.0 * (flare + height) + 120.0), 0.0, -FLOOR);
    for (sheet, (name, hinge, by, look)) in sheets.iter().zip(apart) {
        let lying = match hinge {
            Some((origin, direction, angle)) => {
                let matrix = turn(&Axis { origin, direction }, angle)?;
                moved(&mut stage.shapes, sheet, &matrix)?
            }
            None => sheet.clone(),
        };
        let loose = shifted(&mut stage.shapes, &lying, beside + by)?;
        stage.show(name, look, loose)?;
    }

    stage
        .step("Sew", "The eight seams become common edges. The four borders at the top have no partner and stay free.");
    let all: Vec<&Body> = sheets.iter().collect();
    let made = stitch(&mut stage.shapes, &all, 0.01, true)?;
    let skin = made.bodies[0].clone();
    stage.note("Bodies after sewing", made.bodies.len() as f64, "");
    let slant = |lean: f64| lean.hypot(height);
    let sides = 2.0 * (length + (length + nose + back)) / 2.0 * slant(flare);
    let ends = (HALF + wide) * (slant(nose) + slant(back));
    let area = 2.0 * HALF * length + sides + ends;
    stage.proof("Area of the sewn skin", measure(&stage.shapes, &skin)?.area, "mm²", area);
    let rim: f64 = made.free.iter().map(|side| side.length()).sum();
    stage.proof("Length of the free border", rim, "mm", 2.0 * (length + nose + back) + 4.0 * wide);

    stage.step("One skin", "The sewn body is the tray: one surface, open at the top, with all its seams closed.");
    stage.show("Tray", Look::Green, skin)?;
    let tube = wires(&mut stage.shapes, &made.free, 2.0 * TUBE)?;
    stage.show("Rim tube on the free border", Look::Red, tube)?;

    stage.step("Carry it", "Two handle tubes, two legs, a wheel and the blocks that the tray rests on.");
    running_gear(stage, length)
}

fn running_gear(stage: &mut Stage, length: f64) -> Result<()> {
    const AXLE: f64 = 62.0;
    let shapes = &mut stage.shapes;
    let front = length + 50.0;
    // The height of a handle tube at x: it rises from the axle to the grips.
    let rise = |x: f64| AXLE + (front - x) * 110.0 / (front + 190.0);
    let on = |x: f64, side: f64| Vec3::new(x, side * (40.0 + (front - x) * 0.16), rise(x));
    let (mut frame, mut grips, mut rests) = (Vec::new(), Vec::new(), Vec::new());
    for side in [-1.0, 1.0] {
        frame.push(rod(shapes, on(front, side), on(-130.0, side), 9.0)?);
        grips.push(rod(shapes, on(-130.0, side), on(-190.0, side), 13.0)?);
        let foot = Vec3::new(-10.0, side * 90.0, 0.0);
        frame.push(rod(shapes, on(30.0, side), foot, 8.0)?);
        for x in [45.0, length - 45.0] {
            let under = Vec3::new(x, on(x, side).y, FLOOR - 2.0);
            rests.push(rod(shapes, on(x, side), under, 7.0)?);
        }
    }
    let axis = Axis { origin: Vec3::new(front, 0.0, AXLE), direction: Vec3::Y };
    let tyre = torus(shapes, &axis, 46.0, 16.0)?;
    let hub = rod(shapes, Vec3::new(front, -10.0, AXLE), Vec3::new(front, 10.0, AXLE), 34.0)?;
    let axle = rod(shapes, Vec3::new(front, -52.0, AXLE), Vec3::new(front, 52.0, AXLE), 6.0)?;
    let wheel = join(shapes, &[&hub, &axle])?;
    stage.show("Frame", Look::Steel, together(&frame)?)?;
    stage.show("Rests", Look::Steel, together(&rests)?)?;
    stage.show("Grips", Look::Black, together(&grips)?)?;
    stage.show("Tyre", Look::Black, tyre)?;
    stage.show("Wheel", Look::Yellow, wheel)
}
