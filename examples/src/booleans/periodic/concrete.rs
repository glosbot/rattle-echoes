// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cube of concrete whose stones go on into the next cube: what sticks out on one side comes in on the other.

use super::placed;
use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::groups;
use echoes_kernel::pattern::{Overhang, periodic_together, repeated_cell};
use echoes_kernel::{Body, Result, Vec3, cut, measure, solid::sphere, topology};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "concrete",
    name: "Concrete that goes on for ever",
    about: "To find out how strong concrete is, a simulation takes one small cube of cement with stones in it and lets it \
            repeat in all directions. A stone in the side of the cube is cut there, and the rest of it comes in from the \
            opposite side. So cubes beside each other fit without a gap, and every stone is whole again.",
    look_at: "Left the cell: each red disc, where a stone leaves it, has a twin on the opposite side. Right eight cells as \
              one body, with whole stones in the middle. Switch to cutting off, and the stones lose what stuck out.",
    variants: &["cut so that copies fit without a gap"],
    settings: &[
        Setting::count("stones", "Stones in a cell", 6, 3, 9),
        Setting::factor("size", "Size of the stones", 1.0, 0.7, 1.1),
        Setting::choice("overhang", "What sticks out", &["comes back", "is cut off"]),
        Setting::count("cells", "Cells along each side", 2, 1, 3),
    ],
    build,
};

/// The side of the cube.
const CELL: f64 = 12.0;
/// The least room between two stones, and the least piece of a stone beyond a side.
const ROOM: f64 = 0.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, size) = (values.count("stones")?, values.number("size")?);
    let (cells, back) = (values.count("cells")?, values.choice("overhang")? == "comes back");

    stage.step("Stones", "Balls at places that look like chance. Many of them stick out of the cube.");
    let places = places(count, size);
    let stones = places.iter().map(|&(middle, radius)| sphere(&mut stage.shapes, middle, radius));
    let stones = together(&stones.collect::<Result<Vec<_>>>()?)?;
    stage.before("Stones, still whole", stones.clone())?;

    stage.step("Cell", "The stones are cut at the sides of the cube, and what stuck out comes in opposite.");
    let steps = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| way * CELL);
    let overhang = if back { Overhang::ComesBack } else { Overhang::CutOff };
    let stones = periodic_together(&mut stage.shapes, &[&stones], Vec3::ZERO, &steps, overhang)?.bodies.remove(0);
    let sizes = measure(&stage.shapes, &stones)?;
    if back {
        let whole = places.iter().map(|(_, radius)| 4.0 / 3.0 * PI * radius.powi(3)).sum();
        stage.proof("Stone in the cell", sizes.volume, "mm³", whole);
    } else {
        stage.note("Stone in the cell", sizes.volume, "mm³");
    }

    stage.step("Cement", "What is left of the cube. Both get the same net of triangles where they touch.");
    let cube = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(CELL, CELL, CELL))?;
    let cement = cut(&stage.shapes, &cube, &[&stones])?;
    let made = periodic_together(&mut stage.shapes, &[&cement, &stones], Vec3::ZERO, &steps, overhang)?;
    let cement = measure(&stage.shapes, &made.bodies[0])?.volume;
    stage.proof("Cement and stones", cement + sizes.volume, "mm³", CELL.powi(3));
    let aside = Vec3::X * -(CELL + 6.0);
    for (body, name, look) in [(0, "Cement, one cell", Look::Clear), (1, "Stones, one cell", Look::Grey)] {
        let body = placed(stage, &made.bodies[body], aside)?;
        stage.show(name, look, body)?;
    }
    let faces = topology(&stage.shapes, &made.bodies[1])?.faces;
    let mut discs = Vec::new();
    let mut areas = [0.0; 2];
    for twin in made.twins.iter().filter(|twin| twin.bodies == [1, 1]) {
        for (side, triangles) in [&twin.low, &twin.high].into_iter().enumerate() {
            let own = faces.iter().filter(|face| face.triangles.iter().any(|t| triangles.contains(t)));
            areas[side] += own.map(|face| face.area).sum::<f64>();
            let disc = Body { mesh: groups::only(&made.bodies[1].mesh, triangles)?, solid: false };
            let way = steps[twin.step as usize] * ((2.0 * side as f64 - 1.0) * 0.03 / CELL);
            discs.push(placed(stage, &disc, aside + way)?);
        }
    }
    if discs.is_empty() {
        stage.note("Stone in the sides that has a twin", 0.0, "mm²");
    } else {
        stage.proof("Stone in the sides, against its twins", areas[0], "mm²", areas[1]);
        stage.show("Where stones go on", Look::Red, together(&discs)?)?;
    }

    stage.step("Repeat", format!("{cells} x {cells} x {cells} cells as one body, without faces between them."));
    for (number, (name, look)) in [("Cement", Look::Clear), ("Stones", Look::Grey)].into_iter().enumerate() {
        let body = repeated_cell(&mut stage.shapes, &made.bodies[number], Vec3::ZERO, &steps, &[cells; 3])?;
        if number == 1 {
            let copies = f64::from(cells).powi(3);
            stage.proof("All stones", measure(&stage.shapes, &body)?.volume, "mm³", copies * sizes.volume);
        }
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// Middles and radii of stones that leave room between each other, also across the sides. A stone clearly passes a side of
/// the cube or stays away from it, so no thin slice comes into being.
fn places(count: u32, size: f64) -> Vec<(Vec3, f64)> {
    let mut found: Vec<(Vec3, f64)> = Vec::new();
    let mut state = 11_u64;
    let mut chance = || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1_u64 << 53) as f64
    };
    for _ in 0..40_000 {
        if found.len() == count as usize {
            break;
        }
        let radius = size * [3.6, 2.9, 2.3][found.len() % 3];
        let middle = Vec3::new(chance(), chance(), chance()) * CELL;
        let passes = |x: f64| [x, CELL - x].iter().all(|d| (d - radius).abs() > ROOM && *d > ROOM);
        let around = |d: f64| d - CELL * (d / CELL).round();
        let is_free = found.iter().all(|(other, theirs)| {
            let d = *other - middle;
            Vec3::new(around(d.x), around(d.y), around(d.z)).length() > radius + theirs + ROOM
        });
        if [middle.x, middle.y, middle.z].into_iter().all(passes) && is_free {
            found.push((middle, radius));
        }
    }
    found
}
