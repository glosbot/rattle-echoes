// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Cooling, heat pump, cables and control units.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{CROSS_TUBE, FLOOR, FRONT, MOTOR, PACK, RAIL, REAR, REAR_FLOOR, WHEEL};
use crate::shell::LOOM;
use crate::solids::{bar, less, one, push, walls};
use echoes_kernel::{Result, Shapes, Vec3};
use std::f64::consts::TAU;

/// The radiator: from the front to its rear face, half of its width, lower and upper end.
const RADIATOR: ((f64, f64), f64, (f64, f64)) = ((-698.0, -668.0), 334.0, (448.0, 748.0));
/// The front wall of the battery; the rear wall lies as far behind the cells.
const PORT: f64 = PACK.0 - 10.5;
const PORT_REAR: f64 = PACK.1 + 10.5;

/// The pumps stand so far from the middle, and the hoses from them to the motors run there.
const PUMPS: [f64; 2] = [32.0, 98.0];
/// Here the hoses from the battery come up to the heat exchanger.
const BELOW: [Flat; 2] = [(-500.0, 326.0), (-470.0, 288.0)];

fn part(name: &'static str, look: Look) -> Tag {
    tag(name, look, Stage::Cooling, 0)
}

fn path(points: &[(f64, f64, f64)]) -> Vec<Vec3> {
    points.iter().map(|(x, y, z)| at(*x, *y, *z)).collect()
}

/// Radiator, fans, heat pump and hoses.
pub fn cooling(car: &mut Car) -> Result<()> {
    let ((from, to), half, (low, high)) = RADIATOR;
    let rows = 20;
    let pitch = (high - low) / f64::from(rows);
    for i in 0..=rows {
        let z = low + pitch * f64::from(i);
        let tube = [Drawing::rectangle((from, z - 1.5), (to, z + 1.5), 1.4)];
        car.plate(part("radiator tube", Look::Frame), Axis::Y, &tube, -half, half)?;
    }
    // Between two tubes a folded sheet.
    let folds = 48;
    let (reach, thin) = (pitch / 2.0 - 1.6, 0.8);
    let zigzag = |shift: f64, back: bool| {
        (0..=folds).map(move |i| {
            let i = if back { folds - i } else { i };
            let y = (half - 2.0) * (2.0 * f64::from(i) / f64::from(folds) - 1.0);
            (y, if i % 2 == 0 { -reach } else { reach - thin } + shift)
        })
    };
    let fold: Vec<Flat> = zigzag(0.0, false).chain(zigzag(thin, true)).collect();
    for i in 0..rows {
        let z = low + pitch * (f64::from(i) + 0.5);
        let sheet = Drawing::sharp(&fold).shifted(0.0, z);
        car.plate(part("radiator fin", Look::Frame), Axis::X, &[sheet], from + 2.0, to - 2.0)?;
    }
    car.both(|car| {
        let (a, b) = ((from - 4.0, half, low - 8.0), (to + 4.0, half + 34.0, high + 8.0));
        car.soft(part("radiator tank", Look::Black), a, b, 6.0)?;
        let middle = at(-606.0, 168.0, (low + high) / 2.0);
        car.made(part("fan", Look::Black), "fan", middle, fan)?;
        car.rod(part("fan motor", Look::Steel), middle + Vec3::X * 16.0, middle + Vec3::X * 52.0, (36.0, 32.0))?;
        for angle in [0.25_f64, 0.75, 1.25, 1.75] {
            let way = at(0.0, (angle * TAU / 2.0).cos(), (angle * TAU / 2.0).sin());
            let root = middle + Vec3::X * 34.0;
            car.rod(part("fan strut", Look::Black), root + way * 34.7, root + way * 158.3, (5.0, 5.0))?;
        }
        let ring = [Drawing::circle((168.0, middle.z), 164.0), Drawing::circle((168.0, middle.z), 158.5)];
        car.plate(part("fan ring", Look::Black), Axis::X, &ring, -654.0, -564.0)?;
        // The radiator hangs between the rails and the uprights before them
        let (near, far) = ((from + 8.0, half + 34.0), -640.0);
        car.block(part("radiator bracket", Look::Frame), (near.0, near.1, 500.0), (far, RAIL.0.0, 530.0))?;
        car.block(part("radiator bracket", Look::Frame), (near.0, near.1, 690.0), (far, 470.0, 700.0))
    })?;
    let mut shroud = vec![Drawing::rectangle((-half, low - 4.0), (half, high + 4.0), 10.0)];
    shroud.extend([-168.0, 168.0].map(|y| Drawing::circle((y, (low + high) / 2.0), 150.0)));
    car.plate(part("fan shroud", Look::Black), Axis::X, &shroud, to, -654.0)?;
    heat_pump(car)?;
    hoses(car)
}

