// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A sliding plate that carries a small motor and tensions its belt.

use super::{AUTO, add, by_size, solved};
use crate::draw::{at, block, circle, level, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3, cut, join,
    sketch::{CurveKind, Drawing},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "motor_mount",
    name: "Sliding motor plate with slots",
    about: "A motor hangs under this plate, and the plate slides on two rails to tension the belt. Its sketch has four \
            slots, a bore and four screw holes. It is drawn by hand; the kernel finds the level lines, the arcs that \
            close the slots smoothly, the equal radii and the round sizes.",
    look_at: "Beside the assembly lie the hand drawing with enlarged errors (red) and the solved sketch (green). Make \
              the slots longer: all four stay equal and aligned.",
    variants: &[AUTO],
    settings: &[
        Setting {
            key: "travel",
            name: "Travel of the slots",
            kind: crate::Kind::Number { default: 7.0, low: 4.0, high: 10.0, step: 1.0, unit: "mm" },
        },
        Setting {
            key: "pitch",
            name: "Spacing of the motor screws",
            kind: crate::Kind::Number { default: 31.0, low: 30.0, high: 33.0, step: 1.0, unit: "mm" },
        },
        Setting {
            key: "off",
            name: "How far the drawing is off",
            kind: crate::Kind::Number { default: 0.05, low: 0.02, high: 0.07, step: 0.01, unit: "mm" },
        },
    ],
    build,
};

/// Half the side of the plate and the radius of its corners, its thickness, and where the slots lie.
const HALF: f64 = 34.0;
const CORNER: f64 = 6.0;
const THICK: f64 = 4.0;
const SLOT: Vec3 = Vec3::new(22.0, 27.0, 0.0);
/// Radii: of the slot ends, of the motor screw holes and of the bore for the boss of the motor.
const END: f64 = 2.5;
const HOLE: f64 = 1.7;
const BORE: f64 = 11.5;

/// Two lines and two half circles, shared points.
fn slot(drawing: &mut Drawing, middle: Vec3, travel: f64) {
    let [left, right] = [-1.0, 1.0].map(|side| middle + Vec3::X * (side * travel / 2.0));
    let ends = [left - Vec3::Y * END, right - Vec3::Y * END, right + Vec3::Y * END, left + Vec3::Y * END]
        .map(|p| drawing.point(p));
    let [left, right] = [left, right].map(|p| drawing.point(p));
    add(drawing, CurveKind::Line { start: ends[0], end: ends[1] });
    add(drawing, CurveKind::Arc { centre: right, start: ends[1], end: ends[2] });
    add(drawing, CurveKind::Line { start: ends[2], end: ends[3] });
    add(drawing, CurveKind::Arc { centre: left, start: ends[3], end: ends[0] });
}

fn corners(x: f64, y: f64) -> [Vec3; 4] {
    [at(-x, -y), at(x, -y), at(x, y), at(-x, y)]
}

