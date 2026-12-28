// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The battery: a flat tray under the floor, its cooling plate, the cells in modules, busbars, electronics and lid.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{CELL, CELLS, FLOOR as UNDERBODY, MODULE_ROWS, PACK, PACK_HALF, PACK_HEIGHT};
use echoes_kernel::{Result, Vec3};

/// The upper face of the floor of the tray.
const FLOOR: f64 = PACK_HEIGHT.0 + 4.0;
/// The cells stand here, on the cooling plate.
const STAND: f64 = FLOOR + 14.0;
/// The upper end of the cells.
const HEAD: f64 = STAND + CELL.1;
/// The lower face of the lid.
const LID: f64 = PACK_HEIGHT.1 - 3.0;
/// The thickness of the walls of the tray.
const WALL: f64 = 10.0;
/// From cell to cell in a row.
const PITCH: f64 = 48.5;

/// The length that a module takes.
fn module() -> f64 {
    (PACK.1 - PACK.0) / MODULE_ROWS as f64
}

/// The middles of all modules, with their numbers from 1.
fn modules() -> Vec<(u32, f64, f64)> {
    let place = |i: usize, side: f64| (PACK.0 + module() * (i as f64 + 0.5), side * (PACK_HALF + WALL / 2.0) / 2.0);
    let pair = |i: usize| [-1.0, 1.0].map(|side| place(i, side));
    (1..).zip((0..MODULE_ROWS).flat_map(pair)).map(|(number, (x, y))| (number, x, y)).collect()
}

/// The places of the cells in a module, from its middle: rows that stand in the gaps of their neighbours.
fn cells() -> Vec<Flat> {
    let (rows, count) = CELLS;
    let step = PITCH * 0.75_f64.sqrt();
    let place = |i: usize, j: usize| {
        let shift = if i.is_multiple_of(2) { -0.25 } else { 0.25 };
        ((i as f64 - (rows - 1) as f64 / 2.0) * step, (j as f64 - (count - 1) as f64 / 2.0 + shift) * PITCH)
    };
    (0..rows).flat_map(|i| (0..count).map(move |j| place(i, j))).collect()
}

/// Tray, cooling plate and shield.
pub fn tray(car: &mut Car) -> Result<()> {
    let part = |name, look, group| tag(name, look, Stage::Tray, group);
    let alloy = |name| part(name, Look::Alloy, 0);
    let (from, to) = (PACK.0 - WALL, PACK.1 + WALL);
    let half = PACK_HALF + WALL;
    let edge = Drawing::rectangle((from - 34.0, -half - 34.0), (to + 34.0, half + 34.0), 20.0);
    car.plate(part("battery shield", Look::Frame, 0), Axis::Z, &[edge], PACK_HEIGHT.0 - 8.0, PACK_HEIGHT.0)?;
    let floor = Drawing::rectangle((from, -half), (to, half), 12.0);
    car.plate(alloy("tray floor"), Axis::Z, &[floor], PACK_HEIGHT.0, FLOOR)?;
    let outer = Drawing::rectangle((from, -half), (to, half), 12.0);
    let inner = Drawing::rectangle((PACK.0, -PACK_HALF), (PACK.1, PACK_HALF), 4.0);
    car.plate(alloy("tray wall"), Axis::Z, &[outer.clone(), inner], FLOOR, LID - 2.0)?;
    let flange = Drawing::rectangle((from - 34.0, -half - 34.0), (to + 34.0, half + 34.0), 20.0);
    let around = Drawing::rectangle((from - 0.2, -half - 0.2), (to + 0.2, half + 0.2), 12.0);
    let bolts = rim(from - 17.0, to + 17.0, half + 17.0);
    let mut drawings = vec![flange, around];
    drawings.extend(bolts.iter().map(|at| Drawing::circle(*at, 5.5)));
    car.plate(alloy("tray flange"), Axis::Z, &drawings, LID - 18.0, LID - 2.0)?;
    let mut seal = vec![Drawing::rectangle((from - 6.0, -half - 6.0), (to + 6.0, half + 6.0), 16.0)];
    seal.push(Drawing::rectangle((from + 2.0, -half + 2.0), (to - 2.0, half - 2.0), 10.0));
    car.plate(part("battery seal", Look::Rubber, 0), Axis::Z, &seal, LID - 2.0, LID)?;
    // The cooling plate has a feed and a return at the front.
    let cold = Drawing::rectangle((PACK.0 + 2.0, -PACK_HALF + 2.0), (PACK.1 - 2.0, PACK_HALF - 2.0), 6.0);
    car.plate(part("cooling plate", Look::Alloy, 0), Axis::Z, &[cold], FLOOR, FLOOR + 10.0)?;
    let pad = Drawing::rectangle((PACK.0 + 4.0, -PACK_HALF + 4.0), (PACK.1 - 4.0, PACK_HALF - 4.0), 6.0);
    car.plate(part("heat conducting pad", Look::Pad, 0), Axis::Z, &[pad], FLOOR + 10.0, STAND)?;
    for i in 1..MODULE_ROWS {
        let x = PACK.0 + module() * i as f64;
        car.block(alloy("tray cross wall"), (x - 4.0, -PACK_HALF, STAND), (x + 4.0, PACK_HALF, LID - 10.0))?;
    }
    for i in 0..MODULE_ROWS {
        let x = PACK.0 + module() * i as f64;
        car.block(alloy("tray middle wall"), (x + 4.0, -4.0, STAND), (x + module() - 4.0, 4.0, LID - 10.0))?;
    }
    for side in [-1.0_f64, 1.0] {
        for (name, x) in [("battery mount front", 700.0), ("battery mount", 1_540.0), ("battery mount rear", 2_380.0)] {
            let (a, b) = (side * (half + 34.0), side * (half + 74.0));
            let outline = [Drawing::rectangle((x - 60.0, a.min(b)), (x + 60.0, a.max(b)), 8.0)];
            car.plate(alloy(name), Axis::Z, &outline, LID - 18.0, LID - 2.0)?;
            // A sleeve on it reaches up to the sill
            let foot = at(x, (a + b) / 2.0, LID - 2.0);
            car.rod(alloy("battery mount sleeve"), foot, at(foot.x, foot.y, UNDERBODY.0), (14.0, 14.0))?;
        }
    }
    Ok(())
}

