// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Cables through a house: the walls, the floor and a membrane divide the lines into the pieces that need a sleeve.

use crate::draw::{block, dots, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Mesh, Result, Vec3,
    curve::{Curve, Segment},
    split::partition::{CurvePart, divide_curves},
    surface::Surface,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "conduit",
    name: "Cable runs through walls and floor",
    about: "Two cable runs through a small piece of a house: they cross walls, a floor, a membrane against damp and each \
            other. The operation divides the lines at every such place and says for each piece in which wall it lies. \
            Those pieces need a protective sleeve.",
    look_at: "The walls are clear. The thick red pieces are the parts of the runs that lie inside a wall or the floor, \
              the black dots are where a line was divided. Turn the main run and watch the sleeves move and grow.",
    variants: &["curves divided by solids, surface bodies and each other"],
    settings: &[
        Setting::length("outer", "Thickness of the outer wall", 16.0, 10.0, 22.0),
        Setting::length("inner", "Thickness of the inner wall", 9.0, 6.0, 12.0),
        Setting::angle("turn", "Slant of the main run", 10.0, -14.0, 14.0),
    ],
    build,
};

/// Height of the runs, the radius of the bend down and the thickness of the floor.
const HEIGHT: f64 = 34.0;
const BEND: f64 = 12.0;
const FLOOR: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outer, inner) = (values.number("outer")?, values.number("inner")?);
    let turn = values.angle("turn")?;

    stage.step("The house", "An outer wall, a floor, an inner wall, and a thin membrane in front of the outer wall.");
    let walls = [
        block(&mut stage.shapes, Vec3::new(0.0, -42.0, -FLOOR), Vec3::new(outer, 42.0, 56.0))?,
        block(&mut stage.shapes, Vec3::new(outer, -42.0, -FLOOR), Vec3::new(130.0, 42.0, 0.0))?,
        block(&mut stage.shapes, Vec3::new(78.0, -42.0, 0.0), Vec3::new(78.0 + inner, 42.0, 48.0))?,
    ];
    let membrane = membrane(stage, -9.0);

    stage.step("The runs", "The main run comes in from outside, bends down and leaves through the floor.");
    let way = Vec3::new(turn.cos(), turn.sin(), 0.0);
    let cross = Vec3::new(46.0, 0.0, HEIGHT);
    let start = cross - way * (72.0 / turn.cos());
    let bend = cross + way * (64.0 / turn.cos());
    let frame = Frame { origin: bend - Vec3::Z * BEND, x: Vec3::Z, y: way, z: Vec3::Z.cross(way) };
    let arc = Segment { curve: Curve::Circle { frame, radius: BEND }, start: 0.0, end: FRAC_PI_2 };
    let foot = arc.end_point();
    let runs = [
        line(start, bend)?,
        arc,
        line(foot, Vec3::new(foot.x, foot.y, -FLOOR - 16.0))?,
        line(cross - Vec3::Y * 44.0, cross + Vec3::Y * 44.0)?,
    ];

    stage.step(
        "Divide the runs",
        "Each line is divided where it meets a wall, the membrane or another line, and each piece knows where it lies.",
    );
    let bodies: Vec<&Body> = walls.iter().chain([&membrane]).collect();
    let parts = divide_curves(&stage.shapes, &runs, &bodies)?;
    let inside = |body: u32| {
        let in_it = parts.iter().filter(move |part| part.inside.contains(&body));
        in_it.map(|part| part.curve.length()).sum::<f64>()
    };
    stage.proof("Length of run in the outer wall", inside(0), "mm", outer / turn.cos());
    stage.proof("Length of run in the floor", inside(1), "mm", FLOOR);
    stage.proof("Length of run in the inner wall", inside(2), "mm", inner / turn.cos());
    let whole: f64 = runs.iter().map(Segment::length).sum();
    stage.proof("All pieces together", parts.iter().map(|part| part.curve.length()).sum(), "mm", whole);
    stage.note("Pieces", parts.len() as f64, "");

    for (number, wall) in walls.into_iter().enumerate() {
        stage.show(["Outer wall", "Floor", "Inner wall"][number], Look::Clear, wall)?;
    }
    stage.show("Membrane", Look::Green, membrane)?;
    drawn(stage, &parts)
}

/// A flat surface body across the runs, as tall as the lower part of the outer wall.
fn membrane(stage: &mut Stage, x: f64) -> Body {
    let surface = stage
        .shapes
        .number(Surface::Plane { frame: Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X } });
    let points = [(-30.0, 18.0), (30.0, 18.0), (30.0, 50.0), (-30.0, 50.0)].map(|(y, z)| Vec3::new(x, y, z));
    let mesh = Mesh { points: points.to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] };
    Body { mesh, solid: false }
}

/// The pieces as wires: thick where they lie in something, thin in the open, with a dot wherever one was divided.
fn drawn(stage: &mut Stage, parts: &[CurvePart]) -> Result<()> {
    let pick = |thick: bool, run: bool| {
        let fits = move |part: &&CurvePart| (!part.inside.is_empty()) == thick && (part.of == 3) == run;
        parts.iter().filter(fits).map(|part| &part.curve).collect::<Vec<_>>()
    };
    let open = wires(&mut stage.shapes, pick(false, false), 2.6)?;
    stage.show("Main run in the open", Look::Blue, open)?;
    let other = wires(&mut stage.shapes, pick(false, true), 2.6)?;
    stage.show("Crossing run", Look::Yellow, other)?;
    let sleeves = wires(&mut stage.shapes, pick(true, false), 6.0)?;
    stage.show("Sleeves", Look::Red, sleeves)?;
    let mut cuts: Vec<Vec3> = Vec::new();
    for (part, next) in parts.iter().zip(parts.iter().skip(1)) {
        let point = part.curve.end_point();
        let known = cuts.iter().any(|other| (*other - point).length() < 1e-6);
        if part.of == next.of && !known {
            cuts.push(point);
        }
    }
    if cuts.is_empty() {
        return Err(Error::broken("no line was divided"));
    }
    let marks = dots(&mut stage.shapes, &cuts, 4.6)?;
    stage.show("Places of division", Look::Black, marks)
}
