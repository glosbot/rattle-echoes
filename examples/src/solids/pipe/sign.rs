// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wrought bracket for a hanging sign: triangular bar along straight pieces and a scroll of arcs.

use super::{VARIANT, bent, length, plain, section_area};
use crate::draw::{block, circle, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    measure,
    solid::{Pipe, PipeSection, pipe, torus},
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "sign",
    name: "Wrought bracket with a hanging sign",
    about: "An arm and a scrolled brace forged from triangular bar carry a sign. The scroll is one path of a line and \
            quarter circles that get smaller; rings of round bar hang from the arm.",
    look_at: "Look at the flat faces and sharp edges of the triangular bar, and into the ends when it is hollow. Change \
              the number of quarter turns of the scroll and the width of the bar.",
    variants: &[VARIANT],
    settings: &[
        Setting::length("side", "Side of the triangular bar", 20.0, 14.0, 24.0),
        Setting::count("turns", "Quarter turns of the scroll", 6, 3, 7),
        Setting::length("arm", "Length of the arm", 640.0, 600.0, 760.0),
        Setting::switch("hollow", "Hollow bar", true),
    ],
    build,
};

/// The radius of the first quarter of the brace, its straight foot, and by how much each quarter of the scroll shrinks.
const SWEEP: f64 = 220.0;
const FOOT: f64 = 90.0;
const SHRINK: f64 = 0.8;

/// The brace in the plane of x and z: up the wall, over to the arm, then curling in by quarter circles.
fn scroll(side: f64, turns: u32) -> Result<Vec<Segment>> {
    let top = -side * 0.9;
    let mut point = Vec3::new(side / 2.0, 0.0, top - SWEEP);
    let mut path = vec![crate::draw::line(point - Vec3::Z * FOOT, point)?];
    // The way that the path goes, and to its right the centre of the next quarter
    let mut way = Vec3::Z;
    let mut radius = SWEEP;
    for i in 0..=turns {
        let right = Vec3::new(way.z, 0.0, -way.x);
        let centre = point + right * radius;
        let frame = Frame::new(centre, Vec3::Y, -right).ok_or_else(|| Error::broken("a quarter without a plane"))?;
        path.push(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: FRAC_PI_2 });
        (point, way) = (centre + way * radius, right);
        radius = if i == 0 { SWEEP / 2.0 } else { radius * SHRINK };
    }
    Ok(path)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, turns, arm) = (values.number("side")?, values.count("turns")?, values.number("arm")?);
    let wall = values.is_on("hollow")?.then_some(2.0);

    stage.step("Wall", "A piece of wall with an iron plate and four screw heads.");
    let wall_body = block(&mut stage.shapes, Vec3::new(-70.0, -130.0, -460.0), Vec3::new(-10.0, 130.0, 110.0))?;
    stage.show("Wall", Look::White, wall_body)?;
    let plate = block(&mut stage.shapes, Vec3::new(-10.0, -40.0, -420.0), Vec3::new(0.0, 40.0, 60.0))?;
    stage.show("Wall plate", Look::Black, plate)?;
    let mut screws = Vec::new();
    for y in [-26.0, 26.0] {
        for z in [-395.0, 38.0] {
            screws.push(rod(&mut stage.shapes, Vec3::new(0.0, y, z), Vec3::new(6.0, y, z), 9.0)?);
        }
    }
    stage.show("Screws", Look::Brass, together(&screws)?)?;

    let size = if wall.is_some() { "hollow" } else { "full" };
    stage.step("Arm and brace", format!("A {size} triangular bar of {side} mm along the arm and along the scroll."));
    let turned = bent(&[Vec3::ZERO, Vec3::new(arm, 0.0, 0.0), Vec3::new(arm, 0.0, 80.0)], 40.0)?;
    for (name, path) in [("Arm", turned), ("Scrolled brace", scroll(side, turns)?)] {
        let bar = pipe(&mut stage.shapes, &Pipe { wall, ..plain(&path, PipeSection::Triangle, side) })?;
        let volume = measure(&stage.shapes, &bar)?.volume;
        let expected = section_area(PipeSection::Triangle, side, wall) * length(&path);
        stage.proof(format!("Volume of the {}", name.to_lowercase()), volume, "mm³", expected);
        let wires = crate::draw::wires(&mut stage.shapes, &path, 2.0)?;
        stage.tool(format!("Path of the {}", name.to_lowercase()), wires)?;
        stage.show(name, Look::Black, bar)?;
    }
    sign(stage, side, arm)
}

fn sign(stage: &mut Stage, side: f64, arm: f64) -> Result<()> {
    stage.step("Sign", "Two rings around the arm, two round rods and a board with an emblem.");
    let ring = side / 3f64.sqrt() + 8.0;
    let (left, right) = (arm - 230.0, arm - 50.0);
    let mut hangers = Vec::new();
    for x in [left, right] {
        let axis = Axis { origin: Vec3::new(x, 0.0, 0.0), direction: Vec3::X };
        hangers.push(torus(&mut stage.shapes, &axis, ring, 4.0)?);
        hangers.push(rod(&mut stage.shapes, Vec3::new(x, 0.0, -ring - 4.0), Vec3::new(x, 0.0, -100.0), 4.0)?);
    }
    stage.show("Rings", Look::Steel, together(&[hangers.remove(0), hangers.remove(1)])?)?;
    stage.show("Hanging rods", Look::Steel, together(&hangers)?)?;

    // The plane of the board: x to the right, y up, z towards the front
    let front = Frame::new(Vec3::new(arm - 140.0, 12.0, -200.0), -Vec3::Y, Vec3::X)
        .ok_or_else(|| Error::broken("the plane of the sign"))?;
    let outline = rounded_rectangle(Vec3::new(-125.0, -100.0, 0.0), Vec3::new(125.0, 100.0, 0.0), 36.0)?;
    let board = raise(&mut stage.shapes, &front, &[outline], 24.0)?;
    stage.show("Board", Look::Wood, board)?;
    let face = Frame { origin: front.origin + front.z * 24.0, ..front };
    let dial = raise(&mut stage.shapes, &face, &[circle(Vec3::ZERO, 72.0)], 4.0)?;
    stage.show("Field", Look::Green, dial)?;
    // The emblem is a closed pipe of triangular section
    let corner = |x: f64, y: f64| face.point(Vec3::new(x, y, 14.0));
    let emblem = bent(
        &[corner(0.0, -30.0), corner(40.0, -30.0), corner(0.0, 40.0), corner(-40.0, -30.0), corner(0.0, -30.0)],
        0.0,
    )?;
    let emblem = pipe(&mut stage.shapes, &plain(&emblem, PipeSection::Triangle, 14.0))?;
    stage.show("Emblem", Look::Brass, emblem)
}