/// The square outline with round corners, shared points.
fn outline(drawing: &mut Drawing) {
    let (h, r) = (HALF, CORNER);
    let ends = [
        at(r - h, -h),
        at(h - r, -h),
        at(h, r - h),
        at(h, h - r),
        at(h - r, h),
        at(r - h, h),
        at(-h, h - r),
        at(-h, r - h),
    ]
    .map(|p| drawing.point(p));
    let centres = corners(h - r, h - r);
    let centres = [centres[1], centres[2], centres[3], centres[0]].map(|p| drawing.point(p));
    for side in 0..4 {
        add(drawing, CurveKind::Line { start: ends[2 * side], end: ends[2 * side + 1] });
        add(
            drawing,
            CurveKind::Arc { centre: centres[side], start: ends[2 * side + 1], end: ends[(2 * side + 2) % 8] },
        );
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (travel, pitch) = (values.number("travel")?, values.number("pitch")?);
    let mut meant = Drawing::default();
    outline(&mut meant);
    for middle in corners(SLOT.x, SLOT.y) {
        slot(&mut meant, middle, travel);
    }
    let holes = corners(pitch / 2.0, pitch / 2.0).map(|c| (c, HOLE));
    for (centre, radius) in holes.into_iter().chain([(Vec3::ZERO, BORE)]) {
        let centre = meant.point(centre);
        add(&mut meant, CurveKind::Circle { centre, radius });
    }
    let sketch = solved(stage, &meant, values.number("off")?, Vec3::new(2.0 * HALF + 16.0, 0.0, 0.0))?;

    let found = by_size(&sketch)?;
    let plate = found.first().ok_or_else(|| Error::broken("the plate"))?;
    let slots = 4.0 * (travel * 2.0 * END + PI * END * END);
    let by_formula =
        4.0 * HALF * HALF - (4.0 - PI) * CORNER * CORNER - slots - 4.0 * PI * HOLE * HOLE - PI * BORE * BORE;
    stage.note("Area of the sketch of the plate", plate.size, "mm²");
    stage.note("Area by the sizes that were meant", by_formula, "mm²");

    stage.step("Plate", format!("The solved sketch, raised {THICK} mm."));
    let body = raise(&mut stage.shapes, &level(0.0), &plate.borders, THICK)?;
    stage.show("Motor plate", Look::Aluminium, body)?;

    stage.step("Rails", "Two rails of the machine under the slots, with a screw through every slot.");
    for (name, side) in [("Front rail", -1.0), ("Back rail", 1.0)] {
        let y = side * SLOT.y;
        let rail = block(&mut stage.shapes, Vec3::new(-44.0, y - 4.0, -8.0), Vec3::new(44.0, y + 4.0, 0.0))?;
        let mut tools = Vec::new();
        for x in [-SLOT.x, SLOT.x] {
            tools.push(rod(&mut stage.shapes, Vec3::new(x, y, -10.0), Vec3::new(x, y, 2.0), 2.0)?);
        }
        let rail = cut(&stage.shapes, &rail, &tools.iter().collect::<Vec<_>>())?;
        stage.show(name, Look::Black, rail)?;
    }
    for (number, place) in (1..).zip(corners(SLOT.x, SLOT.y)) {
        let screw = socket_screw(stage, place + Vec3::Z * THICK, 2.0, 3.8, 9.0)?;
        stage.show(format!("Slot screw {number}"), Look::Steel, screw)?;
    }

    stage.step("Motor", "The motor hangs under the plate: its boss fits the bore, four screws hold it from above.");
    let case = rounded_rectangle(at(-21.0, -21.0), at(21.0, 21.0), 4.0)?;
    let case = raise(&mut stage.shapes, &level(-34.0), &[case], 34.0)?;
    let boss = rod(&mut stage.shapes, -Vec3::Z, Vec3::Z * 2.0, BORE - 0.5)?;
    let motor = join(&stage.shapes, &[&case, &boss])?;
    let mut tools = Vec::new();
    for place in corners(pitch / 2.0, pitch / 2.0) {
        tools.push(rod(&mut stage.shapes, place - Vec3::Z * 6.0, place + Vec3::Z * 3.0, 1.5)?);
    }
    let motor = cut(&stage.shapes, &motor, &tools.iter().collect::<Vec<_>>())?;
    stage.show("Motor", Look::Black, motor)?;
    for (number, place) in (1..).zip(corners(pitch / 2.0, pitch / 2.0)) {
        let screw = socket_screw(stage, place + Vec3::Z * THICK, 1.5, 2.8, 9.0)?;
        stage.show(format!("Motor screw {number}"), Look::Steel, screw)?;
    }
    let shaft = rod(&mut stage.shapes, Vec3::Z * 2.0, Vec3::Z * 22.0, 2.5)?;
    stage.show("Shaft", Look::Steel, shaft)?;

    stage.step("Pulley", "A belt pulley with two rims on the shaft.");
    let rims = [(8.0, 9.5, 9.0), (9.5, 17.5, 6.5), (17.5, 19.0, 9.0)];
    let mut discs = Vec::new();
    for (low, high, radius) in rims {
        let ring = [circle(Vec3::ZERO, radius), round_hole(Vec3::ZERO, 2.5)];
        discs.push(raise(&mut stage.shapes, &level(low), &ring, high - low)?);
    }
    let pulley = join(&stage.shapes, &discs.iter().collect::<Vec<_>>())?;
    stage.show("Pulley", Look::Brass, pulley)
}

/// A screw with a round head and a six-sided socket, standing with the head on `seat`.
fn socket_screw(stage: &mut Stage, seat: Vec3, radius: f64, head: f64, long: f64) -> Result<Body> {
    let top = seat + Vec3::Z * (2.0 * radius);
    let cap = rod(&mut stage.shapes, seat, top, head)?;
    let shank = rod(&mut stage.shapes, seat - Vec3::Z * long, seat, radius)?;
    let screw = join(&stage.shapes, &[&cap, &shank])?;
    let corner = |k: u32| {
        let (sin, cos) = (f64::from(k) * PI / 3.0).sin_cos();
        at(seat.x + radius * 0.9 * cos, seat.y + radius * 0.9 * sin)
    };
    let hexagon = crate::draw::polygon(&std::array::from_fn::<Vec3, 6, _>(|k| corner(k as u32)))?;
    let socket = raise(&mut stage.shapes, &level(top.z - radius), &[hexagon], radius + 1.0)?;
    cut(&stage.shapes, &screw, &[&socket])
}
