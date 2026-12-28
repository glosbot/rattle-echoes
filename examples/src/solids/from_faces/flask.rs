// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A vacuum flask: one heap of loose faces makes the walled bottle with its empty space, and the cap beside it.

use super::turned::{aside, faces, room};
use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3, cut,
    file::faces::{Piece, sew},
    measure, moved,
    split::partition::from_heap,
    surface::stitch_pieces,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "flask",
    name: "Vacuum flask, cut open",
    about: "A steel bottle with a double wall. The empty space between the walls keeps the tea hot. All faces of bottle, \
            space and cap go in as one heap, in any order; out come two solids, one with a cavity.",
    look_at: "Look at the cut: the dark gap between the two walls is closed all around and joined only at the neck. The \
              loose faces stand at the left, pulled apart.",
    variants: &["several shells from one heap of faces, with cavities"],
    settings: &[
        Setting::length("radius", "Radius of the bottle", 42.0, 36.0, 50.0),
        Setting::length("height", "Height of the straight part", 140.0, 110.0, 180.0),
        Setting::length("gap", "Width of the empty space", 6.0, 4.0, 8.0),
        Setting::length("wall", "Thickness of the steel", 3.0, 2.0, 4.0),
    ],
    build,
};

/// The height of the shoulder, and of the neck above it.
const SHOULDER: f64 = 28.0;
const NECK: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (r, high) = (values.number("radius")?, values.number("height")?);
    let (gap, t) = (values.number("gap")?, values.number("wall")?);
    let (neck, inner) = (r * 0.55, r - 2.0 * t - gap);
    let mouth = neck - 2.0 * t - 3.0;
    let (top, floor, turn) = (high + SHOULDER + NECK, 2.0 * t + gap, high - 8.0);
    // Each line runs from the axis along one skin and back to the axis, in radius and height.
    let steel = [
        (0.0, 0.0),
        (r, 0.0),
        (r, high),
        (neck, high + SHOULDER),
        (neck, top),
        (mouth, top),
        (mouth, turn + SHOULDER),
        (inner, turn),
        (inner, floor),
        (0.0, floor),
    ];
    let empty = [
        (0.0, t),
        (r - t, t),
        (r - t, high),
        (neck - t, high + SHOULDER),
        (neck - t, top - t),
        (mouth + t, top - t),
        (mouth + t, turn + SHOULDER),
        (inner + t, turn),
        (inner + t, floor - t),
        (0.0, floor - t),
    ];
    let cap = [
        (0.0, top + 1.0),
        (neck + 0.5, top + 1.0),
        (neck + 0.5, top - 14.0),
        (neck + 5.0, top - 14.0),
        (neck + 5.0, top + 12.0),
        (0.0, top + 12.0),
    ];

    let all: Vec<Piece> = [faces(&steel), faces(&empty), faces(&cap)].concat();
    stage.step(
        "Loose faces",
        format!("{} faces: discs, rings and walls of cylinders and cones, each alone.", all.len()),
    );
    // Every second one from the back, then the others: the order does not matter.
    let heap: Vec<Piece> = all.iter().rev().step_by(2).chain(all.iter().rev().skip(1).step_by(2)).cloned().collect();
    let solids = from_heap(&mut stage.shapes, &heap, 1e-5)?;
    stage.step("Solids from the heap", "Faces that share borders make a skin; a skin inside another one is a cavity.");
    let [bottle, lid] = <[Body; 2]>::try_from(solids).map_err(|_| Error::broken("not a bottle and a cap"))?;
    let volume = measure(&stage.shapes, &bottle)?.volume;
    stage.proof("Steel of the bottle", volume, "mm³", room(&steel) - room(&empty));
    let volume = measure(&stage.shapes, &lid)?.volume;
    stage.proof("Steel of the cap", volume, "mm³", room(&cap));
    let count = topology(&stage.shapes, &bottle)?.faces.len();
    stage.proof("Faces of the bottle, both skins", count as f64, "", 18.0);

    stage.step("Tea", "Poured in: a solid of its own, sewn from three faces, up to the lower end of the shoulder.");
    let level = turn - 6.0;
    let tea = [(0.0, floor), (inner, floor), (inner, level), (0.0, level)];
    let tea = sew(&mut stage.shapes, &faces(&tea), 1e-5)?.body;

    stage.step("Cut open", "The front half is taken away to show the two walls and the empty space.");
    let front = block(&mut stage.shapes, Vec3::new(-99.0, -99.0, -20.0), Vec3::new(99.0, 0.0, top + 90.0))?;
    for (name, look, body, lift) in
        [("Bottle", Look::Steel, bottle, 0.0), ("Cap", Look::Black, lid, 45.0), ("Tea", Look::Copper, tea, 0.0)]
    {
        stage.before(format!("{name}, whole"), body.clone())?;
        let half = cut(&stage.shapes, &body, &[&front])?;
        let half = shift(&mut stage.shapes, &half, Vec3::Z * lift)?;
        stage.show(name, look, half)?;
    }

    stage.step("The heap", "Beside the bottle every face of it and of the cap, lifted by its turn in the stack.");
    let mut sorted = all;
    sorted.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
    for (number, piece) in sorted.iter().enumerate() {
        let alone = stitch_pieces(&mut stage.shapes, std::slice::from_ref(piece), 1e-5, false)?;
        let way = aside(0.55, Vec3::new(-r * 3.3, r * 0.8, f64::from(number as u32) * 4.5 - 10.0));
        let face = moved(&mut stage.shapes, &alone.bodies[0], &way)?;
        stage.show(format!("Face {}", number + 1), Look::Brass, face)?;
    }
    Ok(())
}

/// The mean height of the borders of a face.
fn middle(piece: &Piece) -> f64 {
    let ends: Vec<f64> = piece.borders.iter().flatten().map(|curve| curve.start_point().z).collect();
    ends.iter().sum::<f64>() / ends.len() as f64
}

fn shift(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
