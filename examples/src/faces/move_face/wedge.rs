// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A machine levelling foot: two blocks become two wedges by turning one face of each.

use super::paint;
use crate::draw::{at, block, circle, level, polygon, raise, rod};
use crate::faces::history::pick::chosen;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, face::move_face, join, measure, moved, topology, turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "wedge",
    name: "Levelling foot with two wedges",
    about: "A heavy machine is set level with wedges under its feet. Both wedges start as plain blocks: the top face of \
            one and the bottom face of the other are turned by the same angle. A screw then pushes the upper wedge up \
            the slope.",
    look_at: "Left the two wedges taken apart, the upper one turned over, the turned faces in yellow; side walls and \
              anchor holes have followed them. Right the foot under its machine. Change the angle, and turn the screw in.",
    variants: &["faces shifted or turned, neighbours follow"],
    settings: &[
        Setting::angle("angle", "Angle of the two sliding faces", 10.0, 4.0, 12.0),
        Setting::length("push", "Upper wedge pushed up the slope by", 14.0, 0.0, 22.0),
    ],
    build,
};

/// Length and width of the lower block, its height, and the height of the top of the upper one.
const LONG: f64 = 130.0;
const WIDE: f64 = 74.0;
const LOW: f64 = 26.0;
const TOP: f64 = 58.0;
/// The upper block reaches this far to both sides of the middle, along x.
const HALF: f64 = 46.0;
/// The anchor holes of the lower block and the hole for the stud in the upper one.
const ANCHOR: f64 = 6.0;
const STUD: f64 = 9.0;
/// Where the assembled foot stands.
const RIGHT: f64 = 215.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, push) = (values.angle("angle")?, values.number("push")?);
    let middle = LONG / 2.0;

    stage
        .step("Two plain blocks", "A lower block with two anchor holes and an upper one with a blind hole for a stud.");
    let lower = lower(&mut stage.shapes)?;
    let upper = upper(&mut stage.shapes)?;
    stage.before("Lower block", lower.clone())?;
    stage.before("Upper block", upper.clone())?;

    stage.step(
        "Turn one face of each",
        format!(
            "The top of the lower block and the bottom of the upper one turn by {} degrees.",
            values.number("angle")?
        ),
    );
    // Both turn around the same line across the middle, so the two faces fit on each other.
    let axis = Axis { origin: Vec3::new(middle, 0.0, LOW), direction: Vec3::Y };
    let tilt = turn(&axis, -angle)?;
    let (lower_new, lower_face) = tilted(stage, &lower, &tilt, Vec3::Z)?;
    let (upper_new, upper_face) = tilted(stage, &upper, &tilt, -Vec3::Z)?;

    stage.step("Take them apart", "The turned faces in yellow. The upper wedge lies turned over behind the lower one.");
    paint(stage, "Lower wedge", &lower_new, &lower_face, [Look::Yellow, Look::Blue], Vec3::ZERO)?;
    let over = turn(&Axis { origin: Vec3::new(middle, WIDE / 2.0, (LOW + TOP) / 2.0), direction: Vec3::X }, PI)?;
    let turned = moved(&mut stage.shapes, &upper_new, &over)?;
    let shift = Vec3::new(0.0, WIDE + 100.0, -LOW);
    paint(stage, "Upper wedge", &turned, &upper_face, [Look::Yellow, Look::Aluminium], shift)?;

    stage.step("Push up the slope", format!("The upper wedge goes {push} mm along x and so rises by a part of that."));
    let rise = push * angle.tan();
    let lug = block(&mut stage.shapes, Vec3::new(-14.0, 12.0, 0.0), Vec3::new(0.0, WIDE - 12.0, 46.0))?;
    let thread = rod(&mut stage.shapes, Vec3::new(-20.0, WIDE / 2.0, 34.0), Vec3::new(6.0, WIDE / 2.0, 34.0), 6.0)?;
    let base = join(&stage.shapes, &[&lower_new, &lug])?;
    let base = cut(&stage.shapes, &base, &[&thread])?;
    put(stage, "Lower wedge", Look::Blue, base, Vec3::X * RIGHT)?;
    put(stage, "Upper wedge", Look::Aluminium, upper_new.clone(), Vec3::new(RIGHT + push, 0.0, rise))?;

    stage.step("Screw and machine foot", "A screw in the lug holds the wedge; the machine stands on a pad on top.");
    let tip = middle - HALF + push;
    let screw = screw(&mut stage.shapes, tip)?;
    put(stage, "Adjusting screw", Look::Steel, screw, Vec3::X * RIGHT)?;
    machine(stage, Vec3::new(RIGHT + middle + push, WIDE / 2.0, TOP + rise))?;

    let [low, high] = [&lower_new, &upper_new].map(|body| measure(&stage.shapes, body).map(|sizes| sizes.volume));
    // A face turned about the middle line keeps the volume; a hole ends at the height of the face above its axis.
    let height = |x: f64| LOW + (x - middle) * angle.tan();
    let holes = PI * ANCHOR * ANCHOR * (height(16.0) + height(LONG - 16.0));
    stage.proof("Volume of the lower wedge", low?, "mm³", LONG * WIDE * LOW - holes);
    let block = 2.0 * HALF * WIDE * (TOP - LOW);
    stage.proof("Volume of the upper wedge", high?, "mm³", block - PI * STUD * STUD * 16.0);
    stage.note("The machine rises by", rise, "mm");
    Ok(())
}