/// A hub with seven wings.
fn fan(shapes: &mut Shapes) -> Result<echoes_kernel::Body> {
    let mut bodies = vec![bar(shapes, at(-16.0, 0.0, 0.0), at(16.0, 0.0, 0.0), 42.0)?];
    for i in 0..7 {
        let turn = f64::from(i) / 7.0 * TAU;
        let (out, side) = (at(0.0, turn.cos(), turn.sin()), at(0.0, -turn.sin(), turn.cos()));
        let corner = |r: f64, s: f64, x: f64| out * r + side * s + Vec3::X * x;
        let ring = |lift: f64| {
            [
                corner(36.0, -14.0, -11.0 + lift),
                corner(150.0, -30.0, -9.0 + lift),
                corner(150.0, 34.0, 5.0 + lift),
                corner(36.0, 16.0, 9.0 + lift),
            ]
        };
        let points = [ring(0.0), ring(2.4)].concat();
        let mut faces = walls(4);
        // The wing is twisted: each side of it is made of two triangles.
        faces.retain(|face| face.len() == 4 && !(face.iter().all(|p| *p < 4) || face.iter().all(|p| *p >= 4)));
        faces.extend([vec![0, 2, 1], vec![0, 3, 2], vec![4, 5, 6], vec![4, 6, 7]]);
        bodies.push(crate::solids::flat(shapes, &points, &faces)?);
    }
    one(shapes, &bodies)
}

fn heat_pump(car: &mut Car) -> Result<()> {
    // The hoses from the battery come up through it, to the plates of the heat exchanger
    let mut tray = vec![Drawing::rectangle((-556.0, -RAIL.0.0), (-330.0, RAIL.0.0), 10.0)];
    tray.extend(BELOW.map(|(x, y)| Drawing::circle((x, y), 6.5)));
    car.plate(part("front carrier", Look::Frame), Axis::Z, &tray, 500.0, 504.0)?;
    let z = 504.0;
    // The compressor lies across, its feet on the carrier.
    let axis = (-470.0, 572.0);
    let place = |y: f64| at(axis.0, y, axis.1);
    let shell = Drawing::soft(
        &[
            (0.0, 40.0),
            (44.0, 40.0),
            (54.0, 56.0),
            (54.0, 150.0),
            (60.0, 152.0),
            (60.0, 170.0),
            (54.0, 172.0),
            (54.0, 236.0),
            (40.0, 250.0),
            (0.0, 250.0),
        ],
        3.0,
    );
    car.spin(part("compressor", Look::Cast), place(0.0), Vec3::Y, &shell)?;
    for y in [70.0, 206.0] {
        let foot = [Drawing::rectangle((axis.0 - 40.0, z), (axis.0 + 40.0, axis.1 - 54.05), 4.0)];
        car.plate(part("compressor foot", Look::Rubber), Axis::Y, &foot, y, y + 22.0)?;
    }
    for i in 0..12 {
        let y = 272.0 + 6.0 * f64::from(i);
        let sheet = [Drawing::rectangle((-546.0, z), (-452.0, 676.0), 14.0)];
        car.plate(part("heat exchanger plate", Look::Alloy), Axis::Y, &sheet, y, y + 5.6)?;
    }
    car.tube(part("refrigerant store", Look::Alloy), at(-376.0, 300.0, z), at(-376.0, 300.0, 690.0), 32.0, 29.0)?;
    let copper = |name| part(name, Look::Copper);
    car.hose(
        copper("refrigerant pipe"),
        &path(&[
            (-470.0, 160.0, 632.5),
            (-470.0, 160.0, 690.0),
            (-500.0, 240.0, 690.0),
            (-500.0, 240.0, 640.0),
            (-500.0, 271.9, 640.0),
        ]),
        6.0,
        12.0,
    )?;
    car.hose(
        copper("refrigerant pipe"),
        &path(&[(-470.0, 343.7, 640.0), (-470.0, 366.0, 640.0), (-376.0, 366.0, 640.0), (-376.0, 332.1, 640.0)]),
        6.0,
        9.0,
    )?;
    for (y, name) in PUMPS.map(|y| (y, "coolant pump")) {
        car.rod(part(name, Look::Black), at(-372.0, y, z), at(-372.0, y, z + 54.0), (27.0, 27.0))?;
        car.rod(part("pump motor", Look::Steel), at(-372.0, y, z + 54.0), at(-372.0, y, z + 104.0), (22.0, 20.0))?;
    }
    let block = ((-404.0, 160.0, z), (-340.0, 250.0, 620.0));
    car.soft(part("coolant valve block", Look::Black), block.0, block.1, 6.0)?;
    // The battery for 12 volts.
    let case = ((-548.0, -344.0, z), (-384.0, -84.0, 664.0));
    car.soft(part("12 V battery", Look::Plastic), case.0, case.1, 5.0)?;
    for y in [-310.0, -120.0] {
        car.rod(part("battery post", Look::Bright), at(-420.0, y, 664.0), at(-420.0, y, 682.0), (9.0, 8.0))?;
    }
    let strap = Drawing::sharp(&[
        (-556.0, z),
        (-549.0, z),
        (-549.0, 665.0),
        (-383.0, 665.0),
        (-383.0, z),
        (-376.0, z),
        (-376.0, 668.0),
        (-556.0, 668.0),
    ]);
    car.plate(part("battery strap", Look::Frame), Axis::Y, &[strap], -230.0, -200.0)?;
    car.soft(part("coolant bottle", Look::Black), (-560.0, 500.0, 640.0), (-440.0, 610.0, 820.0), 24.0)?;
    let shelf = [(440.0, 560.0), (446.0, 560.0), (446.0, 634.0), (600.0, 634.0), (600.0, 640.0), (440.0, 640.0)];
    car.plate(part("bottle bracket", Look::Frame), Axis::X, &[Drawing::sharp(&shelf)], -520.0, -480.0)?;
    car.rod(part("bottle cap", Look::Black), at(-500.0, 555.0, 820.0), at(-500.0, 555.0, 842.0), (22.0, 20.0))
}

