// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tray milled out of a block in overlapping passes: each pass has its floor, the tray has one.

use crate::draw::{arc, at, block, border, level, line, raise, rod};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, measure, moved, topology};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "tray",
    name: "Tray milled in overlapping passes",
    about: "A parts tray is milled out of a block: the cutter goes along it several times, each pass overlapping the one \
            before. Every pass has a floor of its own on the same plane, and the milled tray has exactly one.",
    look_at: "Left the material of each pass, one slab per pass. Right the tray: its floor, painted red, is a single \
              face, and the round ends of the passes scallop the walls. Change the cutter and the passes.",
    variants: &["after joining and cutting, by itself"],
    settings: &[
        Setting::count("passes", "Passes of the cutter", 5, 2, 7),
        Setting::length("cutter", "Diameter of the cutter", 18.0, 12.0, 22.0),
        Setting::length("depth", "Depth of the tray", 10.0, 5.0, 14.0),
    ],
    build,
};

/// The way of the cutter's middle along a pass, and the rim left around the tray.
const WAY: f64 = 90.0;
const RIM: f64 = 9.0;
const HIGH: f64 = 18.0;

/// What one pass removes: a slot with round ends, from the given depth upwards.
fn pass(shapes: &mut Shapes, y: f64, radius: f64, bottom: f64, height: f64) -> Result<Body> {
    let half = WAY / 2.0;
    let outline = border([
        line(at(-half, y - radius), at(half, y - radius))?,
        arc(at(half, y), radius, -FRAC_PI_2, FRAC_PI_2),
        line(at(half, y + radius), at(-half, y + radius))?,
        arc(at(-half, y), radius, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]);
    raise(shapes, &level(bottom), &[outline], height)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let count = values.count("passes")?;
    let (radius, depth) = (values.number("cutter")? / 2.0, values.number("depth")?);
    // The next pass goes three quarters of the cutter further.
    let step = 1.5 * radius;
    let span = f64::from(count - 1) * step;
    stage.step("Block", "A block of aluminium, large enough for the passes and a rim around them.");
    let x = WAY / 2.0 + radius + RIM;
    let y = span / 2.0 + radius + RIM;
    let stock = block(&mut stage.shapes, Vec3::new(-x, -y, 0.0), Vec3::new(x, y, HIGH))?;
    stage.before("Block before milling", stock.clone())?;

    stage.step("Passes", "Each pass is a slot with round ends; it overlaps its neighbour by a quarter of the cutter.");
    let floor = HIGH - depth;
    let ys: Vec<f64> = (0..count).map(|i| -span / 2.0 + f64::from(i) * step).collect();
    let tools =
        ys.iter().map(|&y| pass(&mut stage.shapes, y, radius, floor, depth + 2.0)).collect::<Result<Vec<_>>>()?;
    let left = -(x + WAY / 2.0 + radius + 20.0);
    for (i, &at_y) in ys.iter().enumerate() {
        // The same slabs as the tool removes, set out one beside the other to show each floor.
        let slab = pass(&mut stage.shapes, at_y, radius, floor, depth)?;
        let loose = shifted(
            &mut stage.shapes,
            &slab,
            Vec3::new(left, (i as f64 - f64::from(count - 1) / 2.0) * (2.0 * radius + 3.0 - step), 0.0),
        )?;
        let look = if i % 2 == 0 { Look::Yellow } else { Look::Blue };
        stage.show(format!("Material of pass {}", i + 1), look, loose)?;
    }

    stage.step("Mill", "All passes are cut from the block at once; their floors become one face.");
    let tray = cut(&stage.shapes, &stock, &tools.iter().collect::<Vec<_>>())?;
    let own = topology(&stage.shapes, &tray)?;
    let bottom = chosen(&stage.shapes, &own, |face| face.looks(Vec3::Z) && (face.centre.z - floor).abs() < 1e-6)?;
    // Slots shifted sideways: each further one adds its area less what it shares with the one before.
    let one = 2.0 * radius * WAY + PI * radius * radius;
    let lens = 2.0 * radius * radius * (step / (2.0 * radius)).acos()
        - step / 2.0 * (4.0 * radius * radius - step * step).sqrt();
    let shared = WAY * (2.0 * radius - step) + lens;
    let total = f64::from(count) * one - f64::from(count - 1) * shared;
    stage.proof("Floor faces of the tray", bottom.len() as f64, "", 1.0);
    stage.proof("Area of the floor", area(&own, &bottom), "mm²", total);
    stage.proof(
        "Volume milled away",
        measure(&stage.shapes, &stock)?.volume - measure(&stage.shapes, &tray)?.volume,
        "mm³",
        total * depth,
    );
    stage.note("Floor faces of the loose passes", f64::from(count), "");

    stage.step("The one floor", "The floor is painted red. The cutter stands above the end of the last pass.");
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !bottom.contains(face)).collect();
    stage.show("Floor of the tray", Look::Red, only(&tray, &own, &bottom)?)?;
    stage.show("Rim and walls", Look::Aluminium, only(&tray, &own, &rest)?)?;
    let end = Vec3::new(WAY / 2.0, span / 2.0, HIGH + 14.0);
    let cutting = rod(&mut stage.shapes, end, end + Vec3::Z * 22.0, radius - 0.1)?;
    let shank = rod(&mut stage.shapes, end + Vec3::Z * 22.0, end + Vec3::Z * 40.0, radius * 0.65)?;
    stage.show("Cutter", Look::Copper, cutting)?;
    stage.show("Shank of the cutter", Look::Steel, shank)
}

fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
