// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A mitre gauge: a turning head with a fence, on a bar that slides in a groove of a saw table.

use super::{bent_area, largest, screw, sketch_wires, straight_area};
use crate::draw::{arc, at, block, border, circle, level, line, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    sketch::{Drawing, shapes},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "mitre_gauge",
    name: "Mitre gauge",
    about: "It holds a board at an angle while it is pushed past a saw blade. The head turns on a pin, and a knob \
            fixed to the bar holds it in a slot bent around that pin. The fence and the stop sit in straight slots.",
    look_at: "Turn the angle: the head, fence and board swing while the knob stays in its place on the bar and the \
              bent slot passes under it. Move the stop and the board grows. The orange lines are the sketch of the head.",
    variants: &[
        "straight: by the centres, by the middle, by the whole length",
        "bent along an arc: by three points, by the centre",
    ],
    settings: &[
        Setting::angle("angle", "Angle of the head", 25.0, -45.0, 45.0),
        Setting::length("feed", "Push of the bar", 0.0, -40.0, 20.0),
        Setting::length("stop", "Place of the stop", 72.0, 45.0, 85.0),
    ],
    build,
};

/// The radius of the head, the x of its straight edge, and the radii of the two bent slots.
const HEAD: f64 = 80.0;
const EDGE: f64 = 30.0;
const LOCK: f64 = 56.0;
const WINDOW: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, feed, stop) = (values.angle("angle")?, values.number("feed")?, values.number("stop")?);
    let polar = |radius: f64, degrees: f64| {
        let (s, c) = degrees.to_radians().sin_cos();
        at(c * radius, s * radius)
    };

    stage.step(
        "Saw table",
        "A wooden table with a groove for the bar. Two hold-down slots are drawn by their whole length.",
    );
    let mut table = Drawing::default();
    table.trace(&[rounded_rectangle(at(-175.0, -100.0), at(135.0, 112.0), 10.0)?]);
    for y in [-78.0, 90.0] {
        shapes::slot_overall(&mut table, at(-130.0, y), at(-40.0, y), 12.0)?;
    }
    let found = largest(&table)?;
    let board = raise(&mut stage.shapes, &level(0.0), &found, 16.0)?;
    let groove = block(&mut stage.shapes, Vec3::new(-200.0, -9.5, 6.0), Vec3::new(200.0, 9.5, 20.0))?;
    let board = cut(&stage.shapes, &board, &[&groove])?;
    stage.show("Table", Look::Wood, board)?;

    stage.step(
        "Sketch of the head",
        "A part of a circle. One slot is bent by its centre for the knob, a window is bent through three points, and \
         small holes mark the angles.",
    );
    let edge = (EDGE / HEAD).acos().to_degrees();
    let mut head = Drawing::default();
    let outline = border([
        arc(Vec3::ZERO, HEAD, edge.to_radians(), (360.0 - edge).to_radians()),
        line(polar(HEAD, -edge), polar(HEAD, edge))?,
    ]);
    head.trace(&[outline]);
    shapes::slot_bent(&mut head, Vec3::ZERO, polar(LOCK, 132.0), 96.0_f64.to_radians(), 8.0)?;
    shapes::slot_along(&mut head, polar(WINDOW, 132.0), polar(WINDOW, 180.0), polar(WINDOW, 228.0), 10.0)?;
    shapes::circle(&mut head, Vec3::ZERO, 5.0)?;
    for y in [-34.0, 22.0] {
        shapes::circle(&mut head, at(23.0, y), 2.85)?;
    }
    for step in -3..=3 {
        shapes::circle(&mut head, polar(70.0, 180.0 + 15.0 * f64::from(step)), 1.5)?;
    }
    let lifted = Matrix { origin: Vec3::new(-205.0, 25.0, 90.0), ..Matrix::IDENTITY };
    sketch_wires(stage, "Sketch of the head", &head, &lifted, 1.6)?;
    let dots = [polar(WINDOW, 132.0), polar(WINDOW, 180.0), polar(WINDOW, 228.0), Vec3::ZERO].map(|p| lifted.point(p));
    let dots = crate::draw::dots(&mut stage.shapes, &dots, 4.5)?;
    stage.mark("Three points of the window and the centre of both slots", dots)?;

    stage.step("Head", "The sketch, 8 mm thick, on top of the bar.");
    let outline = largest(&head)?;
    let plate = raise(&mut stage.shapes, &level(19.0), &outline, 8.0)?;
    let full = PI * HEAD * HEAD - HEAD * HEAD * edge.to_radians() + EDGE * HEAD * edge.to_radians().sin();
    let slots = bent_area(LOCK, 96.0_f64.to_radians(), 8.0) + bent_area(WINDOW, 96.0_f64.to_radians(), 10.0);
    let holes = PI * (25.0 + 7.0 * 2.25 + 2.0 * 2.85 * 2.85);
    let volume = measure(&stage.shapes, &plate)?.volume;
    stage.proof("Volume of the head", volume, "mm³", (full - slots - holes) * 8.0);

    stage.step(
        "Fence",
        "A bar with two short slots between their centres, to set it nearer to the blade, and a long slot drawn by its \
         middle, in which the stop moves.",
    );
    let mut fence = Drawing::default();
    fence.trace(&[rounded_rectangle(at(12.0, -58.0), at(34.0, 100.0), 6.0)?]);
    for y in [-34.0, 22.0] {
        shapes::slot(&mut fence, at(19.0, y), at(27.0, y), 6.0)?;
    }
    shapes::slot_about(&mut fence, at(23.0, 63.0), at(23.0, 89.0), 7.0)?;
    let rail = raise(&mut stage.shapes, &level(27.0), &largest(&fence)?, 12.0)?;
    let area = 22.0 * 158.0 - (4.0 - PI) * 36.0 - 2.0 * straight_area(8.0, 6.0) - straight_area(52.0, 7.0);
    let volume = measure(&stage.shapes, &rail)?.volume;
    stage.proof("Volume of the fence", volume, "mm³", area * 12.0);

    stage.step(
        "Bar and knob",
        "A steel bar slides in the groove. It carries the pin, the knob and a yellow index line.",
    );
    let slid = Matrix { origin: Vec3::X * feed, ..Matrix::IDENTITY };
    let bar = block(&mut stage.shapes, Vec3::new(-150.0, -9.3, 6.1), Vec3::new(55.0, 9.3, 19.0))?;
    let bar = moved(&mut stage.shapes, &bar, &slid)?;
    stage.show("Sliding bar", Look::Steel, bar)?;
    let index = block(&mut stage.shapes, Vec3::new(-WINDOW - 7.0, -1.2, 19.0), Vec3::new(-WINDOW + 7.0, 1.2, 21.0))?;
    let index = moved(&mut stage.shapes, &index, &slid)?;
    stage.show("Index line", Look::Yellow, index)?;
    let pin = screw(&mut stage.shapes, Vec3::new(0.0, 0.0, 27.0), Vec3::Z, 4.6, 8.0)?;
    let pin = moved(&mut stage.shapes, &pin, &slid)?;
    stage.show("Pivot pin", Look::Steel, pin)?;
    let knob = knob(&mut stage.shapes, Vec3::new(-LOCK, 0.0, 27.0))?;
    let knob = moved(&mut stage.shapes, &knob, &slid)?;
    stage.show("Locking knob", Look::Black, knob)?;

    stage.step("Turn the head", "Head, fence and board turn about the pin.");
    let spin = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, angle)?;
    let place = |shapes: &mut Shapes, body: &Body| {
        let body = moved(shapes, body, &spin)?;
        moved(shapes, &body, &slid)
    };
    let plate = place(&mut stage.shapes, &plate)?;
    stage.show("Head", Look::Aluminium, plate)?;
    let rail = place(&mut stage.shapes, &rail)?;
    stage.show("Fence", Look::Blue, rail)?;
    let screws = [-34.0, 22.0].map(|y| screw(&mut stage.shapes, Vec3::new(23.0, y, 39.0), Vec3::Z, 2.8, 16.0));
    let screws = screws.into_iter().collect::<Result<Vec<_>>>()?;
    let screws = place(&mut stage.shapes, &together(&screws)?)?;
    stage.show("Fence screws", Look::Steel, screws)?;

    stage.step("Stop and board", "The board lies against the fence and ends at the stop.");
    let lid = block(&mut stage.shapes, Vec3::new(14.0, stop - 6.0, 39.0), Vec3::new(52.0, stop + 6.0, 47.0))?;
    let nose = block(&mut stage.shapes, Vec3::new(34.0, stop - 6.0, 22.0), Vec3::new(52.0, stop + 6.0, 40.0))?;
    let block_stop = join(&stage.shapes, &[&lid, &nose])?;
    let clamp = screw(&mut stage.shapes, Vec3::new(23.0, stop, 47.0), Vec3::Z, 3.0, 8.0)?;
    let drill = rod(&mut stage.shapes, Vec3::new(23.0, stop, 30.0), Vec3::new(23.0, stop, 50.0), 3.05)?;
    let block_stop = cut(&stage.shapes, &block_stop, &[&drill])?;
    let block_stop = place(&mut stage.shapes, &block_stop)?;
    stage.show("Stop", Look::Red, block_stop)?;
    let clamp = place(&mut stage.shapes, &clamp)?;
    stage.show("Stop screw", Look::Brass, clamp)?;
    let strip = block(&mut stage.shapes, Vec3::new(34.0, -62.0, 16.0), Vec3::new(76.0, stop - 6.0, 34.0))?;
    let strip = place(&mut stage.shapes, &strip)?;
    stage.show("Board being cut", Look::White, strip)?;
    stage.note("Length of the board", stop - 6.0 + 62.0, "mm");
    Ok(())
}

/// A knob with five grips on a stud that goes down into the bar.
fn knob(shapes: &mut Shapes, at_point: Vec3) -> Result<Body> {
    let z = Vec3::Z;
    let stud = rod(shapes, at_point - z * 8.0, at_point + z * 4.0, 3.9)?;
    let washer = rod(shapes, at_point, at_point + z * 2.0, 8.0)?;
    let disc = raise(shapes, &level(at_point.z + 2.0), &[circle(at(at_point.x, at_point.y), 13.0)], 11.0)?;
    let mut grips = vec![];
    for number in 0..5 {
        let (s, c) = (f64::from(number) * 2.0 * PI / 5.0).sin_cos();
        let off = Vec3::new(c, s, 0.0) * 15.5;
        grips.push(rod(shapes, at_point + off, at_point + off + z * 20.0, 5.0)?);
    }
    let disc = cut(shapes, &disc, &grips.iter().collect::<Vec<_>>())?;
    join(shapes, &[&stud, &washer, &disc])
}
