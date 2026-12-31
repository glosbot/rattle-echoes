// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A milk jug: turned from an outline, with a pulled spout, a wall, a sharp foot and a handle bridged between two faces.

use super::{CAGE, EXACT, bars};
use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::form::{
    Cage, Creased, End, Faces, Falloff, Limits, Wall, Way, bridge, crease, extrude_faces, faces_with, move_faces,
    pull_soft, smooth_body, thicken, turned,
};
use echoes_kernel::{Axis, Body, Frame, Matrix, Result, Vec3, cut, moved, scale, turn};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "jug",
    name: "Milk jug",
    about: "A jug sculpted from one cage. An outline turned in twelve steps is the start; two points of the rim are pulled \
            out for the spout, the skin gets a wall, the edge of the foot is made sharp, and a handle grows out of two \
            faces of the outer wall until a bridge joins them.",
    look_at: "The bars and cubes are the cage: few points carry the whole shape. The copy cut open shows the wall and that the handle is \
              one piece with it. Pull the spout, widen the belly, make the foot round.",
    variants: &[CAGE, EXACT],
    settings: &[
        Setting::length("belly", "Radius of the belly", 48.0, 40.0, 58.0),
        Setting::length("spout", "Reach of the spout", 26.0, 8.0, 36.0),
        Setting::length("handle", "Distance of the handle", 36.0, 30.0, 48.0),
        Setting::length("wall", "Thickness of the wall", 4.0, 3.0, 6.0),
        Setting::switch("foot", "Sharp edge at the foot", true),
    ],
    build,
};

const HEIGHT: f64 = 150.0;
/// The outline from the rim down to the middle of the floor: shares of the belly and of the height.
const OUTLINE: [[f64; 2]; 7] =
    [[0.80, 1.0], [0.72, 0.86], [0.92, 0.62], [1.08, 0.36], [0.98, 0.12], [0.70, 0.0], [0.0, 0.0]];
const AROUND: u32 = 12;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let belly = values.number("belly")?;

    stage.step("Turned outline", "Seven points turned in twelve steps around the axis: an open cage of 72 faces.");
    let outline = OUTLINE.map(|[r, z]| Vec3::new(r * belly, 0.0, z * HEIGHT));
    // Half a step aside, so that a row of faces looks to the back, where the handle comes
    let half = PI / f64::from(AROUND);
    let start = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, half)?;
    let cage = turned(&outline.map(|p| start.point(p)), false, &Frame::WORLD, TAU, AROUND, false)?;
    let skin = body(stage, &cage)?;
    stage.before("Skin of the turned cage", skin)?;

    stage.step(
        "Spout",
        "Two points of the rim are pulled out and up; those around them follow, less with each millimetre.",
    );
    let front = |p: &Vec3| p.z > HEIGHT - 1.0 && p.x > 0.0 && p.y.abs() < 0.4 * p.x;
    let points: Vec<u32> = (0..cage.points.len() as u32).filter(|i| front(&cage.points[*i as usize])).collect();
    let reach = values.number("spout")?;
    let out = Matrix { origin: Vec3::new(reach, 0.0, 0.35 * reach), ..Matrix::IDENTITY };
    let cage = pull_soft(&cage, &points, &out, 0.9 * belly, Falloff::Smooth)?;

    stage.step(
        "Wall and foot",
        "The skin gets a second layer inside. The ring of edges around the floor is made sharp.",
    );
    let mut cage = thicken(&cage, -values.number("wall")?, Wall::Smooth)?.cage;
    if values.is_on("foot")? {
        let on_foot = |i: u32| {
            let p = cage.points[i as usize];
            p.z.abs() < 1e-6 && p.x.hypot(p.y) > 1.0
        };
        let ring: Vec<[u32; 2]> = cage.edges().into_iter().filter(|[a, b]| on_foot(*a) && on_foot(*b)).collect();
        cage = crease(&cage, &ring, f64::INFINITY)?;
    }

    stage.step("Handle", "One face near the top and one below are extruded, turned towards each other and bridged.");
    let away = values.number("handle")?;
    let (cage, top) = arm(cage, 0.74, Vec3::new(-belly - away, 0.0, 0.80 * HEIGHT), -PI / 2.0)?;
    let (cage, low) = arm(cage, 0.24, Vec3::new(-belly - away, 0.0, 0.36 * HEIGHT), PI / 2.0)?;
    let cage = bridge(&cage, End::Faces(&[top]), End::Faces(&[low]), 2, 0)?.cage;
    let wires = bars(&mut stage.shapes, &cage, 1.2)?;
    stage.mark("Cage", wires)?;

    stage.step("Exact body", "The smooth surface of the cage as spline faces that share their edges: one solid.");
    let (jug, smooth) = smooth_body(&mut stage.shapes, &cage, Faces::Large, &Limits::default())?;
    stage.show("Jug", Look::White, jug.clone())?;
    stage.note("Faces of the cage", cage.faces.len() as f64, "");
    stage.note("Spline faces of the body", smooth.faces.faces.len() as f64, "");
    stage.note("Largest distance from the true surface", smooth.gap, "mm");

    stage.step(
        "Cut open",
        "The exact body takes every other operation. Here a block takes the front half of a copy away.",
    );
    let front = block(&mut stage.shapes, Vec3::new(-300.0, -300.0, -50.0), Vec3::new(300.0, 0.0, 300.0))?;
    let open = cut(&stage.shapes, &jug, &[&front])?;
    let aside = Matrix { origin: Vec3::new(belly * 3.6 + away, 0.0, 0.0), ..Matrix::IDENTITY };
    let open = moved(&mut stage.shapes, &open, &aside)?;
    stage.show("Jug, cut open", Look::Blue, open)
}

fn body(stage: &mut Stage, cage: &Cage) -> Result<Body> {
    Ok(smooth_body(&mut stage.shapes, cage, Faces::Large, &Limits::default())?.0)
}

/// Extrudes the face at the back at a share of the height, and puts the end at a place, smaller and turned around the
/// y axis. Gives the number of the end too.
fn arm(cage: Cage, share: f64, to: Vec3, angle: f64) -> Result<(Cage, u32)> {
    let back = |m: Vec3| m.x < 0.0 && m.y.abs() < 1.0 && (m.z / HEIGHT - share).abs() < 0.08;
    // The outer face is farther from the axis than that of the inner layer
    let found = faces_with(&cage, back)?;
    let face = found.into_iter().min_by(|a, b| cage.middle(*a).x.total_cmp(&cage.middle(*b).x));
    let face = face.ok_or_else(|| echoes_kernel::Error::broken("no face for the handle"))?;
    let grown = extrude_faces(&cage, &[face], Way::Along(-Vec3::X * 14.0), 1, Creased::default())?;
    let small = scale(grown.cage.middle(face), 0.62)?;
    let cage = move_faces(&grown.cage, &[face], &small)?;
    let grown = extrude_faces(&cage, &[face], Way::Along(-Vec3::X * 10.0), 1, Creased::default())?;
    let middle = grown.cage.middle(face);
    let turned = turn(&Axis { origin: middle, direction: Vec3::Y }, angle)?;
    let there = Matrix { origin: to - middle, ..Matrix::IDENTITY };
    Ok((move_faces(&grown.cage, &[face], &turned.then(&there))?, face))
}
