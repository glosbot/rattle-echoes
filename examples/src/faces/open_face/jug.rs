// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A measuring jug: a solid blank whose top is taken away.

use crate::draw::{arc, at, level, line, polygon, raise, rod, wires};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    edge::{Radius, Rounding, fillet},
    face::open_face,
    join, measure, moved,
    solid::{PathCorners, Pipe, PipeSection, pipe},
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "jug",
    name: "Measuring jug from a solid",
    about: "A measuring jug starts as a full solid with a handle and a spout. Its top face is taken away, and the gap \
            stays open: what is left is the thin skin of the jug. The rings on it mark every 100 ml.",
    look_at: "Left the closed blank, right the jug, and above it in red the face that was taken. Look into the jug. \
              Switch on the bottom too, and the jug becomes a tube that holds nothing.",
    variants: &["faces taken away without closing the gap, leaves a surface body"],
    settings: &[
        Setting::length("diameter", "Diameter of the jug", 84.0, 72.0, 96.0),
        Setting::length("height", "Height of the jug", 110.0, 80.0, 130.0),
        Setting::length("round", "Rounding at the bottom", 10.0, 3.0, 16.0),
        Setting::switch("bottom", "Take the bottom away too", false),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (r, h, f) = (values.number("diameter")? / 2.0, values.number("height")?, values.number("round")?);
    let bottom = values.is_on("bottom")?;

    stage.step("Blank", "A full round body with a pipe for a handle and a small spout, joined and rounded below.");
    let blank = blank(stage, r, h, f)?;
    let own = topology(&stage.shapes, &blank)?;
    let shown = shift(stage, &blank, Vec3::X * (-2.0 * r - 50.0))?;
    stage.show("Blank", Look::Grey, shown)?;

    stage.step(
        "Take the top away",
        "The top face goes and nothing closes the gap. Outside and inside are now the same skin.",
    );
    let mut gone = chosen(&stage.shapes, &own, |face| face.looks(Vec3::Z) && face.centre.z > h - 0.01)?;
    if bottom {
        gone.extend(chosen(&stage.shapes, &own, |face| face.looks(-Vec3::Z) && face.centre.z < 0.01)?);
    }
    let open = open_face(&blank, &own, &gone)?;
    stage.show("Jug", Look::Aluminium, open.clone())?;
    let lift = only(&blank, &own, &gone[..1])?;
    let lift = shift(stage, &lift, Vec3::Z * 45.0)?;
    stage.show("Top face that was taken", Look::Red, lift)?;
    if bottom {
        let drop = only(&blank, &own, &gone[1..])?;
        let drop = shift(stage, &drop, Vec3::Z * -40.0)?;
        stage.show("Bottom face that was taken", Look::Red, drop)?;
    }

    stage.step("Scale", "Rings every 100 ml, at the heights that the round bottom and the wall give.");
    // What the rounding takes from the volume: its cross section turned around the axis
    let cross = f * f * (1.0 - PI / 4.0);
    let from_wall = f * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let lost = 2.0 * PI * (r - from_wall) * cross;
    let mut rings = Vec::new();
    let full = PI * r * r * h - lost;
    for mark in 1..=((full / 100_000.0) as u32) {
        let z = (f64::from(mark) * 100_000.0 + lost) / (PI * r * r);
        if z > h - 4.0 {
            break;
        }
        let half = if mark % 5 == 0 { 0.62 } else { 0.42 };
        let way = -FRAC_PI_2 - 0.15;
        rings.push(arc(Vec3::Z * z, r + 0.4, way - half, way + half));
    }
    let scale = wires(&mut stage.shapes, &rings, 1.2)?;
    stage.mark("Scale", scale)?;

    let whole = measure(&stage.shapes, &blank)?.area;
    stage.proof("Area of the open skin", measure(&stage.shapes, &open)?.area, "mm²", whole - area(&own, &gone));
    let under = PI * (r - f) * (r - f);
    if bottom {
        stage.proof("Area of the bottom that was taken", area(&own, &gone[1..]), "mm²", under);
    }
    stage.note("Content up to the top", full / 1000.0, "ml");
    stage.note("Faces taken away", gone.len() as f64, "");
    stage.note("Faces left", (own.faces.len() - gone.len()) as f64, "");
    Ok(())
}

/// The jug as one full solid: a round body, the handle on the right, the spout on the left.
fn blank(stage: &mut Stage, r: f64, h: f64, f: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let drum = rod(shapes, Vec3::ZERO, Vec3::Z * h, r)?;
    let handle = handle(r, h)?;
    let grip = Pipe {
        path: &handle,
        section: PipeSection::Round,
        size: 12.0,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let grip = pipe(shapes, &grip)?;
    let lip = polygon(&[at(-r + 6.0, -13.0), at(-r + 6.0, 13.0), at(-r - 13.0, 0.0)])?;
    let lip = raise(shapes, &level(h - 14.0), &[lip], 14.0)?;
    let body = join(shapes, &[&drum, &grip, &lip])?;
    let own = topology(shapes, &body)?;
    let low =
        |edge: &echoes_kernel::Edge| edge.curve.start_point().z.abs() < 1e-6 && edge.curve.end_point().z.abs() < 1e-6;
    let edges = (0..).zip(&own.edges).filter(|(_, edge)| low(edge)).map(|(number, _)| number).collect();
    fillet(shapes, &body, &own, &[Rounding { edges, radius: Radius::Constant(f), smooth: false }], true)
}

/// A D-shaped handle in the upright plane: out, down and back.
fn handle(r: f64, h: f64) -> Result<Vec<Segment>> {
    let (reach, bend) = (r + 30.0, 16.0);
    let (high, low) = (h - 20.0, 24.0);
    let place = |x: f64, z: f64| Vec3::new(x, 0.0, z);
    let turn = |x: f64, z: f64, start: f64| {
        let frame = Frame { origin: place(x, z), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        Segment { curve: Curve::Circle { frame, radius: bend }, start, end: start + FRAC_PI_2 }
    };
    let upper = turn(reach - bend, high - bend, 0.0).reversed();
    let under = turn(reach - bend, low + bend, -FRAC_PI_2).reversed();
    Ok(vec![
        line(place(r - 5.0, high), place(reach - bend, high))?,
        upper,
        line(place(reach, high - bend), place(reach, low + bend))?,
        under,
        line(place(reach - bend, low), place(r - 5.0, low))?,
    ])
}

fn shift(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
