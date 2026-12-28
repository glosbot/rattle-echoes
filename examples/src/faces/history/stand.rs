// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A welded stand: every face knows from which piece of steel it comes, and so the weld seams are found.

use super::pick::only;
use crate::draw::{at, block, polygon, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, cut, join, measure, moved,
    origin::{Origins, origins},
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "stand",
    name: "Welded bearing stand",
    about: "Five pieces of steel become one stand: a base, an upright plate, two ribs and a tube. Each face of the joined \
            stand still knows its piece, so it keeps the colour of that piece. Where faces of two pieces meet, somebody \
            has to weld: these edges are the seams.",
    look_at: "Left the loose pieces, right the joined stand in the same colours. The orange lines are the seams; the length \
              of all seams is measured and worked out from the drawing. Change the ribs and the tube, and the seams follow.",
    variants: &["faces known again by their surface"],
    settings: &[
        Setting::length("rib", "Length of the ribs", 46.0, 20.0, 60.0),
        Setting::length("tube", "Outer diameter of the tube", 44.0, 30.0, 60.0),
        Setting::length("thick", "Thickness of the upright plate", 10.0, 6.0, 16.0),
        Setting::length("apart", "Gap between the loose pieces", 26.0, 5.0, 40.0),
    ],
    build,
};

/// Half the width of the upright plate, its height above the base, and the height of the base.
const HALF: f64 = 40.0;
const HIGH: f64 = 110.0;
const BASE: f64 = 12.0;
/// The height of the tube, half its length, and the thickness of the ribs.
const TUBE: f64 = 76.0;
const REACH: f64 = 32.0;
const RIB: f64 = 8.0;
/// The height of the ribs: they stay below the widest tube.
const UP: f64 = 40.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rib, tube, thick) = (values.number("rib")?, values.number("tube")? / 2.0, values.number("thick")?);
    let shapes = &mut stage.shapes;
    let axis = |y: f64| Vec3::new(0.0, y, BASE + TUBE);
    let base = block(shapes, Vec3::new(-65.0, -75.0, 0.0), Vec3::new(65.0, 75.0, BASE))?;
    let holes = [(-52.0, -62.0), (52.0, -62.0), (-52.0, 62.0), (52.0, 62.0)];
    let holes = holes.map(|(x, y)| rod(shapes, Vec3::new(x, y, -1.0), Vec3::new(x, y, BASE + 1.0), 5.5));
    let holes = holes.into_iter().collect::<Result<Vec<_>>>()?;
    let base = cut(shapes, &base, &holes.iter().collect::<Vec<_>>())?;
    let front = Frame { origin: Vec3::new(0.0, thick / 2.0, BASE), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    // The plate has slanted shoulders beside the tube.
    let corners = [(-HALF, 0.0), (HALF, 0.0), (HALF, 70.0), (22.0, HIGH), (-22.0, HIGH), (-HALF, 70.0)];
    let plate = polygon(&corners.map(|(x, y)| at(x, y)))?;
    let plate = raise(shapes, &front, &[plate], thick)?;
    let hole = rod(shapes, axis(-60.0), axis(60.0), tube)?;
    let plate = cut(shapes, &plate, &[&hole])?;
    let bore = rod(shapes, axis(-60.0), axis(60.0), tube - 6.0)?;
    let ring = rod(shapes, axis(-REACH), axis(REACH), tube)?;
    let ring = cut(shapes, &ring, &[&bore])?;
    // Triangles with cut tips, so that the weld ends in steel and not in a thin edge.
    let outline = polygon(&[at(0.0, 0.0), at(rib, 0.0), at(rib, 5.0), at(5.0, UP), at(0.0, UP)])?;
    let ribs = [-1.0, 1.0].map(|side| {
        let origin = Vec3::new(-RIB / 2.0 * side, side * thick / 2.0, BASE);
        let place = Frame { origin, x: Vec3::Y * side, y: Vec3::Z, z: Vec3::X * side };
        raise(shapes, &place, std::slice::from_ref(&outline), RIB)
    });
    let [near, far] = ribs;
    let pieces = [base, plate, ring, near?, far?];
    let gap = values.number("apart")?;
    let ways = [Vec3::Z * -gap, Vec3::ZERO, Vec3::Z * (HIGH - TUBE + tube + gap), Vec3::Y * -gap, Vec3::Y * gap];
    let names = ["Base", "Upright", "Tube", "Front rib", "Back rib"];
    let looks = [Look::Blue, Look::Yellow, Look::Green, Look::Red, Look::Copper];

    stage.step("Pieces", "A base of 130 x 150 mm, an upright plate with a hole for the tube, the tube, and two ribs.");
    for ((piece, way), (name, look)) in pieces.iter().zip(ways).zip(names.iter().zip(looks)) {
        let loose = shifted(stage, piece, way - Vec3::X * 90.0)?;
        stage.show(format!("{name}, loose"), look, loose)?;
    }

    stage.step("Join", "All five become one body.");
    let all: Vec<&Body> = pieces.iter().collect();
    let stand = join(&stage.shapes, &all)?;
    let whole = shifted(stage, &stand, Vec3::X * 90.0)?;
    stage.before("Stand in one colour", whole)?;

    stage.step(
        "Colours",
        "Each face of the stand is asked from which piece it comes, and gets the colour of that piece.",
    );
    let own = topology(&stage.shapes, &stand)?;
    let story = origins(&stage.shapes, &all, &stand)?;
    for (number, (name, look)) in (0..).zip(names.iter().zip(looks)) {
        let from: Vec<u32> = (0..own.faces.len() as u32).filter(|face| comes_from(&story, *face, number)).collect();
        let sheet = shifted(stage, &only(&stand, &own, &from)?, Vec3::X * 90.0)?;
        stage.show(format!("{name}, in the stand"), look, sheet)?;
    }

    stage.step("Seams", "An edge between faces of two different pieces is a seam.");
    let seams: Vec<_> = story.crossings.iter().map(|edge| own.edges[*edge as usize].curve.clone()).collect();
    let bead = wires(&mut stage.shapes, &seams, 4.0)?;
    let bead = shifted(stage, &bead, Vec3::X * 90.0)?;
    stage.mark("Weld seams", bead)?;
    let length: f64 = story.crossings.iter().map(|edge| own.edges[*edge as usize].length).sum();
    // The tube on both sides; around the foot of the plate; and around each rib at its foot, its end and its back.
    let ribs = 2.0 * (2.0 * rib + RIB + 2.0 * UP + RIB);
    let expected = 2.0 * TAU * tube + 2.0 * (2.0 * HALF + thick) - 2.0 * RIB + ribs;
    stage.proof("Length of all seams", length, "mm", expected);
    let sizes = pieces.iter().map(|piece| measure(&stage.shapes, piece).map(|sizes| sizes.volume));
    let sum: f64 = sizes.collect::<Result<Vec<_>>>()?.iter().sum();
    let volume = measure(&stage.shapes, &stand)?.volume;
    stage.proof("Volume of the stand", volume, "mm³", sum);
    Ok(())
}

fn comes_from(story: &Origins, face: u32, piece: u32) -> bool {
    story.sources[face as usize].iter().any(|source| source.body == piece)
}

fn shifted(stage: &mut Stage, body: &Body, way: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