fn hoses(car: &mut Car) -> Result<()> {
    let hose = part("coolant hose", Look::Coolant);
    let ahead = FRONT + MOTOR.0 - 118.1;
    let mut run = |points: &[(f64, f64, f64)]| car.hose(hose, &path(points), 11.0, 34.0);
    for (x, y) in BELOW {
        run(&[(x, y, 503.9), (x, y, 430.0), (x + 70.0, y, 365.0), (PORT, y, 365.0)])?;
    }
    for y in PUMPS {
        run(&[(-344.9, y, 540.0), (-250.0, y, 540.0), (-190.0, y, 480.0), (ahead, y, 480.0)])?;
        let back = REAR + MOTOR.0 - 118.1;
        run(&[(PORT_REAR, y, 365.0), (2_790.0, y, 365.0), (2_900.0, y, 480.0), (back, y, 480.0)])?;
    }
    // From the radiator to the plates of the heat exchanger.
    for (z, end) in [(474.0, 600.0), (720.0, 650.0)] {
        let (tank, out, plates) = (352.0, 395.0, 343.7);
        run(&[
            (-663.5, tank, z),
            (-620.0, tank, z),
            (-600.0, tank, end),
            (-545.0, out, end),
            (-505.0, out, end),
            (-505.0, plates, end),
        ])?;
    }
    Ok(())
}

/// A plate that hangs from the cross tube behind the dash: its outline in the side view, and its two sides.
fn hanger(car: &mut Car, name: &'static str, outline: &[Flat], (from, to): (f64, f64)) -> Result<()> {
    car.shape(tag(name, Look::Frame, Stage::Harness, 0), |shapes| {
        let plate = push(shapes, Axis::Y, &[Drawing::sharp(outline)], from, to)?;
        let (x, z, radius) = CROSS_TUBE;
        let tube = bar(shapes, at(x, from - 5.0, z), at(x, to + 5.0, z), radius + 0.05)?;
        less(shapes, &plate, &[tube])
    })
}

