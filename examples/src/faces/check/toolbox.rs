// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A toolbox drawn right, and the same toolbox with a wall missing: the check shows the open edges.

use super::lamp::lamp;
use crate::draw::{block, rod, wires};
use crate::faces::history::pick::{chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Matrix, Result, Shapes, Topology, Vec3, join, measure, moved, topology};

pub(super) const EXAMPLE: Example = Example {
    key: "toolbox",
    name: "Toolbox with a missing wall",
    about: "Before a part is printed or milled, it has to be closed. The check walks every edge: a sound toolbox has two \
            faces at each, and a toolbox that lost a face in a file has edges with one face only, which are drawn in red.",
    look_at: "Left the sound box with a green lamp, right the damaged one with a red lamp. The thick red lines are the \
              edges with one face; their length is proved by the sizes. Choose which face is missing.",
    variants: &["closed, every edge with two faces"],
    settings: &[
        Setting::choice("missing", "Face that is missing", &["front wall", "end wall", "top of the lid"]),
        Setting::length("length", "Length of the box", 90.0, 70.0, 120.0),
        Setting::length("height", "Height of the lower part", 36.0, 26.0, 48.0),
    ],
    build,
};

/// The depth of the box, the height of the lid and how far it stands back, the footprint of a handle foot, and the
/// width and height of a latch.
const DEPTH: f64 = 46.0;
const LID: f64 = 12.0;
const BACK: f64 = 2.0;
const FOOT: [f64; 2] = [6.0, 8.0];
const LATCH: [f64; 2] = [9.0, 12.0];

fn toolbox(shapes: &mut Shapes, length: f64, height: f64) -> Result<Body> {
    let (x, y) = (length / 2.0, DEPTH / 2.0);
    let top = height + LID;
    let lower = block(shapes, Vec3::new(-x, -y, 0.0), Vec3::new(x, y, height))?;
    let lid = block(shapes, Vec3::new(BACK - x, BACK - y, height - 1.0), Vec3::new(x - BACK, y - BACK, top))?;
    let mut all = vec![lower, lid];
    let reach = length * 0.24;
    for side in [-1.0, 1.0] {
        let middle = side * reach;
        all.push(block(
            shapes,
            Vec3::new(middle - FOOT[0] / 2.0, -FOOT[1] / 2.0, top - 1.0),
            Vec3::new(middle + FOOT[0] / 2.0, FOOT[1] / 2.0, top + 11.0),
        )?);
        let latch = side * length * 0.3;
        all.push(block(
            shapes,
            Vec3::new(latch - LATCH[0] / 2.0, -y - 2.5, height - LATCH[1] - 4.0),
            Vec3::new(latch + LATCH[0] / 2.0, -y + 1.0, height - 4.0),
        )?);
    }
    let grip = top + 14.0;
    all.push(rod(shapes, Vec3::new(-reach - 5.0, 0.0, grip), Vec3::new(reach + 5.0, 0.0, grip), 4.5)?);
    let bodies: Vec<&Body> = all.iter().collect();
    join(shapes, &bodies)
}

/// The edges that have one face only.
fn open_edges(own: &Topology) -> Vec<usize> {
    (0..own.edges.len()).filter(|&edge| own.edges[edge].faces.len() == 1).collect()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, height) = (values.number("length")?, values.number("height")?);
    let missing = values.choice("missing")?;
    stage.step("Toolbox", "A box with a lid, a handle and two latches, all joined into one closed body.");
    let sound = toolbox(&mut stage.shapes, length, height)?;
    let own = topology(&stage.shapes, &sound)?;

    stage.step("A face is lost", "The same box, but one face has not come through: it is a surface body now.");
    let (way, at, round) = match missing {
        "front wall" => {
            let loops = 2.0 * (length + height) + 2.0 * 2.0 * (LATCH[0] + LATCH[1]);
            (-Vec3::Y, -DEPTH / 2.0, loops)
        }
        "end wall" => (Vec3::X, length / 2.0, 2.0 * (DEPTH + height)),
        _ => {
            let loops = 2.0 * (length + DEPTH - 4.0 * BACK) + 2.0 * 2.0 * (FOOT[0] + FOOT[1]);
            (Vec3::Z, height + LID, loops)
        }
    };
    let gone = chosen(&stage.shapes, &own, |face| face.looks(way) && (face.centre.dot(way) - at.abs()).abs() < 1e-6)?;
    let kept: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !gone.contains(face)).collect();
    let holed = only(&sound, &own, &kept)?;

    stage.step("Check", "Every edge is asked how many faces it has: two is right, one is a hole in the skin.");
    sound.mesh.check().map_err(Error::broken)?;
    let closed = open_edges(&own).is_empty();
    let found = topology(&stage.shapes, &holed)?;
    let open = open_edges(&found);
    let leaks = holed.mesh.check().is_err();
    stage.proof("Open edges of the sound box", open_edges(&own).len() as f64, "", 0.0);
    stage.note("Open edges of the damaged box", open.len() as f64, "");
    let around: f64 = open.iter().map(|&edge| found.edges[edge].length).sum();
    stage.proof("Length of the open edges", around, "mm", round);
    stage.note("Volume of the sound box", measure(&stage.shapes, &sound)?.volume, "mm³");

    stage
        .step("Show", "The open edges are drawn as red wires, and each box gets a lamp that says what the check said.");
    let apart = length / 2.0 + 17.0;
    let left = Matrix { origin: Vec3::X * -apart, ..Matrix::IDENTITY };
    let right = Matrix { origin: Vec3::X * apart, ..Matrix::IDENTITY };
    let whole = moved(&mut stage.shapes, &sound, &left)?;
    stage.show("Sound toolbox", Look::Blue, whole)?;
    let damaged = moved(&mut stage.shapes, &holed, &right)?;
    stage.show("Damaged toolbox", Look::Aluminium, damaged)?;
    let edges: Vec<_> = open.iter().map(|&edge| found.edges[edge].curve.clone()).collect();
    let red = wires(&mut stage.shapes, &edges, 2.4)?;
    let red = moved(&mut stage.shapes, &red, &right)?;
    stage.show("Open edges", Look::Red, red)?;
    lamp(stage, "Sound box", Vec3::new(-apart - length / 2.0 - 16.0, -DEPTH / 2.0, 0.0), 6.0, closed)?;
    lamp(stage, "Damaged box", Vec3::new(apart + length / 2.0 + 16.0, -DEPTH / 2.0, 0.0), 6.0, !leaks)
}
