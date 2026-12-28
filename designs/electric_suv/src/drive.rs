// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The subframes, and on each a drive unit: motor, gears, differential, inverter and half shafts.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{DRIVE_JOINT, FRONT, MODULE, MOTOR, PIVOT, RAIL, REAR, TEETH, WHEEL};
use crate::solids::{bar, cube, less, walls};
use echoes_kernel::{Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Between the gears and the motor.
const BETWEEN: f64 = -60.0;

/// Both subframes and the rails above them.
pub fn frame(car: &mut Car) -> Result<()> {
    let steel = |name, group| tag(name, Look::Frame, Stage::Frame, group);
    for (axle, group) in [(FRONT, 1), (REAR, 2)] {
        car.both(|car| {
            let rail = [
                Drawing::rectangle((360.0, 296.0), (430.0, 350.0), 10.0),
                Drawing::rectangle((364.0, 300.0), (426.0, 346.0), 6.0),
            ];
            car.plate(steel("subframe rail", group), Axis::X, &rail, axle - 330.0, axle + 430.0)?;
            for x in [axle - 295.0, axle + 395.0] {
                car.tube(steel("subframe post", group), at(x, 418.0, 350.0), at(x, 418.0, RAIL.1.0), 17.0, 6.5)?;
                car.bolt(tag("bolt M12", Look::Steel, Stage::Frame, group), at(x, 418.0, 296.0), -Vec3::Z, 12.0, 0.0)?;
            }
            for x in [axle - 170.0, axle + 170.0] {
                for side in [-24.0, 18.0] {
                    let ear = Drawing::Corners(vec![
                        (430.0, 298.0, 0.0),
                        (490.0, 298.0, 16.0),
                        (490.0, 338.0, 16.0),
                        (430.0, 346.0, 0.0),
                    ]);
                    let hole = Drawing::circle(PIVOT, 6.4);
                    car.plate(steel("lower arm bracket", group), Axis::X, &[ear, hole], x + side, x + side + 6.0)?;
                }
            }
            Ok(())
        })?;
        for x in [axle - 330.0, axle + 380.0] {
            let beam = [
                Drawing::rectangle((x, 300.0), (x + 50.0, 346.0), 8.0),
                Drawing::rectangle((x + 4.0, 304.0), (x + 46.0, 342.0), 5.0),
            ];
            car.plate(steel("subframe cross member", group), Axis::Y, &beam, -360.0, 360.0)?;
        }
    }
    Ok(())
}

/// Both drive units.
pub fn units(car: &mut Car) -> Result<()> {
    for (axle, group) in [(FRONT, 1), (REAR, 2)] {
        motor(car, axle, group)?;
        gears(car, axle, group)?;
        inverter(car, axle, group)?;
        shafts(car, axle, group)?;
    }
    Ok(())
}

fn part(name: &'static str, look: Look, group: u32) -> Tag {
    tag(name, look, Stage::Drive, group)
}

/// Points around an axis, as (angle in parts of a full turn, radius).
fn around(centre: Flat, points: impl Iterator<Item = (f64, f64)>) -> Vec<Flat> {
    points
        .map(|(turn, radius)| (centre.0 + radius * (turn * TAU).cos(), centre.1 + radius * (turn * TAU).sin()))
        .collect()
}

fn motor(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let axis = (axle + MOTOR.0, WHEEL + MOTOR.1);
    let place = |y: f64| at(axis.0, y, axis.1);
    let slots = 48;
    // The stator: teeth inside, between them the slots for the windings.
    let teeth = (0..slots).flat_map(|i| {
        let turn = |part: f64| (i as f64 + part) / slots as f64;
        [(turn(0.0), 67.0), (turn(0.45), 67.0), (turn(0.47), 88.0), (turn(0.98), 88.0)]
    });
    let core = [Drawing::circle(axis, 104.0), Drawing::sharp(&around(axis, teeth))];
    car.plate(part("stator", Look::Lamination, group), Axis::Y, &core, -15.0, 165.0)?;
    for i in 0..slots {
        let turn = (i as f64 + 0.725) / slots as f64 * TAU;
        let (out, side) = (at(turn.cos(), 0.0, turn.sin()), at(-turn.sin(), 0.0, turn.cos()));
        let corner = |r: f64, s: f64, y: f64| place(y) + out * r + side * s;
        let points: Vec<Vec3> = [-16.0, 166.0]
            .into_iter()
            .flat_map(|y| [corner(69.0, -1.9, y), corner(86.0, -2.3, y), corner(86.0, 2.3, y), corner(69.0, 1.9, y)])
            .collect();
        car.facets(part("winding", Look::Copper, group), &points, &walls(4))?;
    }
    for (from, to) in [(-40.0, -16.0), (166.0, 188.0)] {
        let head = Drawing::soft(&[(69.0, from), (90.0, from), (90.0, to), (69.0, to)], 6.0);
        car.spin(part("winding head", Look::Copper, group), place(0.0), Vec3::Y, &head)?;
    }
    // The rotor: two magnets for each of its poles.
    let mut rotor = vec![Drawing::circle(axis, 65.8), Drawing::circle(axis, 22.1)];
    let mut magnets = Vec::new();
    for pole in 0..8 {
        for lean in [-1.0, 1.0] {
            let turn = (f64::from(pole) + 0.5) / 8.0 * TAU + lean * 0.19;
            let across = turn + lean * 0.62 + PI / 2.0;
            let middle = (axis.0 + 53.0 * turn.cos(), axis.1 + 53.0 * turn.sin());
            let corner = |a: f64, b: f64| {
                (middle.0 + a * across.cos() - b * across.sin(), middle.1 + a * across.sin() + b * across.cos())
            };
            let outline = |more: f64| {
                let (a, b) = (8.0 + more, 2.6 + more);
                Drawing::sharp(&[corner(-a, -b), corner(a, -b), corner(a, b), corner(-a, b)])
            };
            rotor.push(outline(0.1));
            magnets.push(outline(0.0));
        }
    }
    car.plate(part("rotor", Look::Lamination, group), Axis::Y, &rotor, -15.0, 165.0)?;
    for magnet in magnets {
        car.plate(part("magnet", Look::Magnet, group), Axis::Y, &[magnet], -14.0, 164.0)?;
    }
    let shaft = [(0.0, -222.0), (14.0, -222.0), (14.0, -152.0), (18.0, -152.0), (18.0, -52.0), (22.0, -52.0)];
    let end = [(22.0, 172.0), (17.0, 172.0), (17.0, 212.0), (0.0, 212.0)];
    let shaft = Drawing::sharp(&[&shaft[..], &end[..]].concat());
    car.spin(part("motor shaft", Look::Steel, group), place(0.0), Vec3::Y, &shaft)?;
    for (from, inner) in [(192.0, 17.0), (-58.0, 18.0)] {
        let (from, to) = (place(from), place(from + if from > 0.0 { 16.0 } else { 6.0 }));
        car.tube(part("bearing", Look::Bright, group), from, to, 34.0, inner + 0.1)?;
    }
    // The housing with the ribs of its water jacket, and its end.
    let mut wall = vec![(104.1, -48.0), (120.0, -48.0), (120.0, -34.0)];
    for i in 0..9 {
        let y = -28.0 + 22.0 * f64::from(i);
        wall.extend([(113.0, y), (113.0, y + 12.0), (118.0, y + 14.0), (118.0, y + 18.0)]);
    }
    wall.extend([(118.0, 184.0), (118.0, 191.0), (104.1, 191.0)]);
    car.spin(part("motor housing", Look::Cast, group), place(0.0), Vec3::Y, &Drawing::sharp(&wall))?;
    let cap = [
        (0.0, 214.0),
        (34.2, 214.0),
        (34.2, 191.0),
        (118.0, 191.0),
        (118.0, 200.0),
        (98.0, 200.0),
        (60.0, 206.0),
        (52.0, 226.0),
    ];
    let cap = [&cap[..], &[(0.0, 226.0)]].concat();
    car.spin(part("motor cap", Look::Cast, group), place(0.0), Vec3::Y, &Drawing::sharp(&cap))?;
    for i in 0..10 {
        let turn = f64::from(i) / 10.0 * TAU;
        let head = place(200.0) + at(turn.cos(), 0.0, turn.sin()) * 111.0;
        car.bolt(part("bolt M8", Look::Steel, group), head, Vec3::Y, 8.0, 0.0)?;
    }
    Ok(())
}

/// The outline of a gear with straight teeth. A tooth points along `phase`.
fn gear(centre: Flat, teeth: usize, phase: f64) -> Drawing {
    let radius = MODULE * teeth as f64 / 2.0;
    let points = (0..teeth).flat_map(|i| {
        let turn = |part: f64| phase / TAU + (i as f64 + part) / teeth as f64;
        let (low, high) = (radius - 1.2 * MODULE, radius + 0.9 * MODULE);
        [(turn(-0.36), low), (turn(-0.12), high), (turn(0.12), high), (turn(0.36), low)]
    });
    Drawing::sharp(&around(centre, points))
}

/// The axis between that of the motor and that of the wheels, from the latter.
fn middle_axis() -> Flat {
    let reach = |a: usize, b: usize| MODULE * (a + b) as f64 / 2.0;
    let (first, second) = (reach(TEETH[0], TEETH[1]), reach(TEETH[2], TEETH[3]));
    let whole = MOTOR.0.hypot(MOTOR.1);
    let ahead = (second * second - first * first + whole * whole) / (2.0 * whole);
    let aside = (second * second - ahead * ahead).sqrt();
    let way = (MOTOR.0 / whole, MOTOR.1 / whole);
    (way.0 * ahead - way.1 * aside, way.1 * ahead + way.0 * aside)
}

/// The convex outline around circles.
fn hull(circles: &[(Flat, f64)]) -> Vec<Flat> {
    let reach = |angle: f64| {
        let far = circles.iter().map(|((x, z), r)| (x * angle.cos() + z * angle.sin() + r, (*x, *z), *r));
        far.fold((f64::MIN, (0.0, 0.0), 0.0), |a, b| if b.0 > a.0 { b } else { a })
    };
    (0..48)
        .map(|i| {
            let angle = f64::from(i) / 48.0 * TAU;
            let (_, (x, z), r) = reach(angle);
            (x + r * angle.cos(), z + r * angle.sin())
        })
        .collect()
}

fn gears(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let wheel = (axle, WHEEL);
    let motor = (axle + MOTOR.0, WHEEL + MOTOR.1);
    let middle = (axle + middle_axis().0, WHEEL + middle_axis().1);
    let toward = |from: Flat, to: Flat| (to.1 - from.1).atan2(to.0 - from.0);
    let place = |axis: Flat, y: f64| at(axis.0, y, axis.1);
    let steel = |name| part(name, Look::Bright, group);
    let gap = |teeth: usize| PI / teeth as f64;
    let first = toward(motor, middle);
    let pinion = [gear(motor, TEETH[0], first), Drawing::circle(motor, 14.1)];
    car.plate(steel("motor pinion"), Axis::Y, &pinion, -196.0, -162.0)?;
    let second = toward(middle, motor) + gap(TEETH[1]);
    let large = [gear(middle, TEETH[1], second), Drawing::circle(middle, 16.1)];
    car.plate(steel("middle gear"), Axis::Y, &large, -194.0, -164.0)?;
    let third = toward(middle, wheel);
    let small = [gear(middle, TEETH[2], third), Drawing::circle(middle, 16.1)];
    car.plate(steel("middle pinion"), Axis::Y, &small, -156.0, -104.0)?;
    car.rod(steel("middle shaft"), place(middle, -217.0), place(middle, -74.0), (16.0, 16.0))?;
    let last = toward(wheel, middle) + gap(TEETH[3]);
    let ring = [gear(wheel, TEETH[3], last), Drawing::circle(wheel, 52.0)];
    car.plate(steel("final gear"), Axis::Y, &ring, -152.0, -108.0)?;
    let cage = [
        (22.2, -205.0),
        (30.0, -205.0),
        (30.0, -161.0),
        (51.9, -155.0),
        (51.9, -90.0),
        (30.0, -84.0),
        (30.0, -72.0),
        (22.2, -72.0),
        (22.2, -80.0),
        (46.0, -94.0),
        (46.0, -149.0),
        (22.2, -160.5),
    ];
    car.spin(part("differential cage", Look::Cast, group), place(wheel, 0.0), Vec3::Y, &Drawing::sharp(&cage))?;
    car.rod(
        steel("differential pin"),
        at(wheel.0 - 45.0, -129.0, wheel.1),
        at(wheel.0 + 45.0, -129.0, wheel.1),
        (8.0, 8.0),
    )?;
    for side in [-1.0_f64, 1.0] {
        let bevel = [(15.1, side * 12.0), (34.0, side * 12.0), (24.0, side * 26.0), (15.1, side * 28.4)];
        car.spin(steel("side gear"), at(wheel.0, -129.0, wheel.1), Vec3::Y, &Drawing::sharp(&bevel))?;
    }
    for (axis, outer, inner, from) in [
        (wheel, 44.0, 30.1, -206.0),
        (wheel, 44.0, 30.1, -84.0),
        (middle, 32.0, 16.1, -216.0),
        (middle, 32.0, 16.1, -86.0),
    ] {
        car.tube(part("bearing", Look::Bright, group), place(axis, from), place(axis, from + 11.0), outer, inner)?;
    }
    // The case: a wall around all three axes and a cover on each side.
    let round = |more: f64| hull(&[(wheel, 104.0 + more), (middle, 86.0 + more), (motor, 52.0 + more)]);
    let cast = |name| part(name, Look::Cast, group);
    car.plate(cast("gear case"), Axis::Y, &[Drawing::sharp(&round(7.0)), Drawing::sharp(&round(0.0))], -222.5, -72.0)?;
    let cover = [Drawing::sharp(&round(12.0)), Drawing::circle(wheel, 24.0), Drawing::circle(motor, 34.5)];
    car.plate(cast("gear case cover"), Axis::Y, &cover, BETWEEN - 12.0, BETWEEN + 2.0)?;
    let cover = [Drawing::sharp(&round(12.0)), Drawing::circle(wheel, 24.0)];
    car.plate(cast("gear case cover"), Axis::Y, &cover, -232.0, -222.5)?;
    for (x, z) in round(10.0).into_iter().step_by(3) {
        car.bolt(part("bolt M8", Look::Steel, group), at(x, -232.0, z), -Vec3::Y, 8.0, 0.0)?;
    }
    Ok(())
}

fn inverter(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let (low, high) = (WHEEL + 200.0, WHEEL + 270.0);
    // Two feet stand on the housing of the motor, each on one of its smooth rings
    let motor = at(axle + MOTOR.0, 0.0, WHEEL + MOTOR.1);
    for (key, y, radius) in
        [("inverter foot", (164.0, 188.0), 118.1), ("inverter foot at the gears", (-46.0, -35.0), 120.1)]
    {
        car.made(part("inverter foot", Look::Cast, group), key, motor, |shapes| {
            let block = cube(shapes, (-40.0, y.0, 90.0), (40.0, y.1, low - motor.z))?;
            let ring = bar(shapes, at(0.0, y.0 - 5.0, 0.0), at(0.0, y.1 + 5.0, 0.0), radius)?;
            less(shapes, &block, &[ring])
        })?;
    }
    let (x, y) = ((axle - 40.0, axle + 250.0), 190.0);
    let cast = |name| part(name, Look::Cast, group);
    let outer = Drawing::rectangle((x.0, -y), (x.1, y), 24.0);
    let inner = Drawing::rectangle((x.0 + 6.0, -y + 6.0), (x.1 - 6.0, y - 6.0), 18.0);
    car.plate(cast("inverter floor"), Axis::Z, std::slice::from_ref(&outer), low, low + 8.0)?;
    car.plate(cast("inverter wall"), Axis::Z, &[outer.clone(), inner], low + 8.0, high)?;
    car.plate(cast("inverter lid"), Axis::Z, &[outer], high, high + 5.0)?;
    for i in 0..6 {
        let from = x.0 + 30.0 + 42.0 * f64::from(i);
        let rib = [Drawing::rectangle((from, -y + 26.0), (from + 14.0, y - 26.0), 6.9)];
        car.plate(cast("inverter rib"), Axis::Z, &rib, high + 5.0, high + 9.0)?;
    }
    for i in 0..3 {
        let from = -160.0 + 78.0 * f64::from(i);
        let module = [Drawing::rectangle((x.0 + 24.0, from), (x.0 + 130.0, from + 66.0), 5.0)];
        car.plate(part("power module", Look::Black, group), Axis::Z, &module, low + 8.0, low + 26.0)?;
        for pin in 0..3 {
            let from = (x.0 + 34.0 + 30.0 * f64::from(pin), from + 12.0);
            let tab = [Drawing::rectangle(from, (from.0 + 18.0, from.1 + 40.0), 2.0)];
            car.plate(part("power tab", Look::Copper, group), Axis::Z, &tab, low + 26.0, low + 28.0)?;
        }
    }
    let store = ((x.0 + 146.0, -160.0, low + 8.0), (x.1 - 24.0, 62.0, low + 46.0));
    car.block(part("link capacitor", Look::White, group), store.0, store.1)?;
    let board = [Drawing::rectangle((x.0 + 20.0, -164.0), (x.1 - 20.0, 150.0), 5.0)];
    car.plate(part("control board", Look::Board, group), Axis::Z, &board, low + 50.0, low + 51.6)?;
    for (dx, dy) in [(60.0, 130.0), (230.0, 130.0), (138.0, -150.0), (138.0, 50.0)] {
        let foot = at(x.0 + dx, dy, low + 8.0);
        car.rod(part("board post", Look::Bright, group), foot, foot + Vec3::Z * 42.0, (5.0, 5.0))?;
    }
    for (dx, dy, size) in
        [(60.0, -100.0, 14.0), (120.0, -40.0, 18.0), (190.0, 60.0, 12.0), (70.0, 80.0, 10.0), (200.0, -120.0, 9.0)]
    {
        let chip = [Drawing::rectangle((x.0 + dx - size, dy - size), (x.0 + dx + size, dy + size), 1.0)];
        car.plate(part("chip", Look::Black, group), Axis::Z, &chip, low + 51.6, low + 54.4)?;
    }
    for side in [-28.0, 28.0] {
        let socket = at(x.0 + 62.0 + side, y, low + 38.0);
        car.tube(part("high voltage socket", Look::HighVoltage, group), socket, socket + Vec3::Y * 26.0, 17.0, 8.1)?;
    }
    // Rubber mounts carry the unit on the subframe.
    for (x, y, reach) in [(axle - 305.0, -150.0, 201.4), (axle - 305.0, 150.0, 376.2), (axle + 405.0, 0.0, 176.2)] {
        let foot = at(x, y, 346.0);
        let ring = Drawing::soft(&[(9.0, 0.0), (34.0, 0.0), (28.0, 34.0), (9.0, 34.0)], 5.0);
        car.spin(part("rubber mount", Look::Rubber, group), foot, Vec3::Z, &ring)?;
        car.rod(part("mount bolt", Look::Steel, group), foot, foot + Vec3::Z * 52.0, (8.8, 8.8))?;
        let ahead = if x < axle { 1.0 } else { -1.0 };
        let (a, b) = (x - ahead * 26.0, x + ahead * reach);
        let arm =
            Drawing::Corners(vec![(a, y - 26.0, 20.0), (b, y - 18.0, 4.0), (b, y + 18.0, 4.0), (a, y + 26.0, 20.0)]);
        let hole = Drawing::circle((x, y), 9.0);
        car.plate(part("motor bracket", Look::Cast, group), Axis::Z, &[arm, hole], 380.0, 392.0)?;
        car.nut(part("nut M16", Look::Steel, group), foot + Vec3::Z * 46.0, Vec3::Z, 17.7, 6.0)?;
    }
    Ok(())
}

/// Flanges, joints, boots and shafts from the differential to the wheels.
fn shafts(car: &mut Car, axle: f64, group: u32) -> Result<()> {
    let place = |y: f64| at(axle, y, WHEEL);
    let steel = |name| part(name, Look::Steel, group);
    let bright = |name| part(name, Look::Bright, group);
    // The right one runs beside the motor.
    car.rod(steel("long output shaft"), place(-116.0), place(238.0), (15.0, 15.0))?;
    car.rod(steel("short output shaft"), place(-238.0), place(-142.0), (15.0, 15.0))?;
    car.tube(bright("shaft support"), place(222.0), place(236.0), 26.0, 15.2)?;
    for side in [-1.0_f64, 1.0] {
        let y = |place: f64| place * side;
        let joint = Drawing::soft(
            &[
                (0.0, y(238.5)),
                (40.0, y(238.5)),
                (46.0, y(250.0)),
                (46.0, y(300.0)),
                (18.0, y(300.0)),
                (18.0, y(262.0)),
                (0.0, y(262.0)),
            ],
            2.0,
        );
        car.spin(steel("inner joint"), place(0.0), Vec3::Y, &joint)?;
        let mut boot: Vec<Flat> = (0..=12)
            .map(|i| {
                let part = f64::from(i) / 12.0;
                (44.0 - 24.0 * part + if i % 2 == 0 { 0.0 } else { 5.0 }, y(300.2 + 90.0 * part))
            })
            .collect();
        boot.extend([(16.1, y(390.2)), (16.1, y(384.0)), (40.0, y(300.2))]);
        car.spin(part("inner boot", Look::Rubber, group), place(0.0), Vec3::Y, &Drawing::sharp(&boot))?;
        // It ends in a ball about the middle of the outer joint, flat at its far end
        let from = |more: f64| y(DRIVE_JOINT + more);
        let ball = 21.9;
        let shaft = vec![
            (0.0, y(262.5), 0.0),
            (16.0, y(262.5), 0.0),
            (16.0, from(-14.954), 0.0),
            (ball, from(-8.639), ball),
            (ball, from(7.915), ball),
            (16.6, from(14.29), 0.0),
            (0.0, from(14.29), 0.0),
        ];
        car.spin(bright("half shaft"), place(0.0), Vec3::Y, &Drawing::Corners(shaft))?;
        // The joint is open so wide that the half shaft can stand in it at an angle when the wheel is steered
        let room = ball + 0.3;
        let outer = Drawing::Corners(vec![
            (0.0, from(room), 0.0),
            (room, from(room), room),
            (room, from(0.0), 0.0),
            (34.5, from(-27.0), 1.5),
            (40.0, from(-27.0), 1.5),
            (40.0, from(17.0), 1.5),
            (15.0, from(29.0), 1.5),
            (15.0, y(826.0), 1.5),
            (0.0, y(826.0), 0.0),
        ]);
        car.spin(steel("outer joint"), place(0.0), Vec3::Y, &outer)?;
        let boot = [
            (20.0, 0.0),
            (27.0, 11.0),
            (24.0, 24.0),
            (32.0, 37.0),
            (28.0, 50.0),
            (36.0, 65.0),
            (32.0, 80.0),
            (39.0, 98.0),
            (39.0, 117.5),
            (35.0, 117.5),
            (16.1, 20.0),
            (16.1, 0.0),
        ];
        let boot: Vec<Flat> = boot.iter().map(|(r, at)| (*r, y(DRIVE_JOINT - 145.0 + *at))).collect();
        car.spin(part("outer boot", Look::Rubber, group), place(0.0), Vec3::Y, &Drawing::sharp(&boot))?;
    }
    Ok(())
}
