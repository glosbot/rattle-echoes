// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the pulley block, put together.

use crate::Look;
use crate::draw::{at, circle, raise, round_hole, rounded_rectangle};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, join, solid};
use std::f64::consts::TAU;

/// A part of the block: its name, its colour, its body where it belongs, how many spreads it moves along the axle, and
/// the place on it where its balloon points, when it has the balloon of its item.
pub(super) struct One {
    pub name: &'static str,
    pub look: Look,
    pub body: Body,
    pub way: f64,
    pub point: Option<Vec3>,
}

/// A round part along y from one place to another, with a bore.
fn round(shapes: &mut Shapes, middle: Vec3, from: f64, to: f64, outer: f64, bore: f64, sides: u32) -> Result<Body> {
    // Its x runs along x, so its z along -y
    let frame = Frame { origin: Vec3::new(middle.x, to, middle.z), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let outline = if sides == 0 {
        circle(Vec3::ZERO, outer / 2.0)
    } else {
        let corner = |k: u32| {
            let angle = TAU * f64::from(k) / f64::from(sides);
            at(angle.cos(), angle.sin()) * (outer / 2.0)
        };
        crate::draw::polygon(&(0..sides).map(corner).collect::<Vec<_>>())?
    };
    let mut borders = vec![outline];
    if bore > 0.0 {
        borders.push(round_hole(Vec3::ZERO, bore / 2.0));
    }
    raise(shapes, &frame, &borders, to - from)
}

/// A cheek: a plate with round ends, 4 mm thick from `from` on, with the holes of the axle and of the two tie bolts.
fn cheek(shapes: &mut Shapes, from: f64) -> Result<Body> {
    let frame = Frame { origin: Vec3::new(0.0, from + 4.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut borders = vec![rounded_rectangle(at(-17.0, -38.0), at(17.0, 38.0), 16.0)?, round_hole(Vec3::ZERO, 5.0)];
    borders.extend([-30.0, 30.0].map(|z| round_hole(at(0.0, z), 3.2)));
    raise(shapes, &frame, &borders, 4.0)
}

/// The grooved wheel on the axle: two rims with a V groove between them.
fn sheave(shapes: &mut Shapes) -> Result<Body> {
    let mut pieces = Vec::new();
    // From and to along the axle, and the radius at both ends
    const PROFILE: [[f64; 4]; 4] =
        [[-7.0, -4.0, 22.0, 22.0], [-4.0, 0.0, 22.0, 17.0], [0.0, 4.0, 17.0, 22.0], [4.0, 7.0, 22.0, 22.0]];
    for [from, to, left, right] in PROFILE {
        let end = |y: f64, radius: f64| solid::End { centre: Vec3::new(0.0, y, 0.0), radius };
        pieces.push(solid::cone(shapes, end(from, left), end(to, right))?);
    }
    let wheel = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    let bore = round(shapes, Vec3::ZERO, -9.0, 9.0, 10.4, 0.0, 0)?;
    cut(shapes, &wheel, &[&bore])
}

/// A bolt along y with its six-sided head in front.
fn bolt(shapes: &mut Shapes, z: f64, head: f64, thick: f64, end: f64) -> Result<Body> {
    let at = Vec3::new(0.0, 0.0, z);
    let top = round(shapes, at, head, head + 5.0, thick * 1.8, 0.0, 6)?;
    let shank = round(shapes, at, head + 5.0, end, thick, 0.0, 0)?;
    join(shapes, &[&top, &shank])
}

pub(super) fn parts(shapes: &mut Shapes) -> Result<Vec<One>> {
    let mut all = Vec::new();
    let mut add = |name, look, body, way: f64, point: Option<(f64, f64, f64)>| {
        all.push(One { name, look, body, way, point: point.map(|p| Vec3::new(p.0, p.1, p.2)) });
    };
    // Each point is a place on a face that looks at the front
    add("Cheek plate", Look::Blue, cheek(shapes, -13.0)?, -2.0, Some((-11.0, -13.0, -20.0)));
    add("Cheek plate", Look::Blue, cheek(shapes, 9.0)?, 2.0, None);
    add("Sheave", Look::Brass, sheave(shapes)?, 0.0, Some((0.0, -7.0, -12.0)));
    add("Axle bolt M10", Look::Steel, bolt(shapes, 0.0, -18.0, 10.0, 21.0)?, -4.0, Some((0.0, -18.0, -3.0)));
    for (from, way, point) in [(-9.0, -1.0, Some((0.0, -9.0, -7.0))), (7.0, 1.0, None)] {
        add("Washer 10", Look::Steel, round(shapes, Vec3::ZERO, from, from + 2.0, 18.0, 10.4, 0)?, way, point);
    }
    add("Nut M10", Look::Steel, round(shapes, Vec3::ZERO, 13.0, 21.0, 18.0, 10.0, 6)?, 3.3, Some((0.0, 13.0, -7.0)));
    for (z, first) in [(30.0, true), (-30.0, false)] {
        let spot = Vec3::new(0.0, 0.0, z);
        let tube = round(shapes, spot, -9.0, 9.0, 12.0, 6.4, 0)?;
        add("Distance tube", Look::Aluminium, tube, 0.0, first.then_some((0.0, -4.0, z + 6.0)));
        add("Tie bolt M6", Look::Steel, bolt(shapes, z, -18.0, 6.0, 19.0)?, -4.0, first.then_some((0.0, -18.0, z)));
        let nut = round(shapes, spot, 13.0, 18.0, 11.0, 6.0, 6)?;
        add("Nut M6", Look::Steel, nut, 3.3, first.then_some((0.0, 13.0, z + 4.0)));
    }
    Ok(all)
}
