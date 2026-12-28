// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A teapot taken apart into its Bezier patches, and beside it the same pot put together from those patches.

use super::{area, moved, net, sheet};
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    surface::{
        SplineSurface,
        patches::{bezier_pieces, joined},
    },
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "teapot",
    name: "Teapot taken apart into Bezier patches",
    about: "A teapot made of four smooth surfaces: belly, lid, spout and handle. Each of them is really a row of simple \
            patches, every one steered by its own small net of points. Milling machines and drawing programs often \
            want these patches one by one. The operation takes each surface apart into them, and puts them together \
            again into one surface that is the same.",
    look_at: "The left pot is pulled apart, its patches coloured like a chess board. One patch of the belly is red, \
              pulled out and shown \
              with its net of points. The right pot is made again from the same patches. Set the gap to 0 to close it.",
    variants: &["Bezier patches and back"],
    settings: &[
        Setting::length("gap", "Gap between the patches", 6.0, 0.0, 12.0),
        Setting::length("belly", "Radius of the belly", 47.0, 38.0, 55.0),
        Setting::count("patch", "Patch that is pulled out, from the foot up", 3, 1, 4),
    ],
    build,
};

/// How much further out than the others the shown patch is.
const PULLED: f64 = 26.0;
/// Where the two pots stand.
const PLACE: f64 = 98.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, belly) = (values.number("gap")?, values.number("belly")?);
    let chosen = values.count("patch")? as usize - 1;

    stage.step("Four surfaces", "Belly and lid are turned around an axis, spout and handle run through circles.");
    let surfaces = [("belly", pot(belly)), ("lid", lid()), ("spout", spout(belly)?), ("handle", handle(belly)?)];

    stage.step("Into patches", "Each surface is cut at its knots into Bezier patches, which keep their parameters.");
    let (left, right) = (Vec3::new(-PLACE, 0.0, 0.0), Vec3::new(PLACE, 0.0, 0.0));
    let (mut count, mut areas, mut whole) = (0, 0.0, 0.0);
    let mut back = Vec::new();
    let mut shown = None;
    let mut checkers = [Vec::new(), Vec::new()];
    for (name, surface) in &surfaces {
        let (patches, in_row) = bezier_pieces(surface)?;
        count += patches.len();
        whole += area(surface);
        for (number, patch) in patches.iter().enumerate() {
            areas += area(patch);
            let (u, v) = (patch.domain_u(), patch.domain_v());
            let out = patch.normal((u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0);
            let out = out.ok_or_else(|| Error::broken("a patch has no front"))?;
            let shift = left + out * gap;
            // One patch in the quarter of the belly that faces the front and the right is pulled further out
            if *name == "belly" && number == 3 * in_row + chosen {
                shown = Some((patch.clone(), shift + out * PULLED));
            } else {
                let body = sheet(stage, moved(patch, shift))?;
                checkers[(number / in_row + number % in_row) % 2].push(body);
            }
        }
        back.push((*name, surface, joined(&patches, in_row)?, patches.len() / in_row, in_row));
    }
    for (parts, (colour, look)) in checkers.into_iter().zip([("blue", Look::Blue), ("white", Look::White)]) {
        for (number, part) in parts.into_iter().enumerate() {
            stage.show(format!("Patch {colour} {}", number + 1), look, part)?;
        }
    }
    stage.note("Patches", count as f64, "");
    stage.proof("Area of all patches", areas, "mm²", whole);

    stage.step("And back", "The patches of each surface are joined into one surface again: the pot on the right.");
    let mut off = 0.0f64;
    for (name, surface, again, rows, in_row) in back {
        // Each patch has an equal share of the joined surface, and in the old surface its own range
        let (patches, _) = bezier_pieces(surface)?;
        for (number, patch) in patches.iter().enumerate() {
            let (i, j) = (number / in_row, number % in_row);
            let (u, v) = (patch.domain_u(), patch.domain_v());
            for (s, t) in [(0.2, 0.3), (0.5, 0.5), (0.9, 0.7)] {
                let new = again.point((i as f64 + s) / rows as f64, (j as f64 + t) / in_row as f64);
                let old = surface.point(u.0 + (u.1 - u.0) * s, v.0 + (v.1 - v.0) * t);
                off = off.max((new - old).length());
            }
        }
        let body = sheet(stage, moved(&again, right))?;
        stage.show(format!("Joined {name}"), Look::White, body)?;
    }
    stage.proof("Largest distance of the joined pot from the first", off, "mm", 0.0);

    stage.step(
        "One patch and its net",
        "The red patch is pulled out. With degree 2 around and 3 along the height it has 3 x 4 points.",
    );
    if let Some((patch, shift)) = shown {
        let body = sheet(stage, moved(&patch, shift))?;
        stage.show("The red patch", Look::Red, body)?;
        net(stage, "the red patch", &patch, shift, 3.6)?;
    }

    stage.step("Bottoms", "A flat disc closes each pot below.");
    let mut discs = Vec::new();
    for at in [left, right] {
        discs.push(rod(&mut stage.shapes, at - Vec3::Z * (gap + 2.5), at - Vec3::Z * gap, 21.0)?);
    }
    stage.show("Bottoms", Look::Black, together(&discs)?)
}

