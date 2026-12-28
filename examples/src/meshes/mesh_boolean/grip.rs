// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A screwdriver with a faceted handle: flutes and a bore cut out, soft rings as common parts, a blade between wedges.

use super::facet::{block, ngon, prism, rings, shifted};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Result, Shapes, Vec3, common, cut, join, measure, moved, turn};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "grip",
    name: "Screwdriver with a faceted grip",
    about: "A screwdriver with a faceted handle. Flutes and the bore are cut out of the handle, the soft rings \
            are what the handle shares with flat discs, and the blade is what a bar shares with a wedge.",
    look_at: "In front the handle is cut in half: the bore that takes the blade shows. The black rings are cut out of the \
              red handle and lie exactly in it. Change the number of flutes or their depth.",
    variants: &["flat facets"],
    settings: &[
        Setting::count("flutes", "Flutes along the handle", 6, 3, 8),
        Setting::length("depth", "Depth of the flutes", 2.0, 1.0, 3.0),
        Setting::length("bar", "Thickness of the blade", 9.0, 7.0, 10.0),
        Setting::length("tip", "Width of the flat tip", 2.0, 1.0, 3.0),
    ],
    build,
};

/// The radius along the handle, from its end to the collar at the blade.
const PROFILE: [(f64, f64); 8] =
    [(0.0, 9.0), (4.0, 14.0), (14.0, 13.0), (24.0, 14.5), (52.0, 16.0), (66.0, 13.0), (72.0, 15.0), (80.0, 11.0)];
/// How far the bore reaches into the handle, from the end of the handle where it begins.
const BORE_FROM: f64 = 38.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Handle", "Rings of 14 corners give a round handle of flat facets with a waist and a collar.");
    let rough: Vec<Vec<Vec3>> = PROFILE.iter().map(|&(x, r)| ngon(Vec3::new(0.0, 0.0, x), r, 14, 0.0)).collect();
    let rough = rings(&mut stage.shapes, &rough)?;
    let rough = lying(&mut stage.shapes, &rough)?;
    stage.before("Handle without flutes", rough.clone())?;

    stage.step("Flutes and bore", "Faceted rods cut the flutes for the fingers, and one bore takes the blade.");
    let count = values.count("flutes")?;
    let depth = values.number("depth")?;
    let mut tools = Vec::new();
    for i in 0..count {
        let angle = TAU * f64::from(i) / f64::from(count) + 0.4;
        let centre = Vec3::new(angle.cos(), angle.sin(), 0.0) * (16.0 + 5.0 - depth);
        let ring = |z: f64, r: f64| ngon(centre + Vec3::Z * z, r, 10, angle);
        let rod = rings(&mut stage.shapes, &[ring(15.0, 2.0), ring(24.0, 5.0), ring(58.0, 5.0), ring(68.0, 2.0)])?;
        tools.push(lying(&mut stage.shapes, &rod)?);
    }
    let bar = values.number("bar")?;
    let bore = hexagon(&mut stage.shapes, bar, BORE_FROM, 90.0)?;
    tools.push(bore);
    for (number, tool) in tools.iter().enumerate() {
        stage.tool(format!("Tool {}", number + 1), tool.clone())?;
    }
    let all: Vec<&Body> = tools.iter().collect();
    let handle = cut(&stage.shapes, &rough, &all)?;

    stage.step("Soft rings", "Two thick discs: what the handle shares with them is black, the rest stays red.");
    let mut discs = Vec::new();
    for (from, to) in [(8.0, 13.0), (61.0, 74.0)] {
        discs.push(block(&mut stage.shapes, Vec3::new(from, -25.0, -25.0), Vec3::new(to, 25.0, 25.0))?);
    }
    let discs = join(&stage.shapes, &[&discs[0], &discs[1]])?;
    let soft = common(&stage.shapes, &[&handle, &discs])?;
    let hard = cut(&stage.shapes, &handle, &[&discs])?;
    let [whole, black, red] = [&handle, &soft, &hard].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    let whole = whole?;
    stage.proof("Red and black together", red? + black?, "mm³", whole);
    stage.note("Triangles of the handle", handle.mesh.triangles.len() as f64, "");

    stage.step("Blade", "A hexagonal bar, sharpened by keeping only what it shares with a wedge.");
    let length = 150.0;
    let bar_body = hexagon(&mut stage.shapes, bar - 0.2, BORE_FROM, length)?;
    let tip = values.number("tip")? / 2.0;
    let wedge = |x: f64, z: f64| Vec3::new(x, bar, z);
    let outline = [
        wedge(0.0, -bar),
        wedge(length - 24.0, -bar),
        wedge(length, -tip),
        wedge(length, tip),
        wedge(length - 24.0, bar),
        wedge(0.0, bar),
    ];
    let wedge = prism(&mut stage.shapes, &outline, Vec3::Y * (-2.0 * bar))?;
    let blade = common(&stage.shapes, &[&bar_body, &wedge])?;
    stage.show("Handle", Look::Red, hard)?;
    stage.show("Soft rings", Look::Black, soft)?;
    stage.show("Blade", Look::Steel, blade)?;

    stage.step("Look inside", "A copy of the handle, cut in half along the bore, stands in front.");
    let away = block(&mut stage.shapes, Vec3::new(-10.0, -30.0, 0.0), Vec3::new(100.0, 30.0, 30.0))?;
    let half = cut(&stage.shapes, &handle, &[&away])?;
    let [halved, gone] = [&half, &away].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    let taken = common(&stage.shapes, &[&handle, &away])?;
    let taken = measure(&stage.shapes, &taken)?.volume;
    let _ = gone?;
    stage.proof("Volume of the half", halved?, "mm³", whole - taken);
    let half = shifted(&mut stage.shapes, &half, Vec3::new(0.0, -55.0, -5.0))?;
    stage.show("Handle cut in half", Look::Yellow, half)
}

/// Turns a body that was built upwards so that it lies along x.
fn lying(shapes: &mut Shapes, body: &Body) -> Result<Body> {
    let quarter = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, PI / 2.0)?;
    moved(shapes, body, &quarter)
}

/// A hexagonal bar along x, `across` thick between two flats.
fn hexagon(shapes: &mut Shapes, across: f64, from: f64, to: f64) -> Result<Body> {
    let radius = across / 3.0f64.sqrt();
    let outline = ngon(Vec3::new(0.0, 0.0, from), radius, 6, 0.0);
    let bar = prism(shapes, &outline, Vec3::Z * (to - from))?;
    lying(shapes, &bar)
}
