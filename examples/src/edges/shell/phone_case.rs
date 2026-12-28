// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A protective case made from the phone itself: shelled outwards, so that it fits exactly.

use super::{chosen, faces};
use crate::draw::{at, block, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut,
    edge::{Bevel, BevelSize, chamfer},
    face::{OwnWall, Shell, shell},
    intersect, join, measure, moved, topology, turn,
};
use std::f64::consts::{PI, SQRT_2};

pub(super) const EXAMPLE: Example = Example {
    key: "phone_case",
    name: "Phone case",
    about: "A case that fits a phone to the hair is the phone's own shape, shelled outwards. The screen and the lenses \
            are taken away as openings, and the back gets a thicker wall than the sides, for a fall.",
    look_at: "The phone floats above its case. Beside it the case lies turned over: the collar around the lenses is \
              part of the same shell. In the slice in front, compare the thickness of the back with that of the sides.",
    variants: &[
        "flat faces, one or more openings",
        "round faces: cylinder, cone, ball, ring",
        "inwards, outwards, both",
        "a different thickness for single faces",
    ],
    settings: &[
        Setting::length("side", "Wall at the sides", 1.5, 1.0, 2.5),
        Setting::length("back", "Wall at the back", 3.0, 1.5, 3.0),
        Setting::length("bevel", "Bevel at the phone's back", 2.5, 1.5, 3.0),
    ],
    build,
};

/// The phone: width, length, thickness and the radius of its corners.
const PHONE: Vec3 = Vec3::new(70.0, 140.0, 9.0);
const CORNER: f64 = 10.0;
/// The bump with the lenses on its back: where it lies, its side, corner radius and height.
const BUMP: Vec3 = Vec3::new(9.0, 106.0, 0.0);
const SIDE: f64 = 26.0;
const ROUND: f64 = 7.0;
const PROUD: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, back, bevel) = (values.number("side")?, values.number("back")?, values.number("bevel")?);

    stage.step(
        "Phone",
        format!(
            "A flat body with round corners and a {bevel} mm bevel at the back, and a raised block for the lenses."
        ),
    );
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(0.0, 0.0), at(PHONE.x, PHONE.y), CORNER)?;
    let slab = raise(shapes, &level(0.0), &[outline], PHONE.z)?;
    let slab = bevelled(shapes, &slab, 0.0, bevel)?;
    let bump = lens_block(shapes, 0.0, -PROUD)?;
    let phone = join(shapes, &[&slab, &bump])?;
    stage.before("Phone as one solid", phone.clone())?;

    stage.step(
        "Shell outwards",
        format!(
            "The screen and the end of the lens block are openings. Walls of {side} mm grow out of all other faces, \
             {back} mm out of the back."
        ),
    );
    let shapes = &mut stage.shapes;
    let (parts, open) = chosen(shapes, &phone, |c| (c.z - PHONE.z).abs() < 0.1 || (c.z + PROUD).abs() < 0.1)?;
    let flat_back = faces(&parts, |c| c.z.abs() < 0.1);
    let others: Vec<OwnWall> = flat_back.iter().map(|&face| OwnWall { face, inside: 0.0, outside: back }).collect();
    let step = Shell { open: &open, outside: side, others: &others, ..Shell::default() };
    let case = shell(shapes, &phone, &parts, &step)?;

    // A second way: the outer shape drawn by hand, and the phone cut out of it.
    let outline = rounded_rectangle(at(-side, -side), at(PHONE.x + side, PHONE.y + side), CORNER + side)?;
    let outer = raise(shapes, &level(-back), &[outline], PHONE.z + back)?;
    let outer = bevelled(shapes, &outer, -back, bevel + back - side * (SQRT_2 - 1.0))?;
    let collar = lens_block(shapes, side, -PROUD)?;
    let outer = join(shapes, &[&outer, &collar])?;
    let drawn = cut(shapes, &outer, &[&phone])?;
    let drawn = measure(shapes, &drawn)?.volume;
    stage.proof("Volume of the case", measure(&stage.shapes, &case)?.volume, "mm³", drawn);

    stage.step("Phone and case", "The case lies where the phone was; the phone, with its screen, is lifted out of it.");
    stage.show("Case", Look::Blue, case.clone())?;
    let up = Vec3::Z * 42.0;
    let body = moved(&mut stage.shapes, &phone, &Matrix { origin: up, ..Matrix::IDENTITY })?;
    stage.show("Phone", Look::Steel, body)?;
    let glass = rounded_rectangle(at(3.0, 3.0), at(PHONE.x - 3.0, PHONE.y - 3.0), CORNER - 3.0)?;
    let glass = raise(&mut stage.shapes, &level(up.z + PHONE.z), &[glass], 0.4)?;
    stage.show("Screen", Look::Black, glass)?;

    stage.step("Turned over", "The same case from behind, and a slice through its middle.");
    // Half a turn around the lengthwise line through the middle, then aside.
    let axis = Axis { origin: Vec3::new(PHONE.x / 2.0, 0.0, PHONE.z / 2.0), direction: Vec3::Y };
    let over = turn(&axis, PI)?;
    let over = Matrix { origin: over.origin + Vec3::X * (PHONE.x + 16.0), ..over };
    let body = moved(&mut stage.shapes, &case, &over)?;
    stage.show("Case, turned over", Look::Blue, body)?;
    let shapes = &mut stage.shapes;
    let band = block(shapes, Vec3::new(-20.0, 50.0, -20.0), Vec3::new(PHONE.x + 20.0, 58.0, 30.0))?;
    let slice = intersect(shapes, &case, &band)?;
    let ahead = Matrix { origin: Vec3::new(0.0, -90.0, 0.0), ..Matrix::IDENTITY };
    let slice = moved(shapes, &slice, &ahead)?;
    stage.show("Slice through the case", Look::Red, slice)
}

/// The bevel around the face at this height.
fn bevelled(shapes: &mut Shapes, body: &Body, height: f64, size: f64) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let low = |edge: &echoes_kernel::Edge| {
        (edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0).z - height).abs()
    };
    let edges = (0..).zip(&parts.edges).filter(|(_, edge)| low(edge) < 0.01).map(|(number, _)| number).collect();
    chamfer(shapes, body, &parts, &[Bevel { edges, size: BevelSize::Equal(size) }])
}

/// The block around the lenses, wider by `by` on all sides, from the back of the phone to `end`.
fn lens_block(shapes: &mut Shapes, by: f64, end: f64) -> Result<Body> {
    let low = at(BUMP.x - by, BUMP.y - by);
    let high = at(BUMP.x + SIDE + by, BUMP.y + SIDE + by);
    let outline = rounded_rectangle(low, high, ROUND + by)?;
    raise(shapes, &level(end), &[outline], -end)
}
