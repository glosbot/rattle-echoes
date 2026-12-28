// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two boots with their linings, the covers under the bonnet, and the charge port.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{eaves, whole};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::cut_of;
use crate::pillars::beyond_tail;
use crate::plan::{CHARGE_DOOR, RAIL_ENDS, REAR_FLOOR, TUB};
use crate::shell::{HINGES, SIDE_PANEL, SIDE_SHELF, TAIL_SIDE, TAIL_SILL, UPPER, WALL, boot_front};
use crate::skin::{FACE, body, ease, meet, panel, ray, shell};
use crate::solids::{less, one, push, round};
use crate::windows::glass_end;
use echoes_kernel::{Result, Vec3};

/// The two boots and the charge port.
pub fn build(car: &mut Car) -> Result<()> {
    front(car)?;
    around(car)?;
    rear(car)?;
    lining(car)?;
    well(car)?;
    charge_port(car)
}

fn ahead(name: &'static str, look: Look) -> Tag {
    tag(name, look, Stage::Cabin, 1)
}

fn behind(name: &'static str, look: Look) -> Tag {
    tag(name, look, Stage::Cabin, 2)
}

/// The outline of the front boot, larger by `more`.
fn tub(more: f64, soft: f64) -> Drawing {
    let ((from, to), half, _) = TUB;
    Drawing::rectangle((from - more, -half - more), (to + more, half + more), soft)
}

/// The boot in front hangs between the towers of the springs.
fn front(car: &mut Car) -> Result<()> {
    let (_, half, (low, high)) = TUB;
    car.shape(ahead("front boot", Look::Black), |shapes| {
        let wall = push(shapes, Axis::Z, &[tub(0.0, 60.0), tub(-3.0, 57.0)], low, high)?;
        let floor = push(shapes, Axis::Z, &[tub(-1.0, 59.0)], low, low + 3.0)?;
        let rim = push(shapes, Axis::Z, &[tub(40.0, 100.0), tub(-3.0, 57.0)], high - 3.0, high)?;
        one(shapes, &[wall, floor, rim])
    })?;
    car.plate(ahead("front boot seal", Look::Rubber), Axis::Z, &[tub(20.0, 80.0), tub(10.0, 70.0)], high, high + 14.0)?;
    car.plate(ahead("front boot carpet", Look::Carpet), Axis::Z, &[tub(-3.2, 56.8)], low + 3.0, low + 9.0)?;
    car.both(|car| {
        for x in [-80.0, 80.0] {
            let plate = [Drawing::rectangle((x - 20.0, 780.0), (x + 20.0, 870.0), 6.0)];
            car.plate(ahead("front boot mount", Look::Frame), Axis::Y, &plate, half, SIDE_PANEL.1)?;
        }
        Ok(())
    })
}

