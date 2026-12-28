// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wood chisel on a sharpening stone: its ground face is a bevel given by a distance and an angle.

use super::{Corner, VARIANT, bevel, on_face, only_area};
use crate::draw::{at, block, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    sketch::{Drawing, edit::Bevel, shapes::outline},
    solid::{Extrude, extrude},
};

pub(super) const EXAMPLE: Example = Example {
    key: "sharpening_chisel",
    name: "Chisel on a sharpening stone",
    about: "A wood chisel is ground with its long bevel flat on the stone. In the side view of the thin blade the lower \
            front corner is cut by a distance along the bottom and an angle, the grinding angle. The handle is eight-\
            sided: its square section has all four corners cut with the same distance.",
    look_at: "The orange corner is what the drawn blade had before, the yellow line the ground face on the stone. \
              Change the angle: the chisel leans differently and the face gets longer or shorter. The end of the \
              handle shows the cut square.",
    variants: &[VARIANT],
    settings: &[
        Setting::angle("angle", "Grinding angle", 20.0, 18.0, 32.0),
        Setting::length("thick", "Thickness of the blade", 4.5, 3.5, 5.0),
        Setting::factor("land", "Flat left in front of the edge", 0.4, 0.2, 1.2),
        Setting::length("chamfer", "Cut of the corners of the handle section", 5.5, 3.0, 7.0),
    ],
    build,
};

/// The blade from its tip to the handle and its width, the side of the handle section, its length, and the top of the
/// stone.
const LONG: f64 = 58.0;
const WIDE: f64 = 16.0;
const SQUARE: f64 = 18.0;
const GRIP: f64 = 56.0;
const STONE: f64 = 16.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, thick) = (values.angle("angle")?, values.number("thick")?);
    let (land, chamfer) = (values.number("land")?, values.number("chamfer")?);
    // So far along the bottom that the face ends just this much below the top of the blade.
    let grind = (thick - land) / angle.tan();

    stage.step("Blade", format!("The side view of the blade: {LONG} mm long and {thick} mm thick, {WIDE} mm wide."));
    let places = [at(0.0, 0.0), at(LONG, 0.0), at(LONG, thick), at(0.0, thick)];
    let mut raw = Drawing::default();
    let sides = outline(&mut raw, &places, true)?;

    stage.step(
        "Grind",
        format!("The front lower corner is cut: {grind:.1} mm along the bottom, at {} degrees.", angle.to_degrees()),
    );
    // The bevel starts on the bottom line and leaves it at the grinding angle.
    let corner = Corner { first: sides[0], second: sides[3], at: places[0], size: Bevel::Angle(grind, angle) };
    let ground = bevel(&raw, &[corner])?;
    let blade = only_area(&ground.drawing)?;
    stage.proof("Area of the side view", blade.size, "mm²", LONG * thick - grind * grind * angle.tan() / 2.0);
    let face = ground.lines.first().ok_or_else(|| Error::broken("no bevel"))?;
    stage.proof("Length of the ground face", face.length(), "mm", grind / angle.cos());

    stage.step("Stone", "A narrow sharpening stone, narrower than the blade, in a wooden holder.");
    let holder = block(&mut stage.shapes, Vec3::new(-35.0, -20.0, -6.0), Vec3::new(52.0, 20.0, 4.0))?;
    stage.show("Holder", Look::Wood, holder)?;
    let stone = block(&mut stage.shapes, Vec3::new(-29.0, -5.0, 4.05), Vec3::new(46.0, 5.0, STONE))?;
    stage.show("Stone", Look::Grey, stone)?;

    stage.step("Chisel", "The side view pushed to the width of the blade and leaned until the ground face lies flat.");
    // The plane of the side view, turned up by the grinding angle around the back end of the bevel. No part of the
    // chisel lies below the line of the bevel, so nothing goes into the stone.
    let along = Vec3::new(angle.cos(), 0.0, angle.sin());
    let up = Vec3::new(-angle.sin(), 0.0, angle.cos());
    let tip = Vec3::new(0.0, 0.0, STONE + 0.05) - along * grind;
    let side = |y: f64| Frame::new(tip + Vec3::Y * y, -Vec3::Y, along).ok_or_else(|| Error::broken("a leaning plane"));
    let square = raise(&mut stage.shapes, &side(WIDE / 2.0)?, &[polygon(&places)?], WIDE)?;
    stage.before("Blade before grinding", square)?;
    let solid = raise(&mut stage.shapes, &side(WIDE / 2.0)?, &blade.borders, WIDE)?;
    stage.show("Blade", Look::Steel, solid)?;

    stage.step("Ring", "A steel ring holds the end of the handle together.");
    let axis = |x: f64| tip + along * x + up * (thick / 2.0);
    let ring = rod(&mut stage.shapes, axis(LONG + 0.05), axis(LONG + 9.0), 8.8)?;
    stage.show("Ring", Look::Aluminium, ring)?;

    stage.step(
        "Handle section",
        format!("A square of {SQUARE} mm with each corner cut {chamfer} mm along both sides: eight sides."),
    );
    let half = SQUARE / 2.0;
    let corners = [at(-half, -half), at(half, -half), at(half, half), at(-half, half)];
    let mut section = Drawing::default();
    let lines = outline(&mut section, &corners, true)?;
    let size = Bevel::Distances(chamfer, chamfer);
    let cuts: Vec<Corner> =
        (0..4).map(|k| Corner { first: lines[(k + 3) % 4], second: lines[k], at: corners[k], size }).collect();
    let octagon = bevel(&section, &cuts)?;
    let area = only_area(&octagon.drawing)?;
    stage.proof("Area of the handle section", area.size, "mm²", SQUARE * SQUARE - 2.0 * chamfer * chamfer);

    stage.step("Handle", "The section pushed from the back end to the ring, getting narrower on the way.");
    // The sketch lies on the back end of the handle and is pushed towards the blade.
    let back = Frame::new(axis(LONG + 9.05 + GRIP), -along, -Vec3::Y).ok_or_else(|| Error::broken("a back end"))?;
    let narrow = Extrude {
        place: back,
        borders: &area.borders,
        start: 0.0,
        end: GRIP,
        taper: [-2.0f64.to_radians(), 0.0],
        solid: true,
    };
    let handle = extrude(&mut stage.shapes, &narrow)?;
    stage.show("Handle", Look::Red, handle)?;

    let front = side(-WIDE / 2.0)?;
    let off = on_face(&mut stage.shapes, &front, &ground.cut_off, 1.0)?;
    stage.mark("Corner cut off", off)?;
    let new = on_face(&mut stage.shapes, &front, &ground.lines, 2.2)?;
    stage.show("Ground face", Look::Yellow, new)?;
    // Seen from behind the handle, the two directions of the sketch are the same; only the wires stand out backwards.
    let end = Frame { z: along, ..back };
    let off = on_face(&mut stage.shapes, &end, &octagon.cut_off, 0.8)?;
    stage.mark("Corners cut off the handle", off)?;
    let new = on_face(&mut stage.shapes, &end, &octagon.lines, 1.4)?;
    stage.show("New lines of the handle", Look::Yellow, new)
}
