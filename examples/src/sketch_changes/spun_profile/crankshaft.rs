// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A crankshaft inside the smallest round bar that it can be turned and milled from.

use super::{drawn, outlines, turned};
use crate::draw::{arc, at, border, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Frame, Result, Vec3, curve::Segment, join, measure};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "crankshaft",
    name: "Crankshaft and its blank",
    about: "A two-throw crankshaft with counterweights. Before a lathe can start, one has to know how thick the blank \
            has to be at every place along the shaft: that is the largest outline of the finished part turned around its \
            main axis. The clear body is the blank with the allowance that is machined off, open by a quarter.",
    look_at: "The orange wires are the exact outline: everything of the shaft stays inside it and touches it somewhere \
              at every place along the axis. Move the throw, the counterweight and the allowance and watch the blank.",
    variants: &["largest outline of a turned body, for lathes"],
    settings: &[
        Setting::length("throw", "Distance of the crank pins from the axis", 24.0, 18.0, 32.0),
        Setting::length("weight", "Radius of the counterweights", 38.0, 32.0, 48.0),
        Setting::length("pin", "Diameter of the crank pins", 22.0, 16.0, 26.0),
        Setting::length("allowance", "Allowance of the blank", 1.0, 0.5, 3.0),
    ],
    build,
};

/// The radius of the main journals and how much material the webs have around a pin.
const JOURNAL: f64 = 15.0;
const AROUND: f64 = 5.0;
const AXIS: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::X };

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (throw, weight, pin) = (values.number("throw")?, values.number("weight")?, values.number("pin")? / 2.0);
    let boss = pin + AROUND;
    let allowance = values.number("allowance")?;

    stage.step(
        "Crankshaft",
        "Journals on the axis, two crank pins half a turn apart and four webs with counterweights.",
    );
    // Pieces along the axis: where each begins and ends, and its radius. Neighbours reach 1 mm into the webs.
    let journals = [
        (-20.0, 1.0, 10.0),
        (0.0, 21.0, JOURNAL),
        (71.0, 93.0, JOURNAL),
        (143.0, 167.0, JOURNAL),
        (166.0, 175.0, 28.0),
    ];
    let mut shaft: Option<Body> = None;
    let mut add = |stage: &mut Stage, piece: Body| -> Result<()> {
        shaft = Some(match shaft.take() {
            Some(body) => join(&stage.shapes, &[&body, &piece])?,
            None => piece,
        });
        Ok(())
    };
    for (from, to, radius) in journals {
        let piece = rod(&mut stage.shapes, Vec3::X * from, Vec3::X * to, radius)?;
        add(stage, piece)?;
    }
    for (start, way) in [(20.0, 1.0), (92.0, -1.0)] {
        for web in [start, start + 42.0] {
            let piece = web_at(stage, web, way * throw, weight, boss)?;
            add(stage, piece)?;
        }
        let middle = Vec3::new(0.0, 0.0, way * throw);
        let piece = rod(&mut stage.shapes, middle + Vec3::X * (start + 9.0), middle + Vec3::X * (start + 43.0), pin)?;
        add(stage, piece)?;
    }
    let shaft = shaft.ok_or_else(|| echoes_kernel::Error::broken("no shaft"))?;
    stage.show("Crankshaft", Look::Steel, shaft.clone())?;

    stage.step("Outline", "The largest distance from the main axis at every place along it.");
    let found = outlines(&stage.shapes, &shaft, &AXIS)?;

    stage.step(
        "Blank",
        "The outline with the machining allowance all round, turned around the axis, open by a quarter.",
    );
    let stock = vec![with_allowance(&found[0], allowance)?];
    let blank = turned(&mut stage.shapes, &stock, &AXIS, Vec3::Z, 90.0, 360.0)?;
    let whole = turned(&mut stage.shapes, &stock, &AXIS, Vec3::Z, 0.0, 360.0)?;
    let lines = drawn(&mut stage.shapes, &found, &AXIS, Vec3::Z, 1.0)?;
    let front = drawn(&mut stage.shapes, &found, &AXIS, -Vec3::Y, 1.0)?;
    stage.mark("Outline, top", lines)?;
    stage.mark("Outline, front", front)?;
    stage.show("Blank, open by a quarter", Look::Clear, blank)?;

    // Every piece is round about a line along the axis, so the blank is a stack of discs
    let web = weight.max(throw + boss);
    let crank = throw + pin;
    let discs = [(20.0, 10.0), (20.0, JOURNAL), (10.0, web), (32.0, crank), (10.0, web), (20.0, JOURNAL)];
    let rest = [(10.0, web), (32.0, crank), (10.0, web), (22.0, JOURNAL), (9.0, 28.0)];
    let discs: Vec<(f64, f64)> = discs.into_iter().chain(rest).collect();
    // With the allowance every step moves by it towards the thinner disc, and both ends move out
    let formula: f64 = (0..discs.len())
        .map(|i| {
            let (long, r) = discs[i];
            let beside = [i.checked_sub(1), Some(i + 1)].map(|k| k.and_then(|k| discs.get(k)));
            let long = beside.iter().fold(long, |long, other| match other {
                Some((_, other)) if *other > r => long - allowance,
                _ => long + allowance,
            });
            PI * (r + allowance).powi(2) * long
        })
        .sum();
    let size = measure(&stage.shapes, &whole)?.volume;
    stage.proof("Volume of the blank with its allowance", size, "mm³", formula);
    let part = measure(&stage.shapes, &shaft)?.volume;
    stage.note("Volume of the crankshaft", part, "mm³");
    stage.note("Share of the blank that becomes chips", (1.0 - part / size) * 100.0, "");
    Ok(())
}

