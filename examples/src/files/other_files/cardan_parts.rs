// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the universal joint: a fork with its shaft end, the cross with its four journals, and a bearing cap.

use super::exchange::{Named, half, keyed_bore, turned};
use crate::Look;
use crate::draw::{arc, at, border, line, polygon, raise, rod, round_hole, rounded_rectangle};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, join};
use std::f64::consts::FRAC_PI_2;

/// The radius of the hub of a fork and of a bearing cap, and where a cap begins and ends along its journal.
const HUB: f64 = 13.0;
pub(super) const CAP: f64 = 10.0;
pub(super) const CAP_FROM: f64 = 17.0;
const CAP_TO: f64 = 28.0;

/// A fork whose shaft goes towards -x and whose ears hold the journals along y.
fn fork(shapes: &mut Shapes, bore: f64) -> Result<Body> {
    let round = arc(Vec3::ZERO, 15.0, -FRAC_PI_2, FRAC_PI_2);
    let side = border([
        line(at(-31.0, -15.0), round.start_point())?,
        round.clone(),
        line(round.end_point(), at(-31.0, 15.0))?,
        line(at(-31.0, 15.0), at(-31.0, -15.0))?,
    ]);
    let ear = [side, round_hole(Vec3::ZERO, CAP)];
    let mut pieces = Vec::new();
    for y in [27.0, -CAP_FROM] {
        let upright = Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        pieces.push(raise(shapes, &upright, &ear, 27.0 - CAP_FROM)?);
    }
    let across = Frame { origin: Vec3::X * -40.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let bridge = rounded_rectangle(at(-27.0, -18.0), at(27.0, 18.0), 3.0)?;
    pieces.push(raise(shapes, &across, &[bridge], 10.0)?);
    // The hub with a chamfer at its end and a fillet where it meets the bridge.
    let fillet = arc(at(-44.0, HUB + 4.0), 4.0, 0.0, -FRAC_PI_2);
    let profile = border([
        line(at(-70.0, 0.0), at(-39.0, 0.0))?,
        line(at(-39.0, 0.0), at(-39.0, HUB + 4.0))?,
        line(at(-39.0, HUB + 4.0), fillet.start_point())?,
        fillet.clone(),
        line(fillet.end_point(), at(-68.5, HUB))?,
        line(at(-68.5, HUB), at(-70.0, HUB - 1.5))?,
        line(at(-70.0, HUB - 1.5), at(-70.0, 0.0))?,
    ]);
    pieces.push(turned(shapes, Frame::WORLD, &[profile])?);
    let whole = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    let end = Frame { origin: Vec3::X * -75.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let hole = raise(shapes, &end, &[keyed_bore(bore / 2.0, 4.0, 1.8)?], 40.0)?;
    cut(shapes, &whole, &[&hole])
}

/// The cross: a forged middle piece, four journals and a shoulder for the seal on each.
fn cross(shapes: &mut Shapes, journal: f64) -> Result<Body> {
    let (flat, corner) = (12.0, 6.0);
    let middle = polygon(&[
        at(-corner, -flat),
        at(corner, -flat),
        at(flat, -corner),
        at(flat, corner),
        at(corner, flat),
        at(-corner, flat),
        at(-flat, corner),
        at(-flat, -corner),
    ])?;
    let back = Frame { origin: Vec3::X * -9.5, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let mut pieces = vec![raise(shapes, &back, &[middle], 19.0)?];
    let (r, seal) = (journal / 2.0, journal / 2.0 + 2.0);
    for (x, y) in [(Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
        let outline = half(&[
            (-24.5, 0.0),
            (24.5, 0.0),
            (24.5, r - 0.8),
            (23.7, r),
            (15.0, r),
            (15.0, seal),
            (11.0, seal),
            (11.0, r),
            (-11.0, r),
            (-11.0, seal),
            (-15.0, seal),
            (-15.0, r),
            (-23.7, r),
            (-24.5, r - 0.8),
        ])?;
        pieces.push(turned(shapes, Frame { origin: Vec3::ZERO, x, y, z: x.cross(y) }, &[outline])?);
    }
    let whole = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    // A blind hole in the middle for the grease nipple.
    let hole = rod(shapes, Vec3::X * 2.0, Vec3::X * 12.0, 2.5)?;
    cut(shapes, &whole, &[&hole])
}

/// A bearing cap: a cup over the end of a journal along +x.
fn cap(shapes: &mut Shapes, journal: f64) -> Result<Body> {
    let r = journal / 2.0;
    let outline = half(&[
        (CAP_FROM, r),
        (25.0, r),
        (25.0, 0.0),
        (CAP_TO, 0.0),
        (CAP_TO, CAP - 1.0),
        (CAP_TO - 1.0, CAP),
        (CAP_FROM, CAP),
    ])?;
    turned(shapes, Frame::WORLD, &[outline])
}

/// The volume of a cap: a cylinder less its bore and the ring that the chamfer takes (Pappus).
pub(super) fn cap_volume(journal: f64) -> f64 {
    let (r, long) = (journal / 2.0, CAP_TO - CAP_FROM);
    std::f64::consts::PI * (CAP * CAP * long - r * r * (25.0 - CAP_FROM) - (CAP - 1.0 / 3.0))
}

/// Fork, cross and cap, in this order.
pub(super) fn parts(shapes: &mut Shapes, journal: f64, bore: f64) -> Result<Vec<Named>> {
    Ok(vec![
        Named { name: "Fork", look: Look::Blue, body: fork(shapes, bore)? },
        Named { name: "Cross", look: Look::Brass, body: cross(shapes, journal)? },
        Named { name: "Bearing cap", look: Look::Steel, body: cap(shapes, journal)? },
    ])
}
