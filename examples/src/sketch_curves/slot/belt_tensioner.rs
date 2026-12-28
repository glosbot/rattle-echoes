// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A belt drive with a tensioner: an axle in a straight slot, a swinging arm locked in a bent one.

use super::{bent_area, bent_windows, largest, screw, sketch_wires, straight_area};
use crate::draw::{arc, at, border, line, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    cut, join, measure,
    sketch::{Border, Drawing, areas, shapes},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "belt_tensioner",
    name: "Belt tensioner",
    about: "A flat belt must stay tight. The right pulley sits in a straight slot and can be pulled outwards. A little \
            wheel on a swinging arm presses the belt down from above, and a screw in a bent slot locks the arm.",
    look_at: "Swing the arm and the belt bends around the little wheel, while the lock screw travels along its bent \
              slot. Pull the right pulley outwards and its axle runs along the straight slot. The sketch above shows the \
              slots alone.",
    variants: &[
        "straight: by the centres, by the middle, by the whole length",
        "bent along an arc: by three points, by the centre",
    ],
    settings: &[
        Setting::angle("swing", "Angle of the arm below level", 130.0, 110.0, 132.0),
        Setting::length("reach", "Wheel from the pivot of the arm", 55.0, 52.0, 58.0),
        Setting::length("span", "Pulley centres apart", 144.0, 134.0, 154.0),
    ],
    build,
};

/// The driving pulley and its radius, the radius of the driven one and of the little wheel.
const DRIVE: (f64, f64) = (-72.0, 50.0);
const BIG: f64 = 30.0;
const SMALL: f64 = 15.0;
const WHEEL: f64 = 14.0;
/// The pivot of the arm, the distance of the lock screw from it, and the thickness of the belt.
const PIVOT: (f64, f64) = (45.0, 125.0);
const LOCK: f64 = 40.0;
const BELT: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (swing, reach, span) = (values.angle("swing")?, values.number("reach")?, values.number("span")?);
    let (pivot, drive) = (at(PIVOT.0, PIVOT.1), at(DRIVE.0, DRIVE.1));
    let driven = drive + at(span, 0.0);
    let arm_way = |angle: f64| at((-angle).cos(), (-angle).sin());
    let way = arm_way(swing);
    let wheel = pivot + way * reach;
    let lock = pivot - way * LOCK;

    stage.step(
        "Sketch of the back plate",
        "A straight slot by its whole length for the axle that moves, a slot bent through three points for the lock \
         screw, and four mounting slots between two centres.",
    );
    let mut sketch = Drawing::default();
    sketch.trace(&[rounded_rectangle(at(-116.0, 4.0), at(120.0, 178.0), 10.0)?]);
    let (first, last) = (122.0, 166.0);
    let width = 9.0;
    shapes::slot_overall(
        &mut sketch,
        drive + at(first - width / 2.0, 0.0),
        drive + at(last + width / 2.0, 0.0),
        width,
    )?;
    let ends = [110.0_f64, 121.0, 132.0].map(|a| pivot - arm_way(a.to_radians()) * LOCK);
    shapes::slot_along(&mut sketch, ends[0], ends[1], ends[2], 7.0)?;
    for x in [-108.0, 112.0] {
        for z in [16.0, 154.0] {
            shapes::slot(&mut sketch, at(x, z), at(x, z + 10.0), 6.0)?;
        }
    }
    for place in [drive, pivot] {
        shapes::circle(&mut sketch, place, 4.0)?;
    }
    let lifted = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(0.0, 0.0, 188.0) };
    sketch_wires(stage, "Sketch of the back plate", &sketch, &lifted, 1.6)?;

    stage.step("Back plate", "The area of that sketch, 8 mm thick.");
    let back = Frame { origin: Vec3::Y * 8.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let plate = raise(&mut stage.shapes, &back, &largest(&sketch)?, 8.0)?;
    let straight = straight_area(last - first, width);
    let bent = bent_area(LOCK, 22.0_f64.to_radians(), 7.0);
    let mounts = 4.0 * straight_area(10.0, 6.0);
    let full = 236.0 * 174.0 - (4.0 - PI) * 100.0 - straight - bent - mounts - 2.0 * PI * 16.0;
    let volume = measure(&stage.shapes, &plate)?.volume;
    stage.proof("Volume of the back plate", volume, "mm³", full * 8.0);
    stage.show("Back plate", Look::Grey, plate)?;

    stage.step(
        "Arm",
        "A slot drawn between two centres gives the outline of the arm. A second slot, drawn by its middle, lets the \
         axle of the wheel be set nearer or farther.",
    );
    let mut arm = Drawing::default();
    shapes::slot(&mut arm, pivot - way * 45.0, pivot + way * 66.0, 16.0)?;
    shapes::slot_about(&mut arm, pivot + way * 56.0, pivot + way * 61.0, 7.0)?;
    for place in [pivot, lock] {
        shapes::circle(&mut arm, place, 3.6)?;
    }
    sketch_wires(stage, "Sketch of the arm", &arm, &lifted, 1.2)?;
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let lever = raise(&mut stage.shapes, &front, &largest(&arm)?, 6.0)?;
    stage.show("Arm", Look::Red, lever)?;

    stage.step("Belt", "It lies on both pulleys, and the little wheel on the arm presses its back down.");
    let wheels = [(drive, BIG, 1.0), (driven, SMALL, 1.0), (wheel, WHEEL, -1.0)];
    let mut flat = Drawing::default();
    flat.trace(&[belt_line(&wheels, BELT)?.0]);
    flat.trace(&[belt_line(&wheels, 0.0)?.0]);
    let ring = areas(&flat)?.into_iter().find(|area| area.borders.len() == 2);
    let near = Frame { origin: Vec3::Y * -10.0, ..front };
    let belt = raise(&mut stage.shapes, &near, &ring.map(|area| area.borders).unwrap_or_default(), 14.0)?;
    let length = belt_line(&wheels, BELT / 2.0)?.1;
    let volume = measure(&stage.shapes, &belt)?.volume;
    stage.proof("Volume of the belt", volume, "mm³", length * BELT * 14.0);
    stage.note("Length of the belt along its middle", length, "mm");
    stage.show("Belt", Look::Black, belt)?;

    stage.step(
        "Pulleys and screws",
        "Flanges keep the belt on. The driving pulley has three slots bent by their centre.",
    );
    let driving = pulley(&mut stage.shapes, drive, BIG, 0)?;
    let driving = bent_windows(&mut stage.shapes, &driving, drive)?;
    stage.show("Driving pulley", Look::Aluminium, driving)?;
    for (name, look, at, radius, windows) in
        [("Driven pulley", Look::Brass, driven, SMALL, 4), ("Tension wheel", Look::Yellow, wheel, WHEEL, 0)]
    {
        let body = pulley(&mut stage.shapes, at, radius, windows)?;
        stage.show(name, look, body)?;
    }
    let y = |p: Vec3, depth: f64| Vec3::new(p.x, depth, p.y);
    let mut axles = vec![];
    for (place, depth, back_to) in [(drive, -28.0, 8.0), (driven, -28.0, 8.0), (wheel, -28.0, -2.0)] {
        axles.push(screw(&mut stage.shapes, y(place, depth), -Vec3::Y, 3.4, back_to - depth)?);
    }
    stage.show("Axles", Look::Steel, together(&axles)?)?;
    let locks = [
        screw(&mut stage.shapes, y(pivot, -6.0), -Vec3::Y, 3.4, 12.0)?,
        screw(&mut stage.shapes, y(lock, -6.0), -Vec3::Y, 3.2, 14.0)?,
    ];
    stage.show("Pivot and lock screw", Look::Steel, together(&locks)?)
}

