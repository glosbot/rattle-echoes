// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The clear diffuser in front of the lights, printed in one piece.
//!
//! A web of 0.6 mm carries everything. Where light comes through, at the ring and at the iceberg, it is thicker and
//! rises into the openings of the black mask that lies on it. A rim and three shoulders with screws hold the whole front
//! firmly to the shell. It is printed with its flat rear side down.

use super::TwoBoards;
use crate::contract::Entry;
use crate::flat::{Ray, Span, both_sides, polar};
use crate::parts::prism;
use crate::solids::{Bench, height};
use cad::*;
use num::functions::{cos, sin};
use std::f64::consts::PI;

/// Pieces that are joined reach so far into each other.
const INTO: f64 = 0.05;
/// Tools reach so far past what they cut.
const PAST: f64 = 0.1;
/// Larger than any iceberg, and smaller than the diffuser.
const AROUND_ICEBERGS: f64 = 30.0;

/// How thick the diffuser is where light comes through: the height of its rear side and of its front side there. It has
/// to be a thickness that the plan allows.
pub fn optical_height(plan: &TwoBoards, thickness: f64) -> Result<Span> {
    let diffuser = plan.at("optics.diffuser")?;
    let [least, most] = diffuser.span("thickness_range")?;
    if !(least - 1e-9 <= thickness && thickness <= most + 1e-9) {
        let [least, most] = [least, most].map(cad::python::text);
        return Err(Stop::value(format!(
            "diffuser optical thickness {thickness:.3} outside the contract range [{least}, {most}]"
        )));
    }
    let rear = diffuser.number("z_bottom")?;
    Ok([rear, cad::python::round(rear + thickness, 4)])
}

/// Makes the diffuser. The component is only needed for the outline of the iceberg, which has to be drawn.
pub fn diffuser(bench: &Bench, component: &Component, plan: &TwoBoards, thickness: f64) -> Result<BRepBody> {
    let diffuser = plan.at("optics.diffuser")?;
    let bright = optical_height(plan, thickness)?;
    let [rear, front] = bright;
    let web = diffuser.at("web")?;
    let web_front = web.number("z.1")?;

    let body = bench.post([0.0, 0.0], web.number("R_od")?, [rear, web_front])?;
    chamfer(bench, &body, web, rear)?;
    if front > web_front + 1e-6 {
        bench.join(&body, &bench.ring(diffuser.span("ring_boss.R")?, bright)?)?;
    }

    let outline = plan.at("optics.mask")?.outline("iceberg_aperture_xy")?;
    let iceberg = prism(bench, component, &outline, bright, "IF0 diffuser iceberg tool")?;
    let raised = narrower(bench, &iceberg, diffuser.number("iceberg_boss.inset")?, bright)?;
    // The original notes its area in its record of the build.
    raised.volume()?;
    bench.join(&body, &raised)?;

    pegs(bench, &body, diffuser.at("pegs")?, web_front)?;
    let support = diffuser.at("support")?;
    let rim = [web_front - INTO, support.number("rim_top")?];
    bench.join(&body, &bench.ring(support.span("rim_R")?, rim)?)?;
    shoulders(bench, &body, diffuser, rear)?;

    let [lowest, _] = height(&body)?;
    noted(&body)?;
    iceberg.volume()?;
    one_piece(&body, "diffuser")?;
    if (lowest - rear).abs() > 1e-3 {
        return Err(Stop::runtime(format!("diffuser: bottom Z {lowest:.4} != flat print face {rear:.2}")));
    }
    Ok(body)
}

/// The original notes these in its record of the build, before it looks at them again.
pub fn noted(body: &BRepBody) -> Result<()> {
    body.volume()?;
    body.lumps()?.count()?;
    body.is_solid()?;
    Ok(())
}

/// Refuses a body that is not one solid piece.
pub fn one_piece(body: &BRepBody, name: &str) -> Result<()> {
    if body.lumps()?.count()? == 1 && body.is_solid()? {
        return Ok(());
    }
    let (lumps, solid) = (body.lumps()?.count()?, body.is_solid()?);
    Err(Stop::runtime(format!("{name}: {lumps} lumps, solid {solid} (must be ONE piece)")))
}