/// Dark covers under the bonnet, all around the front boot: to the lamps, to the wings and to the front wall.
fn around(car: &mut Car) -> Result<()> {
    let low = TUB.2.1;
    let high = low + 2.5;
    let (first, second, end, hinge) = (-596.0, 220.0, WALL - 0.2, HINGES.0 - 0.3);
    let tag = ahead("front boot cover", Look::Black);
    let flat = |point: Vec3| (point.x, point.y);
    // Before the boot it ends at the rear wall of the lamps, with a window for the lock of the bonnet
    let mut front: Vec<Flat> = (0..=48)
        .map(|i| meet(body, &FACE.around(first + 10.0, f64::from(i) / 48.0, high), -40.4).map(flat))
        .collect::<Result<_>>()?;
    front.retain(|(x, _)| *x < first - 1.0);
    let corner = front.iter().fold(0.0_f64, |most, (_, y)| most.max(y.abs()));
    front.insert(0, (first - 0.5, corner));
    front.push((first - 0.5, -corner));
    let side = |x: f64, level: f64| meet(body, &ray(at(x, 600.0, high), Vec3::Y), level).map(flat);
    let window = Drawing::rectangle((-676.0, -54.0), (-612.0, 54.0), 10.0);
    car.plate(tag, Axis::Z, &[Drawing::sharp(&front), window], low, high)?;
    let along = |from: f64, to: f64, level: f64| -> Result<Vec<Flat>> {
        (0..=24).map(|i| side(from + (to - from) * f64::from(i) / 24.0, level)).collect()
    };
    // At the lamps it stays behind their wall
    let mut wings = along(first, -540.0, -40.4)?;
    wings.extend(along(-532.0, second, -2.4)?);
    let shoulders = along(second + 0.5, hinge, -8.5)?;
    car.both(|car| {
        car.shape(tag, |shapes| {
            let outline = [(second, 440.0), (first, 440.0)].into_iter().chain(wings.iter().copied());
            let plate = push(shapes, Axis::Z, &[Drawing::sharp(&outline.collect::<Vec<Flat>>())], low, high)?;
            let tub = push(shapes, Axis::Z, &[tub(20.3, 80.3)], low - 5.0, high + 5.0)?;
            less(shapes, &plate, &[tub])
        })?;
        // Flat clips hold two of them at once
        for (x, y) in [(first, 580.0), (first, 760.0), (second, 540.0), (second, 720.0), (second, 880.0)] {
            car.rod(ahead("cover clip", Look::Black), at(x, y, high), at(x, y, high + 3.0), (10.0, 8.0))?;
        }
        Ok(())
    })?;
    // Behind the boot it lies against the front wall and against both hinge pillars, with slots for the brackets of the
    // struts of the bonnet
    car.shape(tag, |shapes| {
        let inner = HINGES.1 + 0.3;
        let half: Vec<Flat> = shoulders.iter().copied().chain([(hinge, inner), (end, inner)]).collect();
        let left = half.iter().rev().map(|(x, y)| (*x, -y));
        let plate = [Drawing::sharp(&half.iter().copied().chain(left).collect::<Vec<Flat>>())];
        let plate = push(shapes, Axis::Z, &plate, low, high)?;
        let mut knives = vec![push(shapes, Axis::Z, &[tub(20.3, 80.3)], low - 5.0, high + 5.0)?];
        for hand in [1.0, -1.0] {
            let y = hand * (UPPER.0.1 + 2.0);
            let slot = [Drawing::rectangle((345.0, y - 4.0), (399.0, y + 4.0), 2.0)];
            knives.push(push(shapes, Axis::Z, &slot, low - 5.0, high + 5.0)?);
        }
        less(shapes, &plate, &knives)
    })
}

/// The floor of the boot lies on blocks of foam and closes the space over the rear floor.
fn rear(car: &mut Car) -> Result<()> {
    let end = RAIL_ENDS.1;
    let (floor, board) = (REAR_FLOOR.1, REAR_FLOOR.1 + 24.0);
    let (front, side) = (2_726.0, SIDE_PANEL.0 - 4.0);
    let plate = Drawing::rectangle((front, -side + 0.2), (end - 4.0, side - 0.2), 4.0);
    car.plate(behind("boot floor", Look::Carpet), Axis::Z, &[plate], board, board + 12.0)?;
    let strip = ((front, -412.0, floor), (front + 16.0, 412.0, board));
    car.block(behind("floor support", Look::Foam), strip.0, strip.1)?;
    car.both(|car| {
        for x in [2_900.0, 3_440.0, end - 33.5] {
            car.block(behind("floor support", Look::Foam), (x, 60.0, floor), (x + 29.0, 330.0, board))?;
        }
        Ok(())
    })
}