/// A pulley with two flanges on its axle, 14 mm of belt face, and some round windows.
fn pulley(shapes: &mut Shapes, centre: Vec3, radius: f64, windows: u32) -> Result<Body> {
    let y = |v: f64| Vec3::new(centre.x, v, centre.y);
    let core = rod(shapes, y(-24.0), y(-10.0), radius)?;
    let back = rod(shapes, y(-10.0), y(-8.0), radius + 5.0)?;
    let front = rod(shapes, y(-26.0), y(-24.0), radius + 5.0)?;
    let body = join(shapes, &[&core, &back, &front])?;
    let mut holes = vec![rod(shapes, y(-30.0), y(0.0), 3.45)?];
    for number in 0..windows {
        let (s, c) = (TAU * f64::from(number) / f64::from(windows)).sin_cos();
        let off = Vec3::new(c, 0.0, s) * (radius * 0.6);
        holes.push(rod(shapes, y(-30.0) + off, y(0.0) + off, radius * 0.22)?);
    }
    cut(shapes, &body, &holes.iter().collect::<Vec<_>>())
}

/// The line of the belt at `depth` out from the surface that lies on the pulleys, and its length. Each wheel has a
/// centre, a radius, and 1 when the belt goes round it counter-clockwise or -1 when it lies against its back.
fn belt_line(wheels: &[(Vec3, f64, f64)], depth: f64) -> Result<(Border, f64)> {
    // The line runs at this signed distance from each centre, to the right of the way of travel.
    let far: Vec<f64> = wheels.iter().map(|&(_, r, s)| s * r + depth - if s < 0.0 { BELT } else { 0.0 }).collect();
    let count = wheels.len();
    let mut tangents = vec![];
    for k in 0..count {
        let next = (k + 1) % count;
        let between = wheels[next].0 - wheels[k].0;
        let unit = between / between.length();
        let cosine = (far[k] - far[next]) / between.length();
        let normal = unit * cosine - at(-unit.y, unit.x) * (1.0 - cosine * cosine).sqrt();
        tangents.push((wheels[k].0 + normal * far[k], wheels[next].0 + normal * far[next]));
    }
    let mut pieces: Vec<Segment> = vec![];
    let mut length = 0.0;
    for k in 0..count {
        let (centre, _, sense) = wheels[k];
        let angle = |p: Vec3| (p - centre).y.atan2((p - centre).x);
        let (from, to) = (angle(tangents[(k + count - 1) % count].1), angle(tangents[k].0));
        let turn = if sense > 0.0 { (to - from).rem_euclid(TAU) } else { -(from - to).rem_euclid(TAU) };
        pieces.push(arc(centre, far[k].abs(), from, from + turn));
        pieces.push(line(tangents[k].0, tangents[k].1)?);
        length += far[k].abs() * turn.abs() + (tangents[k].1 - tangents[k].0).length();
    }
    Ok((border(pieces), length))
}
