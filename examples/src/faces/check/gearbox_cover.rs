// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gearbox cover as a file brought it: a face is lost, a step left a sliver and a cut beside a corner left crumbs
//! of edges. The check lists all of it.

use super::{lamp::lamp, marks};
use crate::draw::{at, block, circle, level, raise, round_hole};
use crate::faces::history::pick::{chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut,
    inspect::{Flaw, Limits, Subject, weak_spots},
    join, moved, topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "gearbox_cover",
    name: "Imported gearbox cover with planted faults",
    about: "A cover comes from a file before it goes to the machine. The check lists every place that a mill would \
            trip over: open borders, faces narrower than 0.01 mm and edges shorter than 0.01 mm, each with its size.",
    look_at: "Left the cover as drawn, green lamp. Right the one from the file: red circles where a face is lost, the \
              sliver face lifted out in red above the long side, red balls on the edges too short to see. Make the \
              step or the notch wider than the limit and their marks go away.",
    variants: &["small faces, short edges, open borders as a list"],
    settings: &[
        Setting::choice("lost", "Face that is lost", &["top of the large boss", "bore of the large boss"]),
        Setting::length("step", "Width of the step along the side", 0.006, 0.004, 0.016),
        Setting::length("notch", "Size of the notch at the corner", 0.008, 0.006, 0.024),
    ],
    build,
};

/// Half the length and width of the flange, its thickness, and the height of the bosses above the floor.
const HALF: [f64; 2] = [65.0, 40.0];
const PLATE: f64 = 8.0;
const TOP: f64 = 24.0;
/// The bosses: place along x, outer radius, bore radius.
const BOSSES: [[f64; 3]; 2] = [[-28.0, 22.0, 14.0], [30.0, 18.0, 10.0]];

fn cover(shapes: &mut Shapes) -> Result<Body> {
    let flange = block(shapes, Vec3::new(-HALF[0], -HALF[1], 0.0), Vec3::new(HALF[0], HALF[1], PLATE))?;
    let mut bosses = vec![flange];
    for [x, outer, _] in BOSSES {
        bosses.push(raise(shapes, &level(PLATE - 1.0), &[circle(at(x, 0.0), outer)], TOP - PLATE + 1.0)?);
    }
    let all: Vec<&Body> = bosses.iter().collect();
    let body = join(shapes, &all)?;
    let mut holes: Vec<_> = BOSSES.iter().map(|&[x, _, bore]| round_hole(at(x, 0.0), bore)).collect();
    for x in [-56.0, 1.0, 56.0] {
        holes.extend([-31.0, 31.0].map(|y| round_hole(at(x, y), 4.5)));
    }
    let drills: Vec<Body> = holes
        .iter()
        .map(|hole| {
            let outline = hole.iter().rev().map(|(n, piece)| (*n, piece.reversed())).collect::<Vec<_>>();
            raise(shapes, &level(-1.0), &[outline], TOP + 2.0)
        })
        .collect::<Result<_>>()?;
    let tools: Vec<&Body> = drills.iter().collect();
    cut(shapes, &body, &tools)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (step, notch) = (values.number("step")?, values.number("notch")?);
    let bore = values.choice("lost")? == "bore of the large boss";
    stage.step("Cover", "A flange with two bearing bosses, their bores and six bolt holes.");
    let sound = cover(&mut stage.shapes)?;

    stage.step(
        "Faults",
        "The file brought a hair of a step along the side, a notch at one corner, and one face is lost.",
    );
    let [x, y] = HALF;
    let strip = block(&mut stage.shapes, Vec3::new(-x - 1.0, y - step, 3.0), Vec3::new(x + 1.0, y + 5.0, 30.0))?;
    let corner = block(
        &mut stage.shapes,
        Vec3::new(x - notch, -y - 2.0, PLATE - notch),
        Vec3::new(x + 2.0, -y + notch, PLATE + 2.0),
    )?;
    let damaged = cut(&stage.shapes, &sound, &[&strip, &corner])?;
    let own = topology(&stage.shapes, &damaged)?;
    let [at_x, outer, inner] = BOSSES[0];
    let lost = chosen(&stage.shapes, &own, |face| {
        let here = (face.centre.x - at_x).hypot(face.centre.y) < 1e-6;
        here && if bore { face.is_wall(inner) } else { face.looks(Vec3::Z) && (face.centre.z - TOP).abs() < 1e-6 }
    })?;
    let kept: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !lost.contains(face)).collect();
    let mut received = only(&damaged, &own, &kept)?;

    stage.step("Check", "The file says it is a solid, so the check asks for a closed skin and lists every weak place.");
    received.solid = true;
    let found = weak_spots(&stage.shapes, &received, &Limits::CARS)?;
    received.solid = false;
    let parts = topology(&stage.shapes, &received)?;
    let subject = Subject::new(&stage.shapes, &received, &parts)?;
    let chains = subject.free_borders();
    let narrowest = subject.narrowest_faces(1)?.first().map_or(0.0, |face| face.size);
    let shortest = subject.shortest_edges(1).first().map_or(0.0, |edge| edge.size);
    drop(subject);
    let length: f64 = chains.iter().map(|chain| chain.length).sum();
    let expected = if bore { 2.0 * TAU * inner } else { TAU * (outer + inner) };
    let count = |flaw| found.count(flaw) as f64;
    stage.proof("Open borders", count(Flaw::OpenBorder), "", 2.0);
    stage.proof("Length of the open borders", length, "mm", expected);
    let thin = |yes: bool| if yes { 1.0 } else { 0.0 };
    // The notch leaves three square faces of its size, whose width is half of it, and nine edges of its size.
    stage.proof("Narrow faces", count(Flaw::NarrowFace), "", thin(step < 0.01) + 3.0 * thin(notch < 0.02));
    stage.proof("Short edges", count(Flaw::ShortEdge), "", 9.0 * thin(notch < 0.01) + 2.0 * thin(step < 0.01));
    stage.proof("Faces far longer than wide", count(Flaw::Sliver), "", 1.0);
    stage.proof("Narrowest face", narrowest, "mm", step.min(notch / 2.0));
    stage.proof("Shortest edge", shortest, "mm", step.min(notch));
    let good = weak_spots(&stage.shapes, &sound, &Limits::CARS)?;
    stage.proof("Weak places of the cover as drawn", good.weak.len() as f64, "", 0.0);

    stage.step("Show", "The findings are marked: red circles on the open borders, balls on short edges.");
    let apart = HALF[0] + 14.0;
    let shift = Vec3::X * apart;
    let left = moved(&mut stage.shapes, &sound, &Matrix { origin: -shift, ..Matrix::IDENTITY })?;
    stage.show("Cover as drawn", Look::Blue, left)?;
    let right = moved(&mut stage.shapes, &received, &Matrix { origin: shift, ..Matrix::IDENTITY })?;
    stage.show("Cover from the file (a skin with faults)", Look::Aluminium, right)?;
    marks::borders(stage, &parts, shift, 2.4)?;
    marks::short(stage, &found, shift, 6.0)?;
    let slivers: Vec<_> = found.weak.iter().filter(|one| one.flaw == Flaw::Sliver).collect();
    marks::lifted(stage, &parts, &slivers, shift, Vec3::Z * 30.0, "Sliver face, lifted out")?;
    lamp(stage, "As drawn", Vec3::new(-2.0 * apart - 2.0, -HALF[1], 0.0), 6.0, good.is_sound())?;
    lamp(stage, "From the file", Vec3::new(2.0 * apart + 2.0, -HALF[1], 0.0), 6.0, found.is_sound())
}
