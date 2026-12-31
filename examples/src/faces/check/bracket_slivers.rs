// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bracket whose pocket was milled a hair beside its outer faces: what should have been cut away is left standing as
//! walls and ledges of some thousandths of a millimetre.

use super::{lamp::lamp, marks};
use crate::draw::{at, block, level, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut,
    inspect::{Flaw, Limits, Subject, weak_spots},
    join, moved, topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "bracket_slivers",
    name: "Bracket with slivers from a cut a hair beside a face",
    about: "A pocket is meant to go through the whole side of a bracket, but the tool stops a hair before the outer \
            face. What is left is thinner than any mill can make and breaks the next program that reads the part.",
    look_at: "Left the bracket with the cut drawn right, green lamp. Right the one with the hair: the faces that are too \
              narrow are lifted out in red, above where they are. Move the tool further back and the check is silent.",
    variants: &["small faces, short edges, open borders as a list"],
    settings: &[
        Setting::length("hair", "How far beside the face the tool stops", 0.005, 0.002, 0.02),
        Setting::length("height", "Height of the upright wall", 46.0, 36.0, 60.0),
    ],
    build,
};

/// The foot is long, deep and high; the wall stands at its back.
const FOOT: [f64; 3] = [80.0, 50.0, 14.0];
const WALL: f64 = 14.0;

fn bracket(shapes: &mut Shapes, height: f64) -> Result<Body> {
    let [x, y, z] = FOOT;
    let foot = block(shapes, Vec3::ZERO, Vec3::new(x, y, z))?;
    let wall = block(shapes, Vec3::new(0.0, y - WALL, z - 1.0), Vec3::new(x, y, height))?;
    let both = join(shapes, &[&foot, &wall])?;
    let holes = [20.0, 60.0].map(|across| round_hole(at(across, 16.0), 6.0));
    let drills = holes
        .iter()
        .map(|hole| {
            let outline = hole.iter().rev().map(|(n, piece)| (*n, piece.reversed())).collect::<Vec<_>>();
            raise(shapes, &level(-1.0), &[outline], z + 2.0)
        })
        .collect::<Result<Vec<_>>>()?;
    cut(shapes, &both, &[&drills[0], &drills[1]])
}

/// The bracket with a slot along each end that should take the whole end face down to the floor of the slot, and
/// stops `hair` before it.
fn slotted(shapes: &mut Shapes, height: f64, hair: f64) -> Result<Body> {
    let whole = bracket(shapes, height)?;
    let [x, y, z] = FOOT;
    let tool = |from: f64, to: f64, shapes: &mut Shapes| {
        block(shapes, Vec3::new(from, -1.0, z - 6.0), Vec3::new(to, y - WALL, z + 1.0))
    };
    let left = tool(hair, 6.0, shapes)?;
    let right = tool(x - 6.0, x - hair, shapes)?;
    cut(shapes, &whole, &[&left, &right])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hair, height) = (values.number("hair")?, values.number("height")?);
    stage.step("Bracket", "A foot with two holes and an upright wall at its back.");
    let right = slotted(&mut stage.shapes, height, 0.0)?;

    stage.step("A hair beside", "The same slots, but the tool stops just before the two end faces.");
    let wrong = slotted(&mut stage.shapes, height, hair)?;

    stage.step("Check", "Every face and edge is measured against the limits of the car industry.");
    let found = weak_spots(&stage.shapes, &wrong, &Limits::CARS)?;
    let good = weak_spots(&stage.shapes, &right, &Limits::CARS)?;
    let parts = topology(&stage.shapes, &wrong)?;
    let subject = Subject::new(&stage.shapes, &wrong, &parts)?;
    let narrowest = subject.narrowest_faces(1)?.first().map_or(0.0, |face| face.size);
    let shortest = subject.shortest_edges(1).first().map_or(0.0, |edge| edge.size);
    drop(subject);
    // A wall of the thickness of the hair stands at each end: its top is that narrow, and so are the two edges across it.
    let narrow: Vec<_> = found.weak.iter().filter(|one| one.flaw == Flaw::NarrowFace).collect();
    let fins = if hair < 0.01 { 2.0 } else { 0.0 };
    stage.proof("Faces narrower than 0.01 mm", narrow.len() as f64, "", fins);
    stage.proof("Edges shorter than 0.01 mm", found.count(Flaw::ShortEdge) as f64, "", 2.0 * fins);
    stage.proof("Narrowest face", narrowest, "mm", hair);
    stage.proof("Shortest edge", shortest, "mm", hair);
    let together = found.count(Flaw::FacesTogether) as f64;
    stage.proof("Walls thinner than 0.01 mm: faces on each other", together, "", fins);
    stage.note("Weak places in all", found.weak.len() as f64, "");
    stage.proof("Weak places of the bracket drawn right", good.weak.len() as f64, "", 0.0);

    stage.step("Show", "The narrow faces are lifted out and drawn in red; the sound bracket stands beside.");
    let apart = FOOT[0] + 26.0;
    let left = moved(&mut stage.shapes, &right, &Matrix::IDENTITY)?;
    stage.show("Bracket drawn right", Look::Blue, left)?;
    let shift = Vec3::X * apart;
    // Below the limit the part is shown as the skin that came: no mill could make it as a solid.
    let shown = Body { mesh: wrong.mesh.clone(), solid: hair >= 0.01 };
    let shown = moved(&mut stage.shapes, &shown, &Matrix { origin: shift, ..Matrix::IDENTITY })?;
    stage.show("Bracket with the hair left standing", Look::Aluminium, shown)?;
    marks::lifted(stage, &parts, &narrow, shift, Vec3::Z * 18.0, "Narrow faces, lifted out")?;
    lamp(stage, "Drawn right", Vec3::new(-14.0, 0.0, 0.0), 6.0, good.is_sound())?;
    lamp(stage, "With the hair", Vec3::new(apart + FOOT[0] + 14.0, 0.0, 0.0), 6.0, found.is_sound())
}
