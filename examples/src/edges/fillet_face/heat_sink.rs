// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A heat sink whose fins end in half rounds: a full round takes the place of each flat fin tip.

use super::painted;
use crate::draw::{at, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Frame, Result, Topology, Vec3, cut, edge::full_round, measure, topology};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "heat_sink",
    name: "Heat sink with round fin tips",
    about: "A finned block that carries heat away from a power part under it. Sharp fin tips cut fingers and break off, \
            so each flat tip becomes one half round: the ball touches both sides of the fin and the tip at once and takes \
            the place of the tip. No radius is given, it follows from the fin.",
    look_at: "The copy on the right shows in red the faces that are new. Switch on the sharp heat sink to see what was \
              there. Fins that lean or are thicker at the root get smaller or larger rounds by themselves.",
    variants: &["a whole face becomes round (full round)"],
    settings: &[
        Setting::count("fins", "Fins", 7, 4, 9),
        Setting::length("tip", "Width of a fin at the tip", 2.5, 1.5, 4.0),
        Setting::length("height", "Height of the fins", 24.0, 14.0, 30.0),
        Setting::angle("lean", "Lean of the outermost fins", 14.0, 0.0, 18.0),
        Setting::length("length", "Length", 45.0, 30.0, 70.0),
    ],
    build,
};

/// Thickness of the base plate, what each flank of a fin slants against its middle, and the room for the screws.
const BASE: f64 = 6.0;
const DRAFT: f64 = 2.0 * PI / 180.0;
const EAR: f64 = 13.0;

/// One fin: the middle of its root, how far its tip stands aside, and the widths at root and tip.
struct Fin {
    foot: f64,
    aside: f64,
    root: f64,
    tip: f64,
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, tip, height) = (values.count("fins")?, values.number("tip")?, values.number("height")?);
    let (lean, length) = (values.angle("lean")?, values.number("length")?);
    let root = tip + 2.0 * height * DRAFT.tan();
    let pitch = root + 3.5;
    let middle = f64::from(count - 1) / 2.0;
    let fins: Vec<Fin> = (0..count)
        .map(|i| {
            let share = (f64::from(i) - middle) / middle;
            Fin { foot: (f64::from(i) - middle) * pitch, aside: height * (lean * share).tan(), root, tip }
        })
        .collect();
    let half = middle * pitch + root / 2.0 + EAR;

    stage.step(
        "Sharp heat sink",
        format!("A base of {BASE} mm with {count} fins that fan out, pushed along {length} mm, and four screw holes."),
    );
    let mut outline = vec![at(-half, 0.0), at(half, 0.0), at(half, BASE)];
    for fin in fins.iter().rev() {
        outline.push(at(fin.foot + fin.root / 2.0, BASE));
        outline.push(at(fin.foot + fin.aside + fin.tip / 2.0, BASE + height));
        outline.push(at(fin.foot + fin.aside - fin.tip / 2.0, BASE + height));
        outline.push(at(fin.foot - fin.root / 2.0, BASE));
    }
    outline.push(at(-half, BASE));
    let shapes = &mut stage.shapes;
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let block = raise(shapes, &upright, &[polygon(&outline)?], length)?;
    let mut drills = Vec::new();
    for x in [-half + 5.5, half - 5.5] {
        for y in [-7.0, 7.0 - length] {
            drills.push(rod(shapes, Vec3::new(x, y, -1.0), Vec3::new(x, y, BASE + 1.0), 2.25)?);
        }
    }
    let sharp = cut(shapes, &block, &drills.iter().collect::<Vec<_>>())?;
    stage.before("Sharp heat sink", sharp.clone())?;

    stage.step(
        "Full round on every fin",
        "For each fin the two flanks and the tip are named. The tip goes away, and a round face that touches all three \
         takes its place.",
    );
    let first = stage.shapes.surfaces.len();
    let (mut body, mut lost) = (sharp.clone(), 0.0);
    for fin in &fins {
        let faces = topology(&stage.shapes, &body)?;
        let [left, top, right] = three(&faces, fin, height, length)?;
        body = full_round(&mut stage.shapes, &body, &faces, &[left], &[top], &[right])?;
        lost += length * taken(fin, height);
    }
    let last = stage.shapes.surfaces.len();
    stage.show("Heat sink", Look::Aluminium, body.clone())?;

    stage.step("New faces in red", "A copy of its skin beside it: red is what the full rounds have made.");
    let aside = Vec3::X * (2.0 * half + 12.0);
    painted(stage, "Painted copy", &body, aside, Look::Aluminium, &[("full rounds", Look::Red, first..last)])?;

    let before = measure(&stage.shapes, &sharp)?.volume;
    stage.proof("Volume of the heat sink", measure(&stage.shapes, &body)?.volume, "mm³", before - lost);
    let (one, other) = corners(&fins[0], height);
    stage.note("Radius of an outer fin, from its width and flanks", radius(&fins[0], one, other), "mm");
    Ok(())
}

/// The numbers of the left flank, the tip and the right flank of a fin: the faces whose middles lie there.
fn three(faces: &Topology, fin: &Fin, height: f64, length: f64) -> Result<[u32; 3]> {
    let near = |x: f64, z: f64| {
        let place = Vec3::new(x, -length / 2.0, z);
        let far = |face: &echoes_kernel::Face| (face.centre - place).length();
        let all = (0..).zip(&faces.faces).min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        all.map(|(number, _)| number).ok_or_else(|| Error::broken("a body without faces"))
    };
    let flank = |turn: f64| near(fin.foot + fin.aside / 2.0 + turn * (fin.root + fin.tip) / 4.0, BASE + height / 2.0);
    Ok([flank(-1.0)?, near(fin.foot + fin.aside, BASE + height)?, flank(1.0)?])
}

/// The angles in the material between the tip and the two flanks.
fn corners(fin: &Fin, height: f64) -> (f64, f64) {
    let wider = (fin.root - fin.tip) / 2.0;
    let angle = |x: f64| (x / x.hypot(height)).acos();
    (angle(-wider - fin.aside), angle(-wider + fin.aside))
}

fn radius(fin: &Fin, one: f64, other: f64) -> f64 {
    fin.tip / (1.0 / (one / 2.0).tan() + 1.0 / (other / 2.0).tan())
}

/// The area of the cross-section that a full round takes away from a fin.
fn taken(fin: &Fin, height: f64) -> f64 {
    let (one, other) = corners(fin, height);
    let r = radius(fin, one, other);
    let corner = |angle: f64| r * r * (1.0 / (angle / 2.0).tan() - (PI - angle) / 2.0);
    corner(one) + corner(other)
}