/// The places of the bolts around the lid.
fn rim(from: f64, to: f64, half: f64) -> Vec<Flat> {
    let along = (0..15).flat_map(|i| {
        let x = from + 40.0 + (to - from - 80.0) * f64::from(i) / 14.0;
        [(x, -half), (x, half)]
    });
    let across = (0..11).flat_map(|i| {
        let y = (half - 60.0) * (f64::from(i) / 5.0 - 1.0);
        [(from, y), (to, y)]
    });
    along.chain(across).collect()
}

/// The cells and the plates that hold them.
pub fn fill(car: &mut Car) -> Result<()> {
    let (radius, tall) = (CELL.0 / 2.0, CELL.1);
    let can = Drawing::sharp(&[
        (0.0, 0.0),
        (radius - 1.5, 0.0),
        (radius, 1.5),
        (radius, tall - 7.0),
        (radius - 1.2, tall - 6.0),
        (radius - 1.2, tall - 5.0),
        (radius, tall - 4.0),
        (radius, tall - 2.0),
        (radius - 1.0, tall - 1.0),
        (9.0, tall - 1.0),
        (9.0, tall),
        (0.0, tall),
    ]);
    for (group, x, y) in modules() {
        let part = |name, look| tag(name, look, Stage::Cells, group);
        for (dx, dy) in cells() {
            car.spin(part("battery cell", Look::Can), at(x + dx, y + dy, STAND), Vec3::Z, &can)?;
        }
        for z in [STAND + 8.0, HEAD - 16.0] {
            let mut holder = vec![Drawing::rectangle((x - 137.0, y - 334.0), (x + 137.0, y + 334.0), 6.0)];
            holder.extend(cells().iter().map(|(dx, dy)| Drawing::circle((x + dx, y + dy), radius + 0.3)));
            car.plate(part("cell holder", Look::Plastic), Axis::Z, &holder, z, z + 6.0)?;
        }
    }
    Ok(())
}