/// Takes the lower outer edge off at 45°, where the antenna cable runs.
fn chamfer(bench: &Bench, body: &BRepBody, web: Entry, rear: f64) -> Result<()> {
    let outer = web.number("R_od")?;
    let (foot, end) = (web.number("bottom_chamfer_45.R0")?, web.number("bottom_chamfer_45.z.1")?);
    let around = bench.post([0.0, 0.0], outer + 5.0, [rear - PAST, end])?;
    // PAST is also what the cone is narrower that much further down.
    bench.cut(&around, &bench.cone([0.0, 0.0, rear - PAST], foot - PAST, [0.0, 0.0, end], outer)?)?;
    bench.cut(body, &around)
}

/// A prism that is smaller all around. The space around it grows instead: it is copied sixteen times, each copy a little
/// off in another direction, and what all copies leave free is the smaller prism.
fn narrower(bench: &Bench, prism: &BRepBody, by: f64, z: Span) -> Result<BRepBody> {
    const DIRECTIONS: usize = 16;
    let around = bench.post([0.0, 0.0], AROUND_ICEBERGS, z)?;
    bench.cut(&around, &bench.copy(prism)?)?;
    let grown = bench.copy(&around)?;
    for i in 0..DIRECTIONS {
        let angle = 2.0 * PI * i as f64 / DIRECTIONS as f64;
        let copy = bench.copy(&around)?;
        bench.shift(&copy, [by * cos(angle), by * sin(angle), 0.0])?;
        bench.join(&grown, &copy)?;
    }
    bench.keep(&grown, &bench.post([0.0, 0.0], 2.0 * AROUND_ICEBERGS, z)?)?;
    let smaller = bench.copy(prism)?;
    bench.cut(&smaller, &grown)?;
    Ok(smaller)
}

/// Three pegs that keep the mask in its place.
fn pegs(bench: &Bench, body: &BRepBody, pegs: Entry, web_front: f64) -> Result<()> {
    let z = [web_front - INTO, pegs.number("z.1")?];
    for degrees in pegs.numbers("deg")? {
        let peg = bench.post(polar(pegs.number("R")?, degrees), pegs.number("d")? / 2.0, z)?;
        bench.join(body, &peg)?;
    }
    Ok(())
}

/// Three broad shoulders that screws press against the shell. They start inside the rim; above it only the part outside
/// the mask goes on.
fn shoulders(bench: &Bench, body: &BRepBody, diffuser: Entry, rear: f64) -> Result<()> {
    let (support, lug) = (diffuser.at("support")?, diffuser.at("locators.lug")?);
    let (rim, top) = (support.number("rim_top")?, lug.number("z.1")?);
    let [free, outer] = lug.span("R")?;
    let (width, rounding) = (lug.number("w")?, support.number("corner_r")?);
    for degrees in diffuser.numbers("locators.deg")? {
        let ray = Ray::at(degrees);
        let low = shoulder(bench, ray, [lug.number("R_root")?, outer], width, rounding, [rear, rim])?;
        bench.join(body, &low)?;
        let high = shoulder(bench, ray, [free, outer], width, rounding, [rim - INTO, top])?;
        bench.join(body, &high)?;
        let hole = support.number("screw_clearance_d")? / 2.0;
        let at = ray.place(support.number("screw_R")?, 0.0);
        bench.cut(body, &bench.post(at, hole, [rear - PAST, top + PAST])?)?;
    }
    Ok(())
}

/// A box with four rounded edges, so that the load spreads into the rim.
fn shoulder(bench: &Bench, ray: Ray, [inner, outer]: Span, width: f64, rounding: f64, z: Span) -> Result<BRepBody> {
    let half = width / 2.0;
    let body = bench.block(ray, [inner + rounding, outer - rounding], both_sides(half), z)?;
    bench.join(&body, &bench.block(ray, [inner, outer], both_sides(half - rounding), z)?)?;
    for r in [inner + rounding, outer - rounding] {
        for s in both_sides(half - rounding) {
            bench.join(&body, &bench.post(ray.place(r, s), rounding, z)?)?;
        }
    }
    Ok(body)
}