/// The linings of the boot: both sides, shelves over the wheel houses, the rear end and the sill under the tailgate.
fn lining(car: &mut Car) -> Result<()> {
    let end = RAIL_ENDS.1;
    let (low, shelf) = (REAR_FLOOR.1 + 36.0, SIDE_SHELF.1);
    let (front, side, upper) = (boot_front(shelf) + 4.0, SIDE_PANEL.0, TAIL_SIDE - 3.5);
    let tail = beyond_tail(&mut car.shapes, 0.3)?;
    let look = |name| behind(name, Look::Trim);
    car.both(|car| {
        let wall = [Drawing::sharp(&[
            (boot_front(low), low),
            (end - 4.0, low),
            (end - 4.0, shelf),
            (boot_front(shelf), shelf),
        ])];
        car.plate(look("boot side"), Axis::Y, &wall, side - 4.0, side)?;
        car.shape(look("boot shelf"), |shapes| {
            let plate = Drawing::rectangle((front, side - 4.0), (3_945.0, upper), 0.0);
            let plate = push(shapes, Axis::Z, &[plate], shelf, shelf + 3.0)?;
            less(shapes, &plate, std::slice::from_ref(&tail))
        })?;
        car.shape(look("boot side upper"), |shapes| {
            let plate = Drawing::rectangle((front, shelf + 3.0), (3_940.0, 1_150.0), 0.0);
            let plate = push(shapes, Axis::Y, &[plate], upper - 4.0, upper)?;
            less(shapes, &plate, std::slice::from_ref(&tail))
        })?;
        // From its upper edge a ledge goes on to the foot of the window
        car.shape(look("window ledge"), |shapes| {
            let slope = [(upper - 4.0, 1_150.0), (upper, 1_150.0), (905.0, 1_268.0), (902.0, 1_271.0)];
            let ledge = push(shapes, Axis::X, &[Drawing::sharp(&slope)], front - 31.0, 3_795.0)?;
            let rays = |u: f64, v: f64| ray(at(front - 51.0 + 1_131.0 * u, 600.0, 1_130.0 + 170.0 * v), Vec3::Y);
            let beyond = panel(shapes, whole, (90.0, -34.0), &[], &rays)?;
            less(shapes, &ledge, &[beyond])
        })?;
        // From the last window to the cover of the end pillar the panel has a lining of cloth. It begins at the pane and
        // goes in behind the edge of that cover
        let last = |z: f64| 3_756.0 + 0.1 * (1_650.0 - z);
        car.shape(Tag { look: Look::Cloth, ..look("quarter lining") }, |shapes| {
            let first = |z: f64| glass_end(z) + 1.0;
            let rays = |u: f64, v: f64| {
                let bottom = 1_215.0;
                let z = bottom + (eaves(3_600.0) - 42.0 - bottom) * v;
                ray(at(first(z) + (last(z) - first(z)) * u, 500.0, z), Vec3::Y)
            };
            let level = |face: f64| move |u: f64, v: f64| face - (34.3 - 12.0 * ease(v, 0.6, 1.0)) * ease(u, 0.02, 0.4);
            let made = shell(shapes, whole, (&level(-8.7), &level(-11.7)), (&[], &[]), &rays)?;
            let under =
                [(700.0, 1_100.0), (868.5, 1_100.0), (868.5, 1_246.8), (upper - 4.0, 1_150.5), (700.0, 1_150.5)];
            let under = push(shapes, Axis::X, &[Drawing::sharp(&under)], 3_400.0, 3_900.0)?;
            less(shapes, &made, &[under])
        })?;
        // Black foam closes the hollow behind it, which would be seen through the seam of the tailgate
        car.shape(Tag { look: Look::Black, ..look("quarter foam") }, |shapes| {
            let top = eaves(3_600.0) - 42.0;
            let rays = |u: f64, v: f64| {
                let z = 1_160.0 + (top - 1_160.0) * v;
                ray(at(last(z) + 1.0 + 12.0 * u, 500.0, z), Vec3::Y)
            };
            let inner = |_: f64, v: f64| -40.0 + 16.0 * ease(v, 0.6, 1.0);
            shell(shapes, whole, (&|_, _| -2.3, &inner), (&[], &[]), &rays)
        })?;
        // A cushion closes the corner between the bench and the side of the car
        let cushion = Tag { look: Look::Leather, ..look("bench side cushion") };
        car.shape(cushion, |shapes| {
            let (end, low) = (front - 0.3, shelf + 0.3);
            let plan = [(end, 609.0), (end, upper), (end - 125.5, upper), (end - 125.5, 701.0)];
            let block = push(shapes, Axis::Z, &[Drawing::sharp(&plan)], low, 1_147.0)?;
            round(shapes, &block, 14.0, |middle| middle.z > low + 1.0)
        })?;
        car.shape(look("boot corner"), |shapes| {
            let plate = Drawing::rectangle((side, TAIL_SILL.1 + 3.0), (TAIL_SIDE - 0.3, shelf - 0.2), 0.0);
            let plate = push(shapes, Axis::X, &[plate], end + 3.0, end + 6.0)?;
            less(shapes, &plate, std::slice::from_ref(&tail))
        })?;
        let eye = at(3_060.0, side - 4.0, 800.0);
        let way = [eye, eye - Vec3::Y * 26.0, eye + at(50.0, -26.0, 0.0), eye + Vec3::X * 50.0];
        car.hose(behind("load ring", Look::Bright), &way, 4.0, 10.0)
    })?;
    let wall = [Drawing::rectangle((-side + 4.2, low), (side - 4.2, TAIL_SILL.1), 0.0)];
    car.plate(look("boot end"), Axis::X, &wall, end - 4.0, end)?;
    car.shape(look("load sill"), |shapes| {
        let half = [(end - 4.0, side - 4.2), (end + 3.3, side - 4.2), (end + 3.3, 655.0), (4_060.0, 655.0)];
        let left = half.iter().rev().map(|(x, y)| (*x, -y));
        let plate = [Drawing::sharp(&half.iter().copied().chain(left).collect::<Vec<Flat>>())];
        let plate = push(shapes, Axis::Z, &plate, TAIL_SILL.1, TAIL_SILL.1 + 3.0)?;
        less(shapes, &plate, std::slice::from_ref(&tail))
    })
}

