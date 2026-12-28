// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A power plug whose roundings all get another radius: sharp, gently rounded and very round.

use crate::draw::{at, level, line, raise, rectangle, rod, together};
use crate::faces::history::pick::{Seen, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    face::round_face,
    join, measure, moved,
    solid::{End, PathCorners, Pipe, PipeSection, cone, pipe, sphere},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "plug",
    name: "Plug housing in three roundnesses",
    about: "The housing of a power plug was drawn with roundings of 4 mm on every edge. The same finished body is made \
            sharp, gently rounded and very round, only by giving its round faces another radius.",
    look_at: "From left to right: all radii 0, the small radius and the large one. Yellow are the faces that got the \
              new radius. The flat faces shrink as they grow, while pins, screw and cable stay put. Change both radii.",
    variants: &["round faces: a hole becomes wider, a rounding gets another radius"],
    settings: &[
        Setting::length("small", "Radius of the middle plug", 3.0, 1.0, 5.0),
        Setting::length("large", "Radius of the right plug", 8.0, 6.0, 9.0),
    ],
    build,
};

/// The width, length and height of the housing, the radius it was drawn with, and where its screw sits.
const WIDE: f64 = 44.0;
const LONG: f64 = 44.0;
const HIGH: f64 = 26.0;
const DRAWN: f64 = 4.0;
const SCREW: Vec3 = Vec3::new(0.0, 22.0, 0.0);

/// The housing with all its edges rounded by this radius; 0 leaves them sharp. Its screw hole is not rounded.
fn housing(shapes: &mut Shapes, radius: f64) -> Result<Body> {
    let sharp = raise(shapes, &level(0.0), &[rectangle(at(-WIDE / 2.0, 0.0), at(WIDE / 2.0, LONG))?], HIGH)?;
    let body = if radius > 0.0 {
        let own = topology(shapes, &sharp)?;
        let all =
            Rounding { edges: (0..own.edges.len() as u32).collect(), radius: Radius::Constant(radius), smooth: false };
        fillet(shapes, &sharp, &own, &[all], true)?
    } else {
        sharp
    };
    let hole = rod(shapes, SCREW + Vec3::Z * (HIGH - 9.0), SCREW + Vec3::Z * (HIGH + 5.0), 4.0)?;
    cut(shapes, &body, &[&hole])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (small, large) = (values.number("small")?, values.number("large")?);

    stage.step(
        "Housing as drawn",
        format!("A plug body {WIDE} x {LONG} x {HIGH} mm with a screw hole, every other edge rounded with {DRAWN} mm."),
    );
    let drawn = housing(&mut stage.shapes, DRAWN)?;
    stage.before("Housing as drawn", drawn.clone())?;
    let own = topology(&stage.shapes, &drawn)?;
    let rounds = chosen(&stage.shapes, &own, is_rounding)?;

    for (name, radius, place) in [("Sharp", 0.0, -68.0), ("Gently rounded", small, 0.0), ("Very round", large, 68.0)] {
        stage.step(
            format!("{name}: radius {radius} mm"),
            format!(
                "All {} round faces get a radius of {radius} mm; the flat faces grow or shrink with them.",
                rounds.len()
            ),
        );
        let new = round_face(&mut stage.shapes, &drawn, &own, &rounds, radius)?;
        let is = measure(&stage.shapes, &new)?.volume;
        stage.proof(
            format!("Volume of the plug {name}, against the formula of a rounded box"),
            is,
            "mm³",
            volume(radius),
        );
        if radius > 0.0 {
            // Yellow: the faces that got the new radius.
            let own = topology(&stage.shapes, &new)?;
            let bent = chosen(&stage.shapes, &own, is_rounding)?;
            let flat: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !bent.contains(face)).collect();
            put(stage, &format!("{name} flat faces"), Look::White, only(&new, &own, &flat)?, place)?;
            put(stage, &format!("{name} roundings"), Look::Yellow, only(&new, &own, &bent)?, place)?;
        } else {
            put(stage, &format!("{name} housing"), Look::White, new, place)?;
        }
        fittings(stage, name, place)?;
    }
    Ok(())
}

/// A box with all edges rounded is an inner box with a layer of the radius around it: slabs on its faces, quarter
/// cylinders along its edges and eighths of a ball at its corners. The screw hole is taken off.
fn volume(radius: f64) -> f64 {
    let [a, b, c] = [WIDE, LONG, HIGH].map(|side| side - 2.0 * radius);
    let slabs = 2.0 * radius * (a * b + b * c + c * a);
    let round = PI * radius * radius * (a + b + c) + 4.0 / 3.0 * PI * radius.powi(3);
    a * b * c + slabs + round - PI * 16.0 * 9.0
}

/// Everything curved except the wall of the screw hole.
fn is_rounding(face: &Seen) -> bool {
    !face.is_flat() && (face.centre.x - SCREW.x).hypot(face.centre.y - SCREW.y) > 6.0
}

/// Pins, screw and cable of one plug, at their place in the row.
fn fittings(stage: &mut Stage, name: &str, place: f64) -> Result<()> {
    let mut pins = Vec::new();
    for x in [-9.5, 9.5] {
        let tip = Vec3::new(x, -19.0, HIGH / 2.0);
        let shaft = rod(&mut stage.shapes, tip, Vec3::new(x, 0.0, HIGH / 2.0), 2.4)?;
        let nose = sphere(&mut stage.shapes, tip, 2.4)?;
        pins.push(join(&stage.shapes, &[&shaft, &nose])?);
    }
    put(stage, &format!("{name} pins"), Look::Brass, together(&pins)?, place)?;

    let head = rod(&mut stage.shapes, SCREW + Vec3::Z * (HIGH - 9.0), SCREW + Vec3::Z * (HIGH - 1.0), 3.8)?;
    let slot = Vec3::new(-5.0, -0.8, HIGH - 3.0) + SCREW;
    let slot = crate::draw::block(&mut stage.shapes, slot, slot + Vec3::new(10.0, 1.6, 4.0))?;
    let screw = cut(&stage.shapes, &head, &[&slot])?;
    put(stage, &format!("{name} screw"), Look::Steel, screw, place)?;

    let start = Vec3::new(0.0, 44.0, HIGH / 2.0);
    let end = |y: f64, radius| End { centre: start + Vec3::Y * y, radius };
    let boot = cone(&mut stage.shapes, end(0.0, 6.5), end(18.0, 4.0))?;
    let way = [line(start + Vec3::Y * 18.0, start + Vec3::new(0.0, 42.0, 0.0))?];
    let cable =
        Pipe { path: &way, section: PipeSection::Round, size: 7.0, wall: None, corners: PathCorners::Cut, part: 1.0 };
    let cable = pipe(&mut stage.shapes, &cable)?;
    let cable = join(&stage.shapes, &[&boot, &cable])?;
    put(stage, &format!("{name} cable"), Look::Black, cable, place)
}

fn put(stage: &mut Stage, name: &str, look: Look, body: Body, place: f64) -> Result<()> {
    let shift = Matrix { origin: Vec3::X * place, ..Matrix::IDENTITY };
    let body = moved(&mut stage.shapes, &body, &shift)?;
    stage.show(name, look, body)
}