/// Busbars, electronics, lid and bolts.
pub fn close(car: &mut Car) -> Result<()> {
    let part = |name, look, group| tag(name, look, Stage::Lid, group);
    let rows = CELLS.0;
    let step = PITCH * 0.75_f64.sqrt();
    let wide = CELLS.1 as f64 * PITCH / 2.0;
    for (group, x, y) in modules() {
        let bar = |car: &mut Car, i: usize, tag: Tag| {
            let from = x + (i as f64 - rows as f64 / 2.0) * step - 15.0;
            let (from, to) = (from.max(x - 136.0), (from + 30.0).min(x + 136.0));
            let outline = [Drawing::rectangle((from, y - wide), (to, y + wide), 5.0)];
            car.plate(tag, Axis::Z, &outline, HEAD, HEAD + 2.0)
        };
        for i in 0..=rows {
            bar(car, i, part("busbar", if i % 2 == 0 { Look::Copper } else { Look::Alloy }, group))?;
        }
        let board = [Drawing::rectangle((x - 40.0, y - 60.0), (x + 40.0, y + 60.0), 4.0)];
        car.plate(part("cell monitor board", Look::Board, group), Axis::Z, &board, HEAD + 4.0, HEAD + 5.6)?;
        for (dx, dy, size) in [(-18.0, -30.0, 9.0), (-18.0, 8.0, 9.0), (18.0, -10.0, 7.0), (16.0, 36.0, 6.0)] {
            let (low, high) = ((x + dx - size, y + dy - size), (x + dx + size, y + dy + size));
            let chip = [Drawing::rectangle(low, high, 0.8)];
            car.plate(part("chip", Look::Black, group), Axis::Z, &chip, HEAD + 5.6, HEAD + 7.6)?;
        }
        let plug = ((x + 26.0, y - 52.0, HEAD + 5.6), (x + 36.0, y - 30.0, HEAD + 12.0));
        car.block(part("plug", Look::White, group), plug.0, plug.1)?;
        for (dx, dy) in [(-34.0, -54.0), (34.0, 54.0)] {
            car.tube(
                part("board stand", Look::Steel, group),
                at(x + dx, y + dy, HEAD + 2.0),
                at(x + dx, y + dy, HEAD + 4.0),
                4.0,
                1.6,
            )?;
        }
    }
    // Links from module to module, over the cross walls.
    for side in [-1.0_f64, 1.0] {
        for i in 1..MODULE_ROWS {
            let (x, y) = (PACK.0 + module() * i as f64, side * 520.0);
            let outline = [Drawing::rectangle((x - 34.0, y - 26.0), (x + 34.0, y + 26.0), 4.0)];
            car.plate(part("module link", Look::Copper, 0), Axis::Z, &outline, LID - 9.0, LID - 6.0)?;
            for dx in [-26.0, 26.0] {
                car.rod(
                    part("link post", Look::Copper, 0),
                    at(x + dx, y, HEAD + 2.0),
                    at(x + dx, y, LID - 9.0),
                    (7.0, 7.0),
                )?;
            }
        }
    }
    let half = PACK_HALF + WALL;
    let (from, to) = (PACK.0 - WALL, PACK.1 + WALL);
    let bolts = rim(from - 17.0, to + 17.0, half + 17.0);
    let mut lid = vec![Drawing::rectangle((from - 34.0, -half - 34.0), (to + 34.0, half + 34.0), 20.0)];
    lid.extend(bolts.iter().map(|at| Drawing::circle(*at, 5.5)));
    lid.push(Drawing::rectangle((from + 60.0, -190.0), (from + 330.0, 190.0), 20.0));
    car.plate(part("battery lid", Look::Zinc, 0), Axis::Z, &lid, LID, PACK_HEIGHT.1)?;
    // Beads that make the lid stiff.
    for i in 1..MODULE_ROWS {
        for side in [-1.0_f64, 1.0] {
            let x = PACK.0 + module() * (i as f64 + 0.5);
            let (a, b) = (side * 90.0, side * 620.0);
            let bead = [Drawing::rectangle((x - 22.0, a.min(b)), (x + 22.0, a.max(b)), 21.0)];
            car.plate(part("lid bead", Look::Zinc, 0), Axis::Z, &bead, PACK_HEIGHT.1, PACK_HEIGHT.1 + 3.0)?;
        }
    }
    // The box with the main switches and the fuse stands in the lid, below the front seats.
    let edge = [Drawing::rectangle((from + 48.0, -202.0), (from + 342.0, 202.0), 24.0)];
    car.plate(part("switch box lid", Look::Black, 0), Axis::Z, &edge, PACK_HEIGHT.1, PACK_HEIGHT.1 + 4.0)?;
    for at_y in [-190.0, -95.0, 0.0, 95.0, 190.0] {
        for x in [from + 54.0, from + 336.0] {
            car.bolt(part("bolt M6", Look::Steel, 0), at(x, at_y, PACK_HEIGHT.1 + 4.0), Vec3::Z, 6.0, 0.0)?;
        }
    }
    for (x, y) in bolts {
        let face = at(x, y, PACK_HEIGHT.1);
        car.bolt(part("bolt M10", Look::Steel, 0), face, Vec3::Z, 10.0, 34.0)?;
        car.tube(part("washer", Look::Steel, 0), face - Vec3::Z * 23.0, face - Vec3::Z * 21.0, 11.0, 5.6)?;
        car.nut(part("nut M10", Look::Steel, 0), face - Vec3::Z * 23.0, -Vec3::Z, 10.0, 8.0)?;
    }
    Ok(())
}
