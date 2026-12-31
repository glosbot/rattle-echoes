// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pyramid on a plinth, and three small cubes that compare the shapes a corner of three bevels can have.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    edge::{Bevel, BevelCorner, BevelSize, chamfer_with},
    measure,
    solid::pyramid,
    topology,
};
use std::f64::consts::FRAC_1_SQRT_2;

pub(super) const EXAMPLE: Example = Example {
    key: "paperweight",
    name: "Pyramid paperweight with corner samples",
    about: "A pyramid on a plinth whose edges are all bevelled, up to the tip where four bevels meet. The three cubes \
            in front show what can stand in a corner where three bevels meet: a flat face, sharp edges (mitre) or a soft \
            patch that runs smoothly into the bevels.",
    look_at: "Compare the three cubes from left to right, then the corners of the plinth: its kind of corner is a \
              setting. At the top of the pyramid the four bevels close over the tip.",
    variants: &[
        "corner kinds: mitre, soft patch",
        "end at a round wall, along an arc in a slanted face, or in a corner of four or more faces",
        "corner of three, flat faces",
        "same distance on both sides, straight edge",
    ],
    settings: &[
        Setting::count("kind", "Plinth corners: 1 flat face, 2 mitre, 3 soft patch", 3, 1, 3),
        Setting::length("plinth", "Bevel of the plinth", 3.0, 1.5, 3.5),
        Setting::length("pyramid", "Bevel of the pyramid edges", 1.4, 1.0, 2.0),
        Setting::length("cube", "Bevel of the three cubes", 3.5, 2.0, 4.0),
    ],
    build,
};

/// Half side and height of the plinth, half diagonal and height of the pyramid, and the side of a sample cube.
const PLINTH: f64 = 20.0;
const LOW: f64 = 10.0;
const FOOT: f64 = 19.0;
const TALL: f64 = 40.0;
const CUBE: f64 = 12.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let kinds = [BevelCorner::Tip, BevelCorner::Mitre, BevelCorner::Soft];
    let kind = kinds[(values.count("kind")? - 1) as usize % 3];
    let (rim, edge, cube) = (values.number("plinth")?, values.number("pyramid")?, values.number("cube")?);

    stage.step(
        "Plinth",
        format!("A block of {0} x {0} x {LOW} mm with all twelve edges bevelled by {rim} mm.", 2.0 * PLINTH),
    );
    let shapes = &mut stage.shapes;
    let plinth = block(shapes, Vec3::new(-PLINTH, -PLINTH, 0.0), Vec3::new(PLINTH, PLINTH, LOW))?;
    stage.before("Plinth with sharp edges", plinth.clone())?;
    let done = all_edges(&mut stage.shapes, &plinth, rim, kind)?;
    let expected = boxed([2.0 * PLINTH, 2.0 * PLINTH, LOW], rim, kind);
    stage.proof("Volume of the plinth", measure(&stage.shapes, &done)?.volume, "mm³", expected);
    stage.show("Plinth", Look::Black, done)?;

    stage.step(
        "Pyramid",
        format!("A square pyramid, {TALL} mm high; all eight edges get {edge} mm, also the four that meet in the tip."),
    );
    let shapes = &mut stage.shapes;
    // Turned by 45 degrees, so that its sides lie along the sides of the plinth.
    let turned = Frame {
        origin: Vec3::Z * LOW,
        x: Vec3::new(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0),
        y: Vec3::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0),
        z: Vec3::Z,
    };
    let sharp = pyramid(shapes, &turned, 4, [FOOT, 0.0], TALL)?;
    let tip = all_edges(shapes, &sharp, edge, BevelCorner::Tip)?;
    let before = measure(shapes, &sharp)?.volume;
    stage.note("Material that the pyramid loses", before - measure(&stage.shapes, &tip)?.volume, "mm³");
    stage.show("Pyramid", Look::Brass, tip)?;

    stage.step(
        "Corner samples",
        format!("Three cubes of {CUBE} mm with {cube} mm: flat face in the corners, mitre, and soft patch."),
    );
    let samples = [("Flat corners", Look::Grey), ("Mitre corners", Look::Blue), ("Soft corners", Look::Red)];
    for (number, ((name, look), kind)) in (0..).zip(samples.into_iter().zip(kinds)) {
        let shapes = &mut stage.shapes;
        let low = Vec3::new(-24.0 + 18.0 * f64::from(number), -PLINTH - 24.0, 0.0);
        let sharp = block(shapes, low, low + Vec3::new(CUBE, CUBE, CUBE))?;
        let done = all_edges(shapes, &sharp, cube, kind)?;
        let expected = boxed([CUBE; 3], cube, kind);
        stage.proof(
            format!("Volume of the cube with {}", name.to_lowercase()),
            measure(&stage.shapes, &done)?.volume,
            "mm³",
            expected,
        );
        stage.show(name, look, done)?;
    }
    Ok(())
}

fn all_edges(shapes: &mut Shapes, body: &Body, size: f64, corner: BevelCorner) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let edges = (0..parts.edges.len() as u32).collect();
    chamfer_with(shapes, body, &parts, &[Bevel { edges, size: BevelSize::Equal(size) }], corner)
}

/// The volume of a box with all twelve edges bevelled by `d`. Every edge loses a triangle of d²/2 over its length less
/// 2 d at each end. A corner keeps of its cube d³: a sixth with a flat face, a quarter with a mitre, and with a soft
/// patch a ninetieth of the block d³/2 less than that.
fn boxed(sides: [f64; 3], d: f64, corner: BevelCorner) -> f64 {
    let [a, b, c] = sides;
    let straight = 4.0 * (a + b + c) - 24.0 * d;
    let kept = match corner {
        BevelCorner::Tip => d.powi(3) / 6.0,
        BevelCorner::Mitre => d.powi(3) / 4.0,
        BevelCorner::Soft => d.powi(3) / 4.0 - d.powi(3) / 180.0,
    };
    a * b * c - straight * d * d / 2.0 - 8.0 * (d.powi(3) - kept)
}
