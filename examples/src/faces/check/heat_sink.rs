// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A heat sink read from a faulty file: some of its edges are stored as curves that leave their faces.

use super::lamp::lamp;
use crate::draw::{block, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Border, Error, Matrix, Result, Shapes, Vec3, astray,
    curve::{Curve, Segment, Spline},
    join, moved, topology,
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "heat_sink",
    name: "Heat sink with edges gone astray",
    about: "A file can hold an edge that does not lie where its two faces meet, although the triangles of the body are \
            right. The check measures every edge against the triangles and names those that take another way.",
    look_at: "Left the heat sink as drawn, with a green lamp. Right the one from the file: the red waves are the edges \
              that the file holds, and the check finds exactly those. Change their number and how far they swing.",
    variants: &["edges that lie beside their faces"],
    settings: &[
        Setting::count("wrong", "Edges stored wrong", 3, 1, 7),
        Setting::length("swing", "How far a wrong edge swings", 7.0, 3.0, 10.0),
        Setting::count("fins", "Fins", 7, 7, 9),
        Setting::length("depth", "Length of the fins", 56.0, 40.0, 70.0),
    ],
    build,
};

const HIGH: f64 = 34.0;
const BASE: f64 = 8.0;
const THICK: f64 = 4.0;
const PITCH: f64 = 10.0;

fn sink(shapes: &mut Shapes, fins: u32, depth: f64) -> Result<Body> {
    let half = (f64::from(fins - 1) * PITCH + THICK) / 2.0 + 3.0;
    let (near, far) = (-depth / 2.0, depth / 2.0);
    let mut all = vec![block(shapes, Vec3::new(-half, near, 0.0), Vec3::new(half, far, BASE))?];
    for i in 0..fins {
        let x = left_of(fins, i);
        all.push(block(shapes, Vec3::new(x, near, BASE - 1.0), Vec3::new(x + THICK, far, HIGH))?);
    }
    let bodies: Vec<&Body> = all.iter().collect();
    join(shapes, &bodies)
}

/// Where the left side of a fin is.
fn left_of(fins: u32, fin: u32) -> f64 {
    (f64::from(fin) - f64::from(fins - 1) / 2.0) * PITCH - THICK / 2.0
}

/// A curve from one end of a straight edge to the other that goes up, through the middle, and down: it passes through
/// the three places where the triangles are, and nowhere else.
fn wave(from: Vec3, to: Vec3, swing: f64) -> Segment {
    let up = Vec3::Z * (swing / 0.288_675);
    let at = |share: f64| from + (to - from) * share;
    let points = vec![from, at(1.0 / 3.0) + up, at(2.0 / 3.0) - up, to];
    let spline = Spline { degree: 3, knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wrong, swing) = (values.count("wrong")?, values.number("swing")?);
    let (fins, depth) = (values.count("fins")?, values.number("depth")?);
    stage.step("Heat sink", "A base of 8 mm and a row of fins, joined into one body.");
    let part = sink(&mut stage.shapes, fins, depth)?;
    let own = topology(&stage.shapes, &part)?;

    stage.step("A faulty file", "For some fins the file stores a wavy curve as the upper left edge.");
    // The wrong curves go into a copy of the surfaces, as a file would bring its own.
    let mut file = stage.shapes.clone();
    for i in 0..wrong {
        let x = left_of(fins, i);
        let found = own.edges.iter().find(|edge| {
            let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
            [a, b].iter().all(|p| (p.x - x).abs() < 1e-6 && (p.z - HIGH).abs() < 1e-6)
        });
        let edge = found.ok_or_else(|| Error::argument("a fin without its upper edge"))?;
        let [a, b] = [0, 1].map(|k| own.faces[edge.faces[k] as usize].surface);
        let curve = wave(edge.curve.start_point(), edge.curve.end_point(), swing);
        file.borders.push(Border { surfaces: [a.min(b), a.max(b)], curve });
    }

    stage.step("Check", "Every edge is measured against the triangles: a curve that is too long for them is astray.");
    part.mesh.check().map_err(Error::broken)?;
    let good = astray(&stage.shapes, &part)?;
    let bad = astray(&file, &part)?;
    stage.proof("Edges astray as drawn", good.len() as f64, "", 0.0);
    stage.proof("Edges astray from the file", bad.len() as f64, "", f64::from(wrong));
    let ways: f64 = bad.iter().map(|curve| (curve.end_point() - curve.start_point()).length()).sum();
    stage.proof("Straight way from end to end of the found edges", ways, "mm", f64::from(wrong) * depth);
    stage.note("Length of the stored curves", bad.iter().map(Segment::length).sum(), "mm");

    stage.step("Show", "The found curves are drawn in red over the part, and the lamps say what the check said.");
    let half = (f64::from(fins - 1) * PITCH + THICK) / 2.0 + 3.0;
    let apart = half + 9.0;
    let left = Matrix { origin: Vec3::X * -apart, ..Matrix::IDENTITY };
    let right = Matrix { origin: Vec3::X * apart, ..Matrix::IDENTITY };
    let sound = moved(&mut stage.shapes, &part, &left)?;
    stage.show("Heat sink as drawn", Look::Aluminium, sound)?;
    let read = moved(&mut stage.shapes, &part, &right)?;
    stage.show("Heat sink from the file", Look::Blue, read)?;
    let red = wires(&mut stage.shapes, &bad, 1.8)?;
    let red = moved(&mut stage.shapes, &red, &right)?;
    stage.show("Edges astray", Look::Red, red)?;
    let front = -depth / 2.0;
    lamp(stage, "As drawn", Vec3::new(-apart - half - 16.0, front, 0.0), 6.0, good.is_empty())?;
    lamp(stage, "From the file", Vec3::new(apart + half + 16.0, front, 0.0), 6.0, bad.is_empty())
}