/// Cables of high and low voltage and what they join.
pub fn harness(car: &mut Car) -> Result<()> {
    let orange = tag("high voltage cable", Look::HighVoltage, Stage::Harness, 0);
    for side in [-28.0, 28.0] {
        let y = 262.0 - side * 0.5;
        let z = WHEEL + 238.0;
        let x = FRONT + 22.0 + side;
        let front = [(x, 190.1, z), (x, y, z), (400.0, y, 640.0), (560.0, y, 388.0), (PORT, y, 388.0)];
        car.hose(orange, &path(&front), 16.0, 24.0)?;
        let y = 262.0 + side * 0.5;
        let x = REAR + 22.0 + side;
        let rear = [(x, 190.1, z), (x, y, z), (2_880.0, y, 640.0), (2_600.0, y, 388.0), (PORT_REAR, y, 388.0)];
        car.hose(orange, &path(&rear), 16.0, 24.0)?;
    }
    let black = |name| tag(name, Look::Black, Stage::Harness, 0);
    let loom = black("cable loom");
    let floor = FLOOR.1;
    // Along both sills, through the wall, to the lamps, over the dash and to the rear.
    car.both(|car| {
        car.hose(
            loom,
            &path(&[(720.0, 640.0, 904.0), (720.0, 700.0, floor + 7.1), (2_440.0, 700.0, floor + 7.1)]),
            14.0,
            30.0,
        )?;
        car.hose(
            loom,
            &path(&[(479.9, 500.0, 990.0), (200.0, 500.0, 990.0), (-400.0, 500.0, 940.0), (-620.8, 495.0, 900.0)]),
            12.0,
            30.0,
        )?;
        car.hose(
            loom,
            &path(&[
                (2_712.0, 428.0, LOOM.1),
                (LOOM.0, 428.0, LOOM.1),
                (LOOM.0, 640.0, LOOM.1),
                (LOOM.0, 640.0, 880.0),
            ]),
            12.0,
            14.0,
        )?;
        car.soft(black("zone controller"), (690.0, 560.0, 905.0), (850.0, 680.0, 945.0), 5.0)?;
        let holder = [(650.0, 945.0), (740.0, 945.0), (740.0, 951.0), (668.0, 990.0), (650.0, 990.0)];
        hanger(car, "controller bracket", &holder, (600.0, 640.0))
    })?;
    // The loom lies on the cross tube, and the computer hangs from it
    let (tube, top) = (CROSS_TUBE.0, CROSS_TUBE.1 + CROSS_TUBE.2 + 8.05);
    car.hose(loom, &path(&[(tube, -620.0, top), (tube, 620.0, top)]), 16.0, 20.0)?;
    for y in [85.0, 283.0] {
        let holder = [(650.0, 850.0), (700.0, 850.0), (660.0, 985.0), (624.0, 985.0)];
        hanger(car, "computer bracket", &holder, (y, y + 8.0))?;
    }
    let alloy = |name| tag(name, Look::Cast, Stage::Harness, 0);
    car.soft(alloy("main computer"), (640.0, 60.0, 800.0), (812.0, 330.0, 850.0), 6.0)?;
    for i in 0..11 {
        let y = 74.0 + 22.0 * f64::from(i);
        let rib = [Drawing::rectangle((652.0, y), (800.0, y + 8.0), 3.0)];
        car.plate(alloy("computer rib"), Axis::Z, &rib, 850.0, 862.0)?;
    }
    car.soft(alloy("charger"), (2_740.0, -340.0, 580.0), (3_000.0, -40.0, 645.0), 8.0)?;
    for i in 0..9 {
        let y = -322.0 + 30.0 * f64::from(i);
        let rib = [Drawing::rectangle((2_756.0, y), (2_984.0, y + 12.0), 4.0)];
        car.plate(alloy("charger rib"), Axis::Z, &rib, 645.0, 654.0)?;
    }
    // Two brackets hold it at the cross member before it, two posts at the floor over it
    for (y, post) in [(-300.0, -301.0), (-110.0, -91.0)] {
        car.block(alloy("charger bracket"), (2_726.0, y, 600.0), (2_740.0, y + 30.0, 700.0))?;
        car.rod(alloy("charger post"), at(2_960.0, post, 645.0), at(2_960.0, post, REAR_FLOOR.0), (6.0, 6.0))?;
    }
    Ok(())
}
