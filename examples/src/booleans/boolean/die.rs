// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A game die: what a cube and a ball have in common, with 21 pips cut out of it at once.

use crate::draw::{at, block};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3, cut, intersect, join, measure, origin::origins, solid::sphere, split::partition::faces_alone,
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "die",
    name: "Game die",
    about: "A die is what a cube and a ball have in common: the ball takes the sharp corners off. Then all 21 pips are \
            cut out in one step. The three small bodies behind it show the three ways to put the same cube and ball \
            together: joined, cut and intersected.",
    look_at: "The colours come from the kernel, which can tell for every face of the result which body it came from: \
              white from the cube, red from the ball, black from the pips. Switch the colours off to see the one solid.",
    variants: &[
        "join, flat faces",
        "cut, flat faces",
        "intersect, flat faces",
        "join, round faces",
        "cut, round faces",
        "intersect, round faces",
        "many tools at once",
        "which face came from which",
        "tool that is kept",
    ],
    settings: &[
        Setting::length("ball", "Radius of the ball", 27.0, 25.5, 28.0),
        Setting::length("pip", "Radius of a pip", 3.5, 2.5, 4.0),
        Setting::length("depth", "Depth of the pips", 2.0, 1.0, 2.5),
        Setting::switch("colours", "Colour the faces by their origin", true),
    ],
    build,
};

/// Half the side of the die.
const HALF: f64 = 20.0;
/// How far the outer pips are from the middle of their face.
const OFF: f64 = 8.5;
/// For each face its outward direction, two directions in it, and its number. Opposite faces make seven.
const FACES: [(Vec3, Vec3, Vec3, u32); 6] = [
    (Vec3::Z, Vec3::X, Vec3::Y, 5),
    (Vec3::new(0.0, 0.0, -1.0), Vec3::X, Vec3::Y, 2),
    (Vec3::new(0.0, -1.0, 0.0), Vec3::X, Vec3::Z, 3),
    (Vec3::Y, Vec3::X, Vec3::Z, 4),
    (Vec3::X, Vec3::Y, Vec3::Z, 6),
    (Vec3::new(-1.0, 0.0, 0.0), Vec3::Y, Vec3::Z, 1),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, pip, depth) = (values.number("ball")?, values.number("pip")?, values.number("depth")?);
    let middle = Vec3::new(0.0, -55.0, HALF);

    stage.step("Cube and ball", format!("A cube of 40 mm and a ball of radius {radius} mm with the same middle."));
    let cube = block(&mut stage.shapes, middle - Vec3::new(HALF, HALF, HALF), middle + Vec3::new(HALF, HALF, HALF))?;
    let ball = sphere(&mut stage.shapes, middle, radius)?;
    stage.before("Cube", cube.clone())?;
    stage.tool("Ball", ball.clone())?;

    stage.step("Intersect", "Only what lies in the cube and in the ball stays: a cube with round corners and edges.");
    let rounded = intersect(&stage.shapes, &cube, &ball)?;
    // The ball reaches beyond each face by one cap; the six caps do not reach each other.
    let common = 4.0 / 3.0 * PI * radius.powi(3) - 6.0 * cap(radius, radius - HALF);
    stage.proof("Volume of the blank", measure(&stage.shapes, &rounded)?.volume, "mm³", common);

    stage.step("Pips", "21 small balls are cut out in one step. Opposite faces of the die add up to seven.");
    let mut pips = Vec::new();
    for (out, u, v, number) in FACES {
        for (a, b) in places(number) {
            let centre = middle + out * (HALF + pip - depth) + u * (a * OFF) + v * (b * OFF);
            pips.push(sphere(&mut stage.shapes, centre, pip)?);
        }
    }
    let die = cut(&stage.shapes, &rounded, &pips.iter().collect::<Vec<_>>())?;
    let left = common - 21.0 * cap(pip, depth);
    stage.proof("Volume of the die", measure(&stage.shapes, &die)?.volume, "mm³", left);
    stage.tool("The 21 balls of the pips", crate::draw::together(&pips)?)?;

    if values.is_on("colours")? {
        stage.step("Where each face came from", "The kernel names for each face the body that it came from.");
        let tools: Vec<&Body> = [&cube, &ball].into_iter().chain(&pips).collect();
        let found = origins(&stage.shapes, &tools, &die)?;
        let faces = topology(&stage.shapes, &die)?;
        let groups = [
            ("Faces from the cube", Look::White, 0..1),
            ("Faces from the ball", Look::Red, 1..2),
            ("Faces from the pips", Look::Black, 2..23),
        ];
        let mut area = 0.0;
        for (name, look, bodies) in groups {
            let own = (0..).zip(&found.sources).filter(|(_, from)| bodies.contains(&from[0].body));
            let own: Vec<u32> = own.map(|(number, _)| number).collect();
            stage.note(format!("{name}: how many"), own.len() as f64, "");
            let skin = faces_alone(&mut stage.shapes, &die, &faces, &own)?;
            area += measure(&stage.shapes, &skin)?.area;
            stage.show(name, look, skin)?;
        }
        stage.proof("Area of the three colours", area, "mm²", measure(&stage.shapes, &die)?.area);
    } else {
        stage.show("Die", Look::Red, die)?;
    }

    stage.step(
        "The three ways",
        "The same cube and ball, smaller, side by side behind the die: joined (blue), the ball cut from the cube \
         (green) and what both have in common (yellow).",
    );
    let (half, small) = (14.0, radius * 14.0 / HALF);
    let ways = [("Joined", Look::Blue, -55.0), ("Cut", Look::Green, 0.0), ("Intersected", Look::Yellow, 55.0)];
    for (name, look, x) in ways {
        let middle = at(x, 45.0) + Vec3::Z * half;
        let size = Vec3::new(half, half, half);
        let cube = block(&mut stage.shapes, middle - size, middle + size)?;
        let ball = sphere(&mut stage.shapes, middle, small)?;
        let made = match look {
            Look::Blue => join(&stage.shapes, &[&cube, &ball])?,
            Look::Green => cut(&stage.shapes, &cube, &[&ball])?,
            _ => intersect(&stage.shapes, &cube, &ball)?,
        };
        // The join is the cube and six caps; the cut is the cube without the common part.
        let common = 4.0 / 3.0 * PI * small.powi(3) - 6.0 * cap(small, small - half);
        let box_volume = 8.0 * half.powi(3);
        let expected = match look {
            Look::Blue => box_volume + 6.0 * cap(small, small - half),
            Look::Green => box_volume - common,
            _ => common,
        };
        stage.proof(format!("Volume, {name}"), measure(&stage.shapes, &made)?.volume, "mm³", expected);
        stage.show(name, look, made)?;
    }
    Ok(())
}

/// The volume of a cap of this height on a ball of this radius.
fn cap(radius: f64, height: f64) -> f64 {
    PI * height * height * (3.0 * radius - height) / 3.0
}

/// Where the pips of a number stand, in steps of `OFF` from the middle of the face.
fn places(number: u32) -> Vec<(f64, f64)> {
    let corners = [(-1.0, -1.0), (1.0, 1.0)];
    let others = [(-1.0, 1.0), (1.0, -1.0)];
    let mut all = Vec::new();
    if number % 2 == 1 {
        all.push((0.0, 0.0));
    }
    if number > 1 {
        all.extend(corners);
    }
    if number > 3 {
        all.extend(others);
    }
    if number == 6 {
        all.extend([(-1.0, 0.0), (1.0, 0.0)]);
    }
    all
}
