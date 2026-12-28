// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The walls of studs with the plates, headers and sills around the openings, and what is between the studs.

use crate::kit::{House, Side, Stage, tag};
use crate::looks::Look;
use crate::plan::{HEIGHT, OUTER, STEP, STUD, Wall, walls};
use echoes_kernel::Result;

/// How high a header is.
const HEADER: f64 = 235.0;
/// The underside of the two upper plates.
const PLATES: f64 = HEIGHT - 2.0 * STUD;

/// All walls.
pub fn build(house: &mut House) -> Result<()> {
    for (number, wall) in (1..).zip(walls()) {
        let full = studs(house, number, &wall)?;
        if wall.depth == OUTER {
            batts(house, &wall, &full)?;
        } else {
            wires(house, &wall, &full)?;
        }
    }
    // Where the wing meets the main part there is no wall, so a beam carries the trusses.
    let beam = tag("Beam between wing and main part", Look::Lumber, Stage::Studs, 3);
    house.block(beam, (140.0, 0.0, BEAM), (4_460.0, 89.0, HEIGHT))
}

/// The underside of the beam between the wing and the main part.
pub const BEAM: f64 = HEIGHT - 300.0;

/// The line of a wall; `out` points to the left of it, into the wall.
pub fn side(wall: &Wall) -> Side {
    let (along, out) = wall.axes();
    Side { at: wall.start, along, out }
}

/// The wood of one wall. The answer holds the places of the studs that go from plate to plate, in order.
fn studs(house: &mut House, number: u32, wall: &Wall) -> Result<Vec<f64>> {
    let (line, length, across) = (side(wall), wall.length(), (0.0, wall.depth));
    let mut put = |name, look, u: (f64, f64), low: f64, high: f64| {
        house.over(tag(name, look, Stage::Studs, number), line.area(u, across), low, high)
    };
    let mut openings: Vec<_> = wall.openings.iter().map(|opening| (wall.place(opening), *opening)).collect();
    openings.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));

    let sole = if wall.depth == OUTER { Look::Treated } else { Look::Lumber };
    let mut from = 0.0;
    for ((a, b), _) in openings.iter().filter(|(_, opening)| opening.sill == 0.0) {
        put("Sole plate", sole, (from, *a), 0.0, STUD)?;
        from = *b;
    }
    put("Sole plate", sole, (from, length), 0.0, STUD)?;
    put("Top plate", Look::Lumber, (0.0, length), PLATES, PLATES + STUD)?;
    put("Top plate", Look::Lumber, (0.0, length), PLATES + STUD, HEIGHT)?;

    let mut full = vec![0.0, length - STUD];
    for ((a, b), opening) in &openings {
        full.extend([a - 2.0 * STUD, b + STUD]);
        put("Trimmer", Look::Lumber, (a - STUD, *a), STUD, opening.head)?;
        put("Trimmer", Look::Lumber, (*b, b + STUD), STUD, opening.head)?;
        let top = opening.head + HEADER;
        put("Header", Look::Lumber, (a - STUD, b + STUD), opening.head, top)?;
        let short = |put: &mut dyn FnMut(f64, f64, f64) -> Result<()>, low: f64, high: f64| -> Result<()> {
            let count = ((b - a) / STEP).ceil().max(1.0);
            (0..=count as u32).try_for_each(|i| put(a + (b - a - STUD) * f64::from(i) / count, low, high))
        };
        let mut cripple = |u: f64, low: f64, high: f64| put("Cripple", Look::Lumber, (u, u + STUD), low, high);
        short(&mut cripple, top, PLATES)?;
        if opening.sill > 0.0 {
            short(&mut cripple, STUD, opening.sill - STUD)?;
            put("Rough sill", Look::Lumber, (*a, *b), opening.sill - STUD, opening.sill)?;
        }
    }
    let taken = |u: f64| openings.iter().any(|((a, b), _)| u + STUD > a - 2.0 * STUD && u < b + 2.0 * STUD);
    let count = (length / STEP) as u32;
    let between = (1..=count).map(|i| f64::from(i) * STEP).filter(|u| !taken(*u) && u + STUD < length - STUD);
    full.extend(between);
    full.sort_by(f64::total_cmp);
    for u in &full {
        put("Stud", Look::Lumber, (*u, u + STUD), STUD, PLATES)?;
    }
    Ok(full)
}

/// The free spaces between two studs that go from plate to plate, without the openings.
fn bays(wall: &Wall, full: &[f64]) -> Vec<(f64, f64)> {
    let places: Vec<_> = wall.openings.iter().map(|opening| wall.place(opening)).collect();
    let bays = full.windows(2).map(|pair| (pair[0] + STUD, pair[1]));
    bays.filter(|(a, b)| b - a > 30.0 && !places.iter().any(|(p, q)| q > a && p < b)).collect()
}

fn batts(house: &mut House, wall: &Wall, full: &[f64]) -> Result<()> {
    for bay in bays(wall, full) {
        let plan = side(wall).area(bay, (0.0, wall.depth));
        house.over(tag("Insulation", Look::Batt, Stage::Batts, 0), plan, STUD, PLATES)?;
    }
    Ok(())
}

fn wires(house: &mut House, wall: &Wall, full: &[f64]) -> Result<()> {
    let line = side(wall);
    let bays = bays(wall, full).into_iter().filter(|(a, b)| b - a > 150.0);
    for (i, (a, _)) in bays.enumerate().filter(|(i, _)| i % 3 != 2) {
        let low = if i % 3 == 0 { 400.0 } else { 1_100.0 };
        let plan = line.area((a, a + 55.0), (4.0, wall.depth - 4.0));
        house.over(tag("Outlet box", Look::Outlet, Stage::Wires, 0), plan, low, low + 100.0)?;
        let at = |z| line.over(a + 12.0, wall.depth / 2.0, z);
        house.rod(tag("Cable", Look::Cable, Stage::Wires, 0), at(low + 100.0), at(PLATES), (5.0, 5.0))?;
    }
    Ok(())
}