/// In the well of the floor lie the cable and the tools.
fn well(car: &mut Car) -> Result<()> {
    let well = 503.0;
    for i in 0..6 {
        let z = well + 8.6 + 17.1 * f64::from(i);
        let ring = Drawing::circle((118.0 + 1.5 * f64::from(i % 2), 0.0), 8.5);
        car.spin(behind("charging cable", Look::HighVoltage), at(3_700.0, -190.0, z), Vec3::Z, &ring)?;
    }
    let mut lay = |name, look, low: Flat, high: Flat, (from, to): Flat, soft: f64| {
        car.soft(behind(name, look), (low.0, low.1, well + from), (high.0, high.1, well + to), soft)
    };
    lay("charging plug", Look::Black, (3_640.0, -216.0), (3_760.0, -164.0), (0.1, 60.0), 12.0)?;
    lay("tool box", Look::Accent, (3_540.0, 20.0), (3_860.0, 200.0), (0.1, 130.0), 12.0)?;
    lay("tool box handle", Look::Black, (3_640.0, 100.0), (3_760.0, 120.0), (130.1, 148.0), 5.0)?;
    lay("air pump", Look::Black, (3_560.0, 230.0), (3_820.0, 340.0), (0.1, 110.0), 14.0)
}

fn charge_port(car: &mut Car) -> Result<()> {
    let part = |name, look| tag(name, look, Stage::Harness, 1);
    let ((x0, z0), (x1, z1)) = CHARGE_DOOR;
    let (x, z) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    let skin = meet(body, &ray(at(x, -600.0, z), -Vec3::Y), 0.0)?.y;
    let outline = |more: f64| Drawing::rectangle((x0 + more, z0 + more), (x1 - more, z1 - more), 20.0);
    let rays =
        |u: f64, v: f64| ray(at(x0 - 30.0 + (x1 - x0 + 40.0) * u, -600.0, z0 - 30.0 + (z1 - z0 + 40.0) * v), -Vec3::Y);
    let zone = (-1_100.0, -700.0);
    car.shape(part("charge port", Look::Black), |shapes| {
        let wall = push(shapes, Axis::Y, &[outline(3.0), outline(6.0)], skin + 14.0, skin + 60.0)?;
        let back = push(shapes, Axis::Y, &[outline(3.0)], skin + 58.0, skin + 64.0)?;
        // Its flange lies behind the wing, before the port and under it
        let flange = Drawing::rectangle((x0 - 12.0, z0 - 12.0), (x1 - 12.0, z1 - 20.0), 4.0);
        let flange = cut_of(shapes, body, (-2.3, -20.0), &rays, Axis::Y, &[flange], zone)?;
        let room = push(
            shapes,
            Axis::Y,
            &[Drawing::rectangle((x0 + 5.0, z0 + 5.0), (x1 + 20.0, z1 + 20.0), 16.0)],
            skin - 30.0,
            skin + 40.0,
        )?;
        let flange = less(shapes, &flange, &[room])?;
        one(shapes, &[wall, back, flange])
    })?;
    car.shape(part("charge door hinge", Look::Zinc), |shapes| {
        let hinge = Drawing::rectangle((x0 + 6.2, z - 25.0), (x0 + 14.0, z + 25.0), 2.0);
        cut_of(shapes, body, (-2.3, -24.0), &rays, Axis::Y, &[hinge], zone)
    })?;
    let place = |dx: f64, dz: f64, y: f64| at(x + dx, y, z + dz);
    let deep = skin + 57.8;
    car.tube(part("charge socket", Look::White), place(0.0, 18.0, deep), place(0.0, 18.0, deep - 26.0), 27.0, 23.5)?;
    for (dx, dz) in [(-9.0, 24.0), (9.0, 24.0), (-13.0, 12.0), (13.0, 12.0), (0.0, 8.0)] {
        car.rod(part("contact", Look::Copper), place(dx, dz, deep), place(dx, dz, deep - 22.0), (3.0, 3.0))?;
    }
    for dx in [-15.0, 15.0] {
        car.tube(
            part("fast charge socket", Look::White),
            place(dx, -30.0, deep),
            place(dx, -30.0, deep - 26.0),
            13.0,
            9.5,
        )?;
        car.rod(part("contact", Look::Copper), place(dx, -30.0, deep), place(dx, -30.0, deep - 22.0), (4.5, 4.5))?;
    }
    Ok(())
}
