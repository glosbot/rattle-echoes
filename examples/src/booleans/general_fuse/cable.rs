// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A power lead stripped at both ends: jacket, insulation and copper as three materials with a common wall wherever they meet.

use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, contact, measure, moved,
    split::partition::{Choice, select},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "cable",
    name: "Stripped three-wire lead",
    about: "A short power lead with both ends stripped for connecting. It starts as seven round bars that lie in each other: the \
            jacket, three insulations and three copper wires. The operation divides them all and builds one solid for each \
            material, with one common wall between neighbours and no material twice.",
    look_at: "On top is the lead as it is. Below it, the same solids lie one under the other: jacket, \
              coloured insulations and copper. Make the wires thicker and watch the insulation get thinner.",
    variants: &["two materials with a wall between them"],
    settings: &[
        Setting::length("insulation", "Diameter of the insulation", 10.0, 9.0, 11.0),
        Setting::length("wire", "Diameter of the copper wire", 6.0, 4.0, 7.0),
        Setting::length("stripped", "Length of insulation that shows at each end", 16.0, 10.0, 22.0),
    ],
    build,
};

/// The jacket: its radius, its length, and how far the middles of the wires lie from its axis.
const JACKET: f64 = 14.0;
const LENGTH: f64 = 56.0;
const OFF: f64 = 6.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outer, inner) = (values.number("insulation")? / 2.0, values.number("wire")? / 2.0);
    let stripped = values.number("stripped")?;
    let [covered, bare] = [LENGTH + 2.0 * stripped, LENGTH + 2.0 * stripped + 20.0];
    let middles =
        [90.0_f64, 210.0, 330.0].map(|turn| Vec3::new(0.0, turn.to_radians().cos(), turn.to_radians().sin()) * OFF);

    stage.step(
        "Round bars",
        "Seven bars, one in another: the jacket, the insulations and the wires, each of its length.",
    );
    let mut bars = vec![bar(stage, Vec3::ZERO, LENGTH, JACKET)?];
    for (radius, length) in [(outer, covered), (inner, bare)] {
        for middle in middles {
            bars.push(bar(stage, middle, length, radius)?);
        }
    }

    stage.step(
        "One solid for each material",
        "Jacket is what lies in the big bar and in no other; insulation what lies in its bar but not in the wire.",
    );
    let pick = |take: u32, avoid: &[u32]| vec![Choice { take: vec![take], avoid: avoid.to_vec() }];
    let mut materials = vec![pick(0, &[1, 2, 3, 4, 5, 6])];
    materials.extend((1..=3).map(|number| pick(number, &[number + 3])));
    materials.extend((4..=6).map(|number| pick(number, &[])));
    let tools: Vec<&Body> = bars.iter().collect();
    let made = select(&stage.shapes, &tools, &materials)?;

    let area = PI * JACKET * JACKET - 3.0 * PI * outer * outer;
    let volume = measure(&stage.shapes, &made[0])?.volume;
    stage.proof("Jacket", volume, "mm³", area * LENGTH);
    let volume = measure(&stage.shapes, &made[1])?.volume;
    stage.proof("One insulation", volume, "mm³", PI * (outer * outer - inner * inner) * covered);
    let volume = measure(&stage.shapes, &made[4])?.volume;
    stage.proof("One copper wire", volume, "mm³", PI * inner * inner * bare);
    let wall = contact(&stage.shapes, &made[0], &made[1])?;
    let wall = measure(&stage.shapes, &wall)?.area;
    stage.proof("Wall between jacket and one insulation", wall, "mm²", 2.0 * PI * outer * LENGTH);

    stage.step("Show them", "The cable as it is, and below it the materials each on its own row.");
    let looks = [Look::Black, Look::Blue, Look::Wood, Look::Green, Look::Copper, Look::Copper, Look::Copper];
    let names = ["Jacket", "Blue insulation", "Brown insulation", "Green insulation", "Wire 1", "Wire 2", "Wire 3"];
    for ((body, look), name) in made.iter().zip(looks).zip(names) {
        stage.show(name, look, body.clone())?;
    }
    for ((body, look), (number, name)) in made.iter().zip(looks).zip(names.iter().enumerate()) {
        // Jacket, insulations and wires, each one row further down
        let by = Vec3::new(0.0, 0.0, -[44.0, 78.0, 106.0][number.div_ceil(3)]);
        let below = moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })?;
        stage.show(format!("{name}, pulled out"), look, below)?;
    }
    Ok(())
}

/// A round bar along the x axis. All of them have their middle at the same place, so that no two ends lie in one plane.
fn bar(stage: &mut Stage, middle: Vec3, length: f64, radius: f64) -> Result<Body> {
    let half = Vec3::X * (length / 2.0);
    rod(&mut stage.shapes, middle - half, middle + half, radius)
}
