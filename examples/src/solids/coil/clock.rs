// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The heart of a clock: the flat mainspring in its barrel and the fine spiral of the balance.

use crate::draw::{at, circle, polygon, raise, rectangle, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, join, measure,
    sketch::Border,
    spring::{Across, Coil, CoilSize, coil},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "clock",
    name: "Springs of a clock",
    about: "A clock has two flat spirals. The mainspring is a band that is wound tight in its barrel and drives the \
            wheels. The hairspring is a much finer band on the balance wheel and sets the beat. Both are coils that \
            grow outwards and do not climb.",
    look_at: "Wind the mainspring by bringing its turns closer, and add turns. Change the number of turns of the \
              hairspring and see it fill the balance wheel.",
    variants: &["flat spiral"],
    settings: &[
        Setting::count("turns", "Turns of the mainspring", 5, 4, 6),
        Setting::length("space", "From turn to turn of the mainspring", 2.0, 1.4, 2.1),
        Setting::count("hair", "Turns of the hairspring", 5, 4, 7),
    ],
    build,
};

/// Where the two axles stand, side by side.
const BARREL: f64 = -20.0;
const BALANCE: f64 = 22.0;
/// The arbor, where the mainspring begins, and the barrel inside.
const ARBOR: f64 = 3.0;
const INSIDE: f64 = 17.6;