fn lower(shapes: &mut Shapes) -> Result<Body> {
    let plate = block(shapes, Vec3::ZERO, Vec3::new(LONG, WIDE, LOW))?;
    let holes = [16.0, LONG - 16.0].map(|x| rod(shapes, Vec3::new(x, 14.0, -2.0), Vec3::new(x, 14.0, 60.0), ANCHOR));
    let [one, two] = holes;
    cut(shapes, &plate, &[&one?, &two?])
}

fn upper(shapes: &mut Shapes) -> Result<Body> {
    let middle = LONG / 2.0;
    let plate = block(shapes, Vec3::new(middle - HALF, 0.0, LOW), Vec3::new(middle + HALF, WIDE, TOP))?;
    let centre = Vec3::new(middle, WIDE / 2.0, 0.0);
    let hole = rod(shapes, centre + Vec3::Z * (TOP - 16.0), centre + Vec3::Z * (TOP + 4.0), STUD)?;
    cut(shapes, &plate, &[&hole])
}

/// Turns the one face of a block that looks in this direction, and tells its number in the new body.
fn tilted(stage: &mut Stage, body: &Body, tilt: &Matrix, looks: Vec3) -> Result<(Body, Vec<u32>)> {
    let own = topology(&stage.shapes, body)?;
    // Not the floor of the blind hole, which looks the same way
    let face = chosen(&stage.shapes, &own, |face| face.looks(looks) && (face.centre.z - LOW).abs() < 1e-6)?;
    let new = move_face(&mut stage.shapes, body, &own, &face, tilt)?;
    let own = topology(&stage.shapes, &new)?;
    let wanted = tilt.point(looks) - tilt.point(Vec3::ZERO);
    let found = chosen(&stage.shapes, &own, |face| face.looks(wanted))?;
    Ok((new, found))
}

/// A screw with a hexagon head; its end presses against the upper wedge at `tip`.
fn screw(shapes: &mut Shapes, tip: f64) -> Result<Body> {
    let axis = |x: f64| Vec3::new(x, WIDE / 2.0, 34.0);
    let shank = rod(shapes, axis(-30.0), axis(tip), 5.5)?;
    let corners: Vec<Vec3> =
        (0..6).map(|i| f64::from(i) * PI / 3.0).map(|a| at(11.0 * a.cos(), 11.0 * a.sin())).collect();
    let place = echoes_kernel::Frame { origin: axis(-38.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let head = raise(shapes, &place, &[polygon(&corners)?], 9.0)?;
    join(shapes, &[&head, &shank])
}

/// A round pad on the wedge, a stud with a nut and the corner of the machine frame.
fn machine(stage: &mut Stage, on: Vec3) -> Result<()> {
    let shapes = &mut stage.shapes;
    let pad = raise(shapes, &level(on.z), &[circle(at(on.x, on.y), 30.0)], 9.0)?;
    let collar = rod(shapes, on + Vec3::Z * 8.0, on + Vec3::Z * 17.0, 17.0)?;
    let pad = join(shapes, &[&pad, &collar])?;
    let stud = rod(shapes, on + Vec3::Z * 17.0, on + Vec3::Z * 80.0, 8.0)?;
    let corners: Vec<Vec3> =
        (0..6).map(|i| f64::from(i) * PI / 3.0).map(|a| at(on.x + 15.0 * a.cos(), on.y + 15.0 * a.sin())).collect();
    let nut = raise(shapes, &level(on.z + 64.0), &[polygon(&corners)?], 10.0)?;
    let stud = join(shapes, &[&stud, &nut])?;
    let foot = block(shapes, on + Vec3::new(-26.0, -24.0, 52.0), on + Vec3::new(26.0, 24.0, 64.0))?;
    let hole = rod(shapes, on + Vec3::Z * 48.0, on + Vec3::Z * 68.0, 8.5)?;
    let foot = cut(shapes, &foot, &[&hole])?;
    stage.show("Pad", Look::Black, pad)?;
    stage.show("Stud and nut", Look::Steel, stud)?;
    stage.show("Machine foot", Look::Green, foot)
}

fn put(stage: &mut Stage, name: &str, look: Look, body: Body, by: Vec3) -> Result<()> {
    let body = moved(&mut stage.shapes, &body, &Matrix { origin: by, ..Matrix::IDENTITY })?;
    stage.show(format!("{name} in place"), look, body)
}
