// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the one-cylinder engine.

use crate::draw::{at, block, circle, level, raise, rod};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, join};
use std::f64::consts::TAU;

/// Radius of the crank and length of the connecting rod.
pub(super) const THROW: f64 = 25.0;
pub(super) const ROD: f64 = 80.0;
/// Radius of the flywheel.
pub(super) const WHEEL: f64 = 48.0;

/// A round bar along y through a point of the plane y = 0.
pub(super) fn along_y(shapes: &mut Shapes, at: Vec3, from: f64, to: f64, radius: f64) -> Result<Body> {
    rod(shapes, at + Vec3::Y * from, at + Vec3::Y * to, radius)
}

/// A flat shape in the upright plane: rounds joined by a bar, pushed along y from `from` to `to`.
fn link(shapes: &mut Shapes, ends: [(Vec3, f64); 2], width: f64, from: f64, to: f64) -> Result<Body> {
    let [(a, ra), (b, rb)] = ends;
    let way = (b - a).unit().ok_or_else(|| echoes_kernel::Error::argument("a link without length"))?;
    let side = Vec3::new(way.z, 0.0, -way.x) * (width / 2.0);
    let upright = Frame { origin: Vec3::Y * from, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    // Across the plane of the frame, which looks to the front, so the height is negative towards the back.
    let outline = crate::draw::polygon(&[
        at(a.x + side.x, a.z + side.z),
        at(b.x + side.x, b.z + side.z),
        at(b.x - side.x, b.z - side.z),
        at(a.x - side.x, a.z - side.z),
    ])?;
    let upright = Frame { origin: Vec3::Y * to, ..upright };
    let bar = raise(shapes, &upright, &[outline], to - from)?;
    let first = along_y(shapes, a, from, to, ra)?;
    let second = along_y(shapes, b, from, to, rb)?;
    join(shapes, &[&bar, &first, &second])
}

pub(super) fn connecting(shapes: &mut Shapes, pin: Vec3, piston: f64) -> Result<Body> {
    let top = Vec3::new(0.0, 0.0, piston);
    let body = link(shapes, [(pin, 13.0), (top, 9.5)], 11.0, -5.0, 5.0)?;
    let big = along_y(shapes, pin, -10.0, 10.0, 8.2)?;
    let small = along_y(shapes, top, -10.0, 10.0, 6.0)?;
    cut(shapes, &body, &[&big, &small])
}

pub(super) fn crankshaft(shapes: &mut Shapes, angle: f64) -> Result<Body> {
    let way = Vec3::new(angle.sin(), 0.0, angle.cos());
    let mut all = Vec::new();
    for (from, to) in [(-15.0, -7.0), (7.0, 15.0)] {
        all.push(link(shapes, [(Vec3::ZERO, 16.0), (way * THROW, 11.0)], 22.0, from, to)?);
        all.push(along_y(shapes, way * -12.0, from, to, 20.0)?);
    }
    all.push(along_y(shapes, way * THROW, -15.0, 15.0, 8.0)?);
    all.push(along_y(shapes, Vec3::ZERO, -40.0, -14.0, 10.0)?);
    all.push(along_y(shapes, Vec3::ZERO, 14.0, 57.0, 10.0)?);
    join(shapes, &all.iter().collect::<Vec<_>>())
}

pub(super) fn flywheel(shapes: &mut Shapes, angle: f64) -> Result<Body> {
    let disc = along_y(shapes, Vec3::ZERO, 44.0, 54.0, WHEEL)?;
    let mut tools = vec![along_y(shapes, Vec3::ZERO, 40.0, 60.0, 10.0)?];
    for number in 0..6 {
        let at = angle + TAU * f64::from(number) / 6.0;
        tools.push(along_y(shapes, Vec3::new(at.sin(), 0.0, at.cos()) * 29.0, 40.0, 60.0, 9.0)?);
    }
    cut(shapes, &disc, &tools.iter().collect::<Vec<_>>())
}

pub(super) fn bearings(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, Vec3::new(-45.0, -38.0, -58.0), Vec3::new(45.0, 40.0, -50.0))?;
    let front = block(shapes, Vec3::new(-16.0, -36.0, -51.0), Vec3::new(16.0, -22.0, 0.0))?;
    let back = block(shapes, Vec3::new(-16.0, 22.0, -51.0), Vec3::new(16.0, 36.0, 0.0))?;
    let caps = [along_y(shapes, Vec3::ZERO, -36.0, -22.0, 16.0)?, along_y(shapes, Vec3::ZERO, 22.0, 36.0, 16.0)?];
    let body = join(shapes, &[&base, &front, &back, &caps[0], &caps[1]])?;
    let bore = along_y(shapes, Vec3::ZERO, -45.0, 45.0, 10.2)?;
    cut(shapes, &body, &[&bore])
}

pub(super) fn piston_body(shapes: &mut Shapes, height: f64) -> Result<Body> {
    let middle = Vec3::new(0.0, 0.0, height);
    let up = |from: f64, to: f64| (middle + Vec3::Z * from, middle + Vec3::Z * to);
    let (a, b) = up(-18.0, 20.0);
    let body = rod(shapes, a, b, 24.6)?;
    // The sides are flat where the pin goes through, outside and inside, as on a piston with a short skirt.
    let beside = |shapes: &mut Shapes, from: f64, low: f64, high: f64| {
        let to = from.signum() * 40.0;
        let corner = |y: f64, z: f64| Vec3::new(0.0, y, height + z);
        let (a, b) = (corner(from.min(to), low), corner(from.max(to), high));
        block(shapes, a - Vec3::X * 30.0, b + Vec3::X * 30.0)
    };
    let (a, b) = up(-25.0, 11.0);
    let round = rod(shapes, a, b, 19.0)?;
    let inner = [beside(shapes, 14.0, -26.0, 12.0)?, beside(shapes, -14.0, -26.0, 12.0)?];
    let cavity = cut(shapes, &round, &[&inner[0], &inner[1]])?;
    let mut tools = vec![cavity, along_y(shapes, middle, -30.0, 30.0, 6.0)?];
    for side in [22.0, -22.0] {
        tools.push(beside(shapes, side, -19.0, 6.0)?);
    }
    let ring = [circle(Vec3::ZERO, 30.0), crate::draw::round_hole(Vec3::ZERO, 23.0)];
    tools.push(raise(shapes, &level(height + 13.0), &ring, 3.0)?);
    cut(shapes, &body, &tools.iter().collect::<Vec<_>>())
}

pub(super) fn cylinder(shapes: &mut Shapes) -> Result<Body> {
    let (low, high) = (42.0, 130.0);
    let mut all = vec![rod(shapes, Vec3::Z * low, Vec3::Z * high, 30.0)?];
    for fin in [84.0, 100.0, 116.0] {
        all.push(rod(shapes, Vec3::Z * fin, Vec3::Z * (fin + 5.0), 40.0)?);
    }
    let body = join(shapes, &all.iter().collect::<Vec<_>>())?;
    let bore = rod(shapes, Vec3::Z * (low - 5.0), Vec3::Z * (high + 5.0), 25.0)?;
    cut(shapes, &body, &[&bore])
}
