// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bracket as it comes from the foundry: no edge of it is sharp, neither the outer nor the inner ones.

use super::{corner, edges, round, same};
use crate::draw::{arc, at, border, level, line, polygon, raise, rectangle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, cut,
    edge::{Radius, Rounding, fillet, tangent_chain},
    join, measure, moved, topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bracket",
    name: "Cast bearing bracket",
    about: "A bracket that carries a shaft. Molten metal does not flow into sharp corners, and a sharp inner corner \
            cracks under load, so nearly every edge of a casting is round. At outer edges the rounding takes material \
            away, at inner ones it adds some.",
    look_at: "The grey one is the same bracket with sharp edges. Look at the corners of the foot, where three roundings \
              meet, and follow the hollow edge around the rib: it is one chain, up the wall and down again. Set the upright edges to the radius \
              of the outer ones, 2 mm, and the corners of the foot become parts of a ball.",
    variants: &[
        "straight edge between flat faces, outer",
        "straight edge, inner (adds material)",
        "circle: rim of a pin or hole",
        "chain of edges that go on into each other",
        "corner of three, same radius, ball",
        "corner of three with different radii",
    ],
    settings: &[
        Setting::length("outer", "Radius of the outer edges", 2.0, 0.5, 2.0),
        Setting::length("inner", "Radius of the inner edges", 3.5, 1.0, 4.0),
        Setting::length("upright", "Radius of the upright edges of the foot", 7.0, 2.0, 10.0),
    ],
    build,
};

/// Half the width and depth of the foot, and its height.
const FOOT: Vec3 = Vec3::new(32.0, 19.0, 7.0);
/// The wall: half its width, which is also the radius of its top, its front, its back, and the height of the shaft.
const WALL: f64 = 18.0;
const FRONT: f64 = 3.0;
const BACK: f64 = 12.0;
const SHAFT: f64 = 32.0;
/// Half the thickness of the rib.
const RIB: f64 = 3.5;
/// The rounding of the rib is smaller than that of the wall, over which it runs.
const SMALLER: f64 = 0.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outer, inner, upright) = (values.number("outer")?, values.number("inner")?, values.number("upright")?);

    stage.step(
        "Sharp shape",
        "A foot, a wall with a round top and a rib in front, with holes for the shaft and four screws.",
    );
    let shapes = &mut stage.shapes;
    let foot = rectangle(at(-FOOT.x, -FOOT.y), at(FOOT.x, FOOT.y))?;
    let foot = raise(shapes, &level(0.0), &[foot], FOOT.z)?;
    // Seen from the front: x to the right, y up.
    let upstairs = Frame { origin: Vec3::Y * BACK, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let arch = border([
        line(at(-WALL, 0.0), at(WALL, 0.0))?,
        line(at(WALL, 0.0), at(WALL, SHAFT))?,
        arc(at(0.0, SHAFT), WALL, 0.0, PI),
        line(at(-WALL, SHAFT), at(-WALL, 0.0))?,
    ]);
    let wall = raise(shapes, &upstairs, &[arch], BACK - FRONT)?;
    // Seen from the right: the rib falls towards the front.
    let aside = Frame { origin: Vec3::X * -RIB, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let rib = polygon(&[at(-14.0, 1.0), at(FRONT + 1.0, 1.0), at(FRONT + 1.0, 17.0), at(-14.0, 11.5)])?;
    let rib = raise(shapes, &aside, &[rib], 2.0 * RIB)?;
    let mut drills = vec![rod(shapes, Vec3::new(0.0, 0.0, SHAFT), Vec3::new(0.0, 40.0, SHAFT), 9.0)?];
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let place = Vec3::new(x * 26.5, y * 12.0, 0.0);
        drills.push(rod(shapes, place - Vec3::Z, place + Vec3::Z * 20.0, 2.0)?);
    }
    let drills: Vec<&Body> = drills.iter().collect();
    let two = join(shapes, &[&foot, &wall])?;
    let two = cut(shapes, &two, &drills)?;
    let sharp = join(shapes, &[&two, &rib])?;
    stage.before("Bracket with sharp edges", sharp.clone())?;

    stage.step(
        "Outer edges",
        format!(
            "{upright} mm at the upright edges of the foot, {outer} mm at its rim, along both arches of the wall, at the \
             hole for the shaft and on the rib. Material goes away."
        ),
    );
    let upright_edge = |p: Vec3| same(p.x.abs(), FOOT.x) && same(p.y.abs(), FOOT.y);
    let rim = |p: Vec3| same(p.z, FOOT.z) && (same(p.x.abs(), FOOT.x) || same(p.y.abs(), FOOT.y));
    let arches = |p: Vec3| p.z > FOOT.z && (same(p.y, BACK) || same(p.y, FRONT));
    let body = round(&mut stage.shapes, &two, &[(&upright_edge, upright), (&|p| rim(p) || arches(p), outer)])?;
    let ridge = |p: Vec3| p.z > 2.0 && p.y < FRONT;
    let rib = round(&mut stage.shapes, &rib, &[(&ridge, outer)])?;

    stage.step(
        "Inner edges",
        format!(
            "{inner} mm around the foot of the wall, and then {} mm around the whole rib: along the foot, up the wall and \
             over its back. Material is added.",
            inner * SMALLER
        ),
    );
    let around = |p: Vec3| same(p.z, FOOT.z) && p.x.abs() < WALL + 0.5 && p.y.abs() < BACK + 0.5;
    let body = round(&mut stage.shapes, &body, &[(&around, inner)])?;
    let body = join(&stage.shapes, &[&body, &rib])?;
    let faces = topology(&stage.shapes, &body)?;
    let first = edges(&faces, |p| same(p.z, FOOT.z) && same(p.x, RIB));
    let around = tangent_chain(&stage.shapes, &faces, &first)?;
    let around = Rounding { edges: around, radius: Radius::Constant(inner * SMALLER), smooth: false };
    let body = fillet(&mut stage.shapes, &body, &faces, &[around], true)?;
    stage.show("Bracket", Look::Blue, body)?;

    stage.step("Sharp one beside it", "The same bracket before all this, to compare.");
    let away = Matrix { origin: Vec3::new(69.0, 13.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &sharp, &away)?;
    stage.show("Bracket with sharp edges, beside it", Look::Grey, twin)?;

    // The foot alone can be worked out by hand: a cross-section times the way of its middle.
    let before = measure(&stage.shapes, &foot)?.volume;
    let foot = round(&mut stage.shapes, &foot, &[(&upright_edge, upright), (&rim, outer)])?;
    let lost = before - measure(&stage.shapes, &foot)?.volume;
    let ((tall, _), (flat, middle)) = (corner(upright), corner(outer));
    let way = 4.0 * (FOOT.x + FOOT.y - 2.0 * upright) + TAU * (upright - middle);
    stage.proof("Material that the foot alone loses", lost, "mm³", 4.0 * FOOT.z * tall + flat * way);
    Ok(())
}
