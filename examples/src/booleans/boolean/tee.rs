// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pipe tee with flanges: two hollow pipes of the same size that cross, three flanges and their screw holes.

use crate::draw::{at, block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Matrix, Result, Vec3, cut, join, measure, moved, pieces, turn};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "tee",
    name: "Pipe tee with flanges",
    about: "A branch of a pipe line. Two round bars of the same size and three discs are joined to one solid. Then the \
            two bores and all screw holes are cut out of it in one step. The result is hollow, with one wall through \
            which the branch opens into the main pipe.",
    look_at: "The blue half shows the two bores running into each other: with the same radius they cross in two \
              ellipses. The blue half and the brass half in front of it are one saw cut through the tee, which falls apart \
              into two bodies. Change the wall and the number of screws.",
    variants: &[
        "join, round faces",
        "cut, round faces",
        "faces that lie on each other",
        "round faces that touch or share a surface",
        "many tools at once",
        "hollow bodies, bodies that fall apart",
        "join, two or many bodies",
        "cut, by one or many bodies",
    ],
    settings: &[
        Setting::length("wall", "Thickness of the pipe wall", 4.0, 2.5, 8.0),
        Setting::length("branch", "Height of the branch", 75.0, 60.0, 100.0),
        Setting::count("screws", "Screw holes in each flange", 6, 4, 8),
        Setting::length("screw", "Diameter of the screw holes", 7.0, 5.0, 9.0),
    ],
    build,
};

/// Outer radius of both pipes, half the length of the main one, and radius and thickness of the flanges.
const PIPE: f64 = 22.0;
const LONG: f64 = 75.0;
const FLANGE: f64 = 38.0;
const THICK: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, height) = (values.number("wall")?, values.number("branch")?);
    let (screws, screw) = (values.count("screws")?, values.number("screw")?);
    let bore = PIPE - wall;

    stage.step(
        "Join the outside",
        format!("The main pipe, 150 mm, the branch, {height} mm up from its axis, and a flange at each of three ends."),
    );
    let ends = [(Vec3::X * LONG, Vec3::X), (Vec3::X * -LONG, -Vec3::X), (Vec3::Z * height, Vec3::Z)];
    let mut outer = vec![
        rod(&mut stage.shapes, Vec3::X * -LONG, Vec3::X * LONG, PIPE)?,
        rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * height, PIPE)?,
    ];
    for (end, out) in ends {
        outer.push(rod(&mut stage.shapes, end - out * THICK, end, FLANGE)?);
    }
    let solid = join(&stage.shapes, &outer.iter().collect::<Vec<_>>())?;
    stage.before("Joined solid without bores", solid.clone())?;
    // Two equal cylinders at a right angle have 16 r³ / 3 in common; the branch reaches only half as far.
    let crossed = |r: f64| PI * r * r * (2.0 * LONG + height) - 8.0 * r.powi(3) / 3.0;
    let flanges = 3.0 * PI * (FLANGE * FLANGE - PIPE * PIPE) * THICK;
    let joined = crossed(PIPE) + flanges;
    stage.proof("Volume of the joined solid", measure(&stage.shapes, &solid)?.volume, "mm³", joined);

    stage.step(
        "Cut everything",
        format!("Both bores of {} mm and {} screw holes are cut out in one step.", 2.0 * bore, 3 * screws),
    );
    let mut tools = vec![
        rod(&mut stage.shapes, Vec3::X * -(LONG + 2.0), Vec3::X * (LONG + 2.0), bore)?,
        rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (height + 2.0), bore)?,
    ];
    let circle = (PIPE + FLANGE) / 2.0;
    for (end, out) in ends {
        // Two directions across the pipe end.
        let first = if out.z.abs() > 0.5 { Vec3::X } else { Vec3::Y };
        let second = out.cross(first);
        for number in 0..screws {
            let angle = (f64::from(number) + 0.5) * 2.0 * PI / f64::from(screws);
            let place = end + first * (circle * angle.cos()) + second * (circle * angle.sin());
            tools.push(rod(&mut stage.shapes, place - out * (THICK + 2.0), place + out * 2.0, screw / 2.0)?);
        }
    }
    let tee = cut(&stage.shapes, &solid, &tools.iter().collect::<Vec<_>>())?;
    stage.tool("Bores and screw drills", together(&tools)?)?;
    let drilled = 3.0 * f64::from(screws) * PI * screw * screw / 4.0 * THICK;
    // Within the tee the bores cross like the pipes do.
    stage.proof("Volume of the tee", measure(&stage.shapes, &tee)?.volume, "mm³", joined - crossed(bore) - drilled);
    let whole = placed(stage, &tee, Vec3::new(-95.0, 25.0, 0.0), 0.0)?;
    stage.show("Tee", Look::Steel, whole)?;

    stage.step("Saw it apart", "A thin saw cut through the middle plane. What is left are two bodies that hang apart.");
    let blade = block(&mut stage.shapes, Vec3::new(-100.0, -0.5, -60.0), Vec3::new(100.0, 0.5, 120.0))?;
    let sawn = cut(&stage.shapes, &tee, &[&blade])?;
    let halves = pieces(&sawn)?;
    stage.proof("Bodies after the saw cut", halves.len() as f64, "", 2.0);
    let (mut near, mut far) = (Body { mesh: Default::default(), solid: true }, None);
    for half in halves {
        if measure(&stage.shapes, &half)?.centre.y < 0.0 { near = half } else { far = Some(half) }
    }
    let far = far.unwrap_or_else(|| near.clone());
    let back = placed(stage, &far, Vec3::new(120.0, 60.0, 0.0), 0.0)?;
    stage.show("Back half", Look::Blue, back)?;
    let front = placed(stage, &near, Vec3::new(45.0, -110.0, 0.0), PI)?;
    stage.show("Front half, turned around", Look::Brass, front)
}

/// The body turned about the z axis and then moved.
fn placed(stage: &mut Stage, body: &Body, by: Vec3, angle: f64) -> Result<Body> {
    let around = turn(&Axis { origin: at(0.0, 0.0), direction: Vec3::Z }, angle)?;
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..around })
}