/// The outline of a shaft of discs, moved out by the allowance: each disc becomes thicker, and each step moves towards
/// the thinner side.
fn with_allowance(outline: &[Segment], by: f64) -> Result<Vec<Segment>> {
    // The lines along the axis: from where to where, and how far out
    let discs: Vec<(f64, f64, f64)> = outline
        .iter()
        .filter_map(|piece| {
            let (a, b) = (piece.start_point(), piece.end_point());
            ((a.y - b.y).abs() < 1e-9 && a.y > 0.0).then(|| (a.x.min(b.x), a.x.max(b.x), a.y))
        })
        .collect();
    let mut corners = Vec::new();
    for (i, &(from, to, r)) in discs.iter().enumerate() {
        let start = match i.checked_sub(1).map(|k| discs[k].2) {
            Some(before) if before > r => from + by,
            _ => from - by,
        };
        let end = match discs.get(i + 1) {
            Some(next) if next.2 > r => to - by,
            _ => to + by,
        };
        corners.extend([at(start, r + by), at(end, r + by)]);
    }
    let (first, last) = (corners[0], corners[corners.len() - 1]);
    let corners: Vec<Vec3> = [at(first.x, 0.0)].into_iter().chain(corners).chain([at(last.x, 0.0)]).collect();
    corners.windows(2).map(|pair| line(pair[0], pair[1])).collect()
}

/// A web from x to x + 10: round the pin above and round the axis below, where the counterweight is.
fn web_at(stage: &mut Stage, x: f64, throw: f64, weight: f64, boss: f64) -> Result<Body> {
    // The plane of the web: its x is the world's y, its y is the throw's way
    let up = throw.signum();
    let place = Frame { origin: Vec3::X * x, x: Vec3::Y * up, y: Vec3::Z * up, z: Vec3::X };
    let high = throw.abs();
    let outline = border([
        arc(at(0.0, 0.0), weight, PI, TAU),
        line(at(weight, 0.0), at(boss, high))?,
        arc(at(0.0, high), boss, 0.0, PI),
        line(at(-boss, high), at(-weight, 0.0))?,
    ]);
    raise(&mut stage.shapes, &place, &[outline], 10.0)
}