/// A plane that faces the front, `front` millimetres in front of the middle, around one of the two axles.
fn face(x: f64, front: f64) -> Frame {
    Frame { origin: Vec3::new(x, -front, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// A flat spiral of a band as thick as `thick` and `wide` along the axle.
fn spiral(
    shapes: &mut Shapes,
    place: Frame,
    start: f64,
    turns: f64,
    space: f64,
    thick: f64,
    wide: f64,
) -> Result<Body> {
    let borders = [rectangle(at(-thick / 2.0, 0.0), at(thick / 2.0, wide))?];
    let size = CoilSize::Spiral { turns, pitch: space };
    let step =
        Coil { axis: place, borders: &borders, radius: start, size, taper: 0.0, across: Across::Axis, left: false };
    coil(shapes, &step)
}

fn toothed(teeth: u32, pitch: f64) -> Result<Border> {
    let share = TAU / f64::from(teeth);
    let mut corners = Vec::new();
    for tooth in 0..teeth {
        let middle = share * f64::from(tooth);
        for (radius, side) in [(pitch - 1.2, -0.33), (pitch + 1.2, -0.15), (pitch + 1.2, 0.15), (pitch - 1.2, 0.33)] {
            let angle = middle + side * share;
            corners.push(at(radius * angle.cos(), radius * angle.sin()));
        }
    }
    polygon(&corners)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let turns = f64::from(values.count("turns")?);
    let space = values.number("space")?;
    let hair = f64::from(values.count("hair")?);

    stage.step("Plate", "The plate that carries both axles.");
    let outline = crate::draw::rounded_rectangle(at(-44.0, -24.0), at(40.0, 24.0), 20.0)?;
    let plate = raise(&mut stage.shapes, &face(0.0, -4.0), &[outline], 4.0)?;
    stage.show("Plate", Look::Brass, plate)?;

    stage.step("Barrel", "A toothed floor and a low wall around the mainspring, open to the front.");
    let floor = raise(&mut stage.shapes, &face(BARREL, 0.0), &[toothed(44, 21.0)?, round_hole(Vec3::ZERO, 2.0)], 1.5)?;
    let wall = [circle(Vec3::ZERO, INSIDE + 1.4), round_hole(Vec3::ZERO, INSIDE)];
    let wall = raise(&mut stage.shapes, &face(BARREL, 1.5), &wall, 5.0)?;
    let barrel = join(&stage.shapes, &[&floor, &wall])?;
    stage.show("Barrel", Look::Aluminium, barrel)?;

    stage.step("Mainspring", format!("A band 0.6 mm thick and 4 mm wide, {turns} turns, one every {space} mm."));
    let main = spiral(&mut stage.shapes, face(BARREL, 1.7), ARBOR, turns, space, 0.6, 4.0)?;
    let found = measure(&stage.shapes, &main)?.volume;
    // Pappus: the area of the band times the way of its middle, whose radius grows evenly.
    stage.proof("Volume of the mainspring", found, "mm³", 0.6 * 4.0 * turns * TAU * (ARBOR + space * turns / 2.0));
    stage.show("Mainspring", Look::Black, main)?;
    // The outer end of the band is held by a post on the floor of the barrel.
    let end = BARREL + ARBOR + space * turns + 1.15;
    let post = rod(&mut stage.shapes, Vec3::new(end, -1.5, 0.0), Vec3::new(end, -6.5, 0.0), 0.8)?;
    stage.show("Post", Look::Red, post)?;
    let arbor = rod(&mut stage.shapes, Vec3::new(BARREL, 4.0, 0.0), Vec3::new(BARREL, -8.0, 0.0), ARBOR - 0.3)?;
    let square = raise(&mut stage.shapes, &face(BARREL, 8.0), &[rectangle(at(-1.6, -1.6), at(1.6, 1.6))?], 3.0)?;
    stage.show("Arbor", Look::Steel, join(&stage.shapes, &[&arbor, &square])?)?;

    stage.step("Balance wheel", "A rim on three spokes, turning on its own axle beside the barrel.");
    let ring = [circle(Vec3::ZERO, 17.0), round_hole(Vec3::ZERO, 14.8)];
    let mut parts = vec![raise(&mut stage.shapes, &face(BALANCE, 0.5), &ring, 3.0)?];
    for k in 0..3 {
        let angle = TAU * f64::from(k) / 3.0 + PI / 2.0;
        let (way, side) = (at(angle.cos(), angle.sin()), at(-angle.sin(), angle.cos()) * 0.9);
        let spoke = polygon(&[side * -1.0 + way * 1.0, way * 15.5 - side, way * 15.5 + side, way * 1.0 + side])?;
        parts.push(raise(&mut stage.shapes, &face(BALANCE, 0.8), &[spoke], 1.4)?);
    }
    parts.push(raise(&mut stage.shapes, &face(BALANCE, 0.5), &[circle(Vec3::ZERO, 2.0)], 2.5)?);
    let wheel = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    stage.show("Balance wheel", Look::Copper, wheel)?;

    stage
        .step("Hairspring", format!("A band 0.3 mm thick, {hair} turns, one every 1.6 mm, from a collet on the axle."));
    let fine = spiral(&mut stage.shapes, face(BALANCE, 3.4), 2.2, hair, 1.6, 0.3, 1.5)?;
    let found = measure(&stage.shapes, &fine)?.volume;
    stage.proof("Volume of the hairspring", found, "mm³", 0.3 * 1.5 * hair * TAU * (2.2 + 1.6 * hair / 2.0));
    stage.show("Hairspring", Look::Blue, fine)?;
    let collet = [circle(Vec3::ZERO, 2.1), round_hole(Vec3::ZERO, 1.2)];
    let collet = raise(&mut stage.shapes, &face(BALANCE, 3.0), &collet, 2.2)?;
    let staff = rod(&mut stage.shapes, Vec3::new(BALANCE, 4.0, 0.0), Vec3::new(BALANCE, -6.5, 0.0), 1.1)?;
    stage.show("Collet and axle", Look::Black, together(&[collet])?)?;
    stage.show("Balance staff", Look::Steel, staff)?;
    // The outer end of the hairspring is held by a stud on the plate.
    let end = 2.2 + 1.6 * hair;
    let stud = rod(
        &mut stage.shapes,
        Vec3::new(BALANCE + end + 0.9, 4.0, 0.0),
        Vec3::new(BALANCE + end + 0.9, -5.5, 0.0),
        0.7,
    )?;
    stage.show("Stud", Look::Red, stud)
}