/// A profile of radius and height, turned once around the z axis. Seven points make four pieces.
fn turned(profile: &[(f64, f64)]) -> SplineSurface {
    let points: Vec<Vec3> = profile.iter().map(|&(r, z)| Vec3::new(r, 0.0, z)).collect();
    let spans = points.len() - 3;
    let inner = (1..spans).map(|i| i as f64 / spans as f64);
    let knots = [0.0; 4].into_iter().chain(inner).chain([1.0; 4]).collect();
    let curve = Spline { degree: 3, knots, points, weights: Vec::new() };
    SplineSurface::revolved(&curve, &Frame::WORLD, 0.0, TAU)
}

fn pot(belly: f64) -> SplineSurface {
    let wide = belly / 47.0;
    let profile = [(21.0, 0.0), (36.0, 2.0), (47.0, 16.0), (50.0, 34.0), (42.0, 49.0), (27.0, 55.0), (27.0, 62.0)];
    turned(&profile.map(|(r, z)| (if r > 30.0 { r * wide } else { r }, z)))
}

fn lid() -> SplineSurface {
    turned(&[(27.0, 62.0), (25.0, 70.0), (10.0, 71.0), (4.0, 73.0), (11.0, 79.0), (7.0, 84.0), (0.0, 84.0)])
}

/// A surface through circles: their middles, the directions in which they look, and their radii.
fn tube(rings: &[(Vec3, Vec3, f64)]) -> Result<SplineSurface> {
    let mut circles = Vec::new();
    for &(origin, along, radius) in rings {
        // All circles start on the same side, so that the surface does not twist
        let z = along.unit().ok_or_else(|| Error::argument("a circle without a direction"))?;
        let x = Vec3::Y.cross(z);
        let frame = Frame { origin, x, y: z.cross(x), z };
        let circle = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
        circles.push(circle.to_spline());
    }
    SplineSurface::through(&circles, false, None, None).map_err(Error::refused)
}

fn spout(belly: f64) -> Result<SplineSurface> {
    let from = belly - 6.0;
    let ring = |x: f64, z: f64, dx: f64, dz: f64, r: f64| (Vec3::new(x, 0.0, z), Vec3::new(dx, 0.0, dz), r);
    tube(&[
        ring(from, 24.0, 1.0, 0.2, 11.0),
        ring(from + 17.0, 31.0, 1.0, 0.8, 8.0),
        ring(from + 27.0, 46.0, 0.5, 1.0, 6.0),
        ring(from + 34.0, 60.0, 0.7, 1.0, 4.5),
        ring(from + 42.0, 66.0, 1.0, 0.3, 4.5),
    ])
}

fn handle(belly: f64) -> Result<SplineSurface> {
    let from = 8.0 - belly;
    let ring = |x: f64, z: f64, dx: f64, dz: f64| (Vec3::new(x, 0.0, z), Vec3::new(dx, 0.0, dz), 5.0);
    tube(&[
        ring(from + 2.0, 47.0, -1.0, 0.5),
        ring(from - 14.0, 54.0, -1.0, 0.0),
        ring(from - 27.0, 45.0, -0.4, -1.0),
        ring(from - 23.0, 29.0, 0.4, -1.0),
        ring(from - 11.0, 20.0, 1.0, -0.5),
        ring(from + 2.0, 17.0, 1.0, -0.2),
    ])
}
