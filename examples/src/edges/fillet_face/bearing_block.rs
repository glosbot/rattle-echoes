// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast bearing block: three rules say which of its many edges are round.

use super::{flat, painted};
use crate::draw::{arc, at, border, level, line, polygon, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Topology, Vec3, cut,
    edge::{Radius, Rounding, Rule, edges_by_rule, fillet},
    join, measure, topology,
};
use std::f64::consts::{FRAC_PI_4, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing_block",
    name: "Cast bearing block",
    about: "A block that holds a shaft, as it comes from the mould. Nobody picks its edges one by one: one rule takes all \
            inner edges, one the edges around one face, and one the edges between two sets of faces. Each rule gets its \
            own radius and its own colour.",
    look_at: "The copy beside it shows what each rule rounded: red all inner edges, yellow the two rims of the ring \
              face in front, green the top rim of the foot. The sharp block can be switched on to compare.",
    variants: &["all edges by a rule: of a face, between faces, all outer or inner ones"],
    settings: &[
        Setting::length("inner", "Radius of all inner edges", 3.0, 1.0, 4.0),
        Setting::length("face", "Radius around the ring face", 1.5, 0.5, 2.0),
        Setting::length("rim", "Radius of the rim of the foot", 3.0, 1.0, 5.0),
        Setting::length("bore", "Diameter of the bore", 26.0, 20.0, 32.0),
    ],
    build,
};

/// The foot: half its length and width, its height and the radius of its corners.
const FOOT: Vec3 = Vec3::new(65.0, 30.0, 12.0);
const CORNER: f64 = 10.0;
/// The bearing: half its width and depth, and the height of the shaft above the ground. The boss around the bore: how far
/// it stands out in front, and the width of its ring.
const HALF: f64 = 26.0;
const DEEP: f64 = 13.0;
const SHAFT: f64 = 42.0;
const BOSS: f64 = 8.0;
const RING: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (inner, around) = (values.number("inner")?, values.number("face")?);
    let (rim, bore) = (values.number("rim")?, values.number("bore")?);

    stage.step(
        "Sharp casting",
        "A foot with four screw holes, a round bearing with a boss on it, a rib at each side and the bore.",
    );
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-FOOT.x, -FOOT.y), at(FOOT.x, FOOT.y), CORNER)?;
    let foot = raise(shapes, &level(0.0), &[outline], FOOT.z)?;
    let upright = Frame { origin: Vec3::Y * DEEP, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let arch = border([
        line(at(-HALF, FOOT.z - 2.0), at(HALF, FOOT.z - 2.0))?,
        line(at(HALF, FOOT.z - 2.0), at(HALF, SHAFT))?,
        arc(at(0.0, SHAFT), HALF, 0.0, PI),
        line(at(-HALF, SHAFT), at(-HALF, FOOT.z - 2.0))?,
    ]);
    let arch = raise(shapes, &upright, &[arch], 2.0 * DEEP)?;
    let side = Frame { origin: Vec3::Y * 4.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut ribs = Vec::new();
    for turn in [-1.0, 1.0] {
        let (near, far) = (turn * (HALF - 2.0), turn * 54.0);
        let mut corners = vec![at(near, FOOT.z - 2.0), at(far, FOOT.z - 2.0), at(far, FOOT.z + 7.0), at(near, 40.0)];
        if turn < 0.0 {
            corners.reverse();
        }
        ribs.push(raise(shapes, &side, &[polygon(&corners)?], 8.0)?);
    }
    let nose = Vec3::new(0.0, -DEEP - BOSS, SHAFT);
    let boss = rod(shapes, nose, Vec3::new(0.0, 2.0 - DEEP, SHAFT), bore / 2.0 + RING)?;
    let whole = join(shapes, &[&foot, &arch, &ribs[0], &ribs[1], &boss])?;
    let mut drills = vec![rod(shapes, Vec3::new(0.0, -40.0, SHAFT), Vec3::new(0.0, 40.0, SHAFT), bore / 2.0)?];
    for (x, y) in [(-52.0, -18.0), (52.0, -18.0), (52.0, 18.0), (-52.0, 18.0)] {
        drills.push(rod(shapes, Vec3::new(x, y, -1.0), Vec3::new(x, y, FOOT.z + 1.0), 5.0)?);
    }
    let sharp = cut(shapes, &whole, &drills.iter().collect::<Vec<_>>())?;
    stage.before("Sharp casting", sharp.clone())?;

    stage.step("All inner edges", format!("The rule takes every hollow edge: {inner} mm, so metal flows well."));
    let one = stage.shapes.surfaces.len();
    let body = by_rule(stage, &sharp, inner, "inner", Rule::Inner)?;

    stage.step("Edges of one face", format!("Both rims of the ring face in front of the bearing get {around} mm."));
    let two = stage.shapes.surfaces.len();
    let faces = topology(&stage.shapes, &body)?;
    let front = flat(&stage.shapes, &faces, -Vec3::Y, DEEP + BOSS)?;
    let body = by_rule(stage, &body, around, "ring face", Rule::Face(front))?;

    stage.step(
        "Edges between two sets of faces",
        format!("The top of the foot against the walls around it: {rim} mm at the rim, the holes stay sharp."),
    );
    let three = stage.shapes.surfaces.len();
    let faces = topology(&stage.shapes, &body)?;
    let top = [flat(&stage.shapes, &faces, Vec3::Z, FOOT.z)?];
    let walls = walls(&faces);
    let unrounded = measure(&stage.shapes, &body)?.volume;
    let body = by_rule(stage, &body, rim, "rim", Rule::Between(&top, &walls))?;
    let last = stage.shapes.surfaces.len();
    stage.show("Bearing block", Look::Aluminium, body.clone())?;

    stage
        .step("What each rule rounded", "A copy of the skin beside it with the new faces in the colour of their rule.");
    let sets = [
        ("inner edges", Look::Red, one..two),
        ("ring face", Look::Yellow, two..three),
        ("rim", Look::Green, three..last),
    ];
    painted(stage, "Painted copy", &body, Vec3::X * 150.0, Look::Grey, &sets)?;

    // By hand, the rim alone: what a ball takes of a square edge, times the way that the middle of that goes
    let k = 1.0 - FRAC_PI_4;
    let inwards = rim * (5.0 / 6.0 - FRAC_PI_4) / k;
    let way = 4.0 * (FOOT.x + FOOT.y - 2.0 * CORNER) + TAU * (CORNER - inwards);
    let lost = unrounded - measure(&stage.shapes, &body)?.volume;
    stage.proof("Material that the rounding of the rim takes away", lost, "mm³", k * rim * rim * way);
    Ok(())
}

/// The walls around the foot: the faces whose middle lies on its outline, halfway up.
fn walls(faces: &Topology) -> Vec<u32> {
    let at_side = |face: &echoes_kernel::Face| {
        let p = face.centre;
        (p.z - FOOT.z / 2.0).abs() < 1.0 && (p.x.abs() > FOOT.x - CORNER || p.y.abs() > FOOT.y - 0.1)
    };
    (0..).zip(&faces.faces).filter(|(_, face)| at_side(face)).map(|(number, _)| number).collect()
}

/// One rounding of all edges that a rule means.
fn by_rule(stage: &mut Stage, body: &Body, radius: f64, name: &str, rule: Rule) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?;
    let edges = edges_by_rule(&stage.shapes, &faces, &rule)?;
    stage.note(format!("Edges of the {name} rule"), edges.len() as f64, "");
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    fillet(&mut stage.shapes, body, &faces, &[rounding], true)
}
