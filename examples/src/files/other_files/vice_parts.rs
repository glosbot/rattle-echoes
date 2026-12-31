// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the bench vice.

use super::exchange::{Named, half, turned};
use crate::Look;
use crate::draw::{at, block, border, circle, line, polygon, raise, rod, round_hole};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, join, solid::sphere};
use std::f64::consts::TAU;

/// The height of the screw above the bench, and the height of the middle of the jaw plates.
pub(super) const AXIS: f64 = 22.0;
pub(super) const PLATES: f64 = 61.0;

/// An outline in x and z, raised over the width of the vice.
fn across(shapes: &mut Shapes, width: f64, corners: &[(f64, f64)]) -> Result<Body> {
    let side = polygon(&corners.iter().map(|&(x, z)| at(x, z)).collect::<Vec<_>>())?;
    let upright = Frame { origin: Vec3::Y * (width / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &upright, &[side], width)
}

/// The holes for the screws of a jaw plate, from the face of a jaw at `x` into it.
fn screw_holes(shapes: &mut Shapes, x: f64, way: f64, width: f64) -> Result<[Body; 2]> {
    let mut hole = |y: f64| {
        let from = Vec3::new(x - way, y, PLATES);
        rod(shapes, from, from + Vec3::X * (7.5 * way), 2.75)
    };
    Ok([hole(width / 2.0 - 12.0)?, hole(12.0 - width / 2.0)?])
}

/// The base with the tunnel for the slide, the fixed jaw and the flat anvil behind it.
fn base(shapes: &mut Shapes, width: f64) -> Result<Body> {
    let low = across(shapes, 50.0, &[(0.0, 0.0), (95.0, 0.0), (95.0, 34.0), (89.0, 40.0), (0.0, 40.0)])?;
    let jaw = across(shapes, width, &[(0.0, 39.0), (30.0, 39.0), (20.0, 68.0), (16.0, 72.0), (0.0, 72.0)])?;
    let whole = join(shapes, &[&low, &jaw])?;
    let tunnel = block(shapes, Vec3::new(-1.0, -15.0, 12.0), Vec3::new(84.0, 15.0, 32.0))?;
    let nut = rod(shapes, Vec3::new(80.0, 0.0, AXIS), Vec3::new(100.0, 0.0, AXIS), 6.25)?;
    let holes = screw_holes(shapes, 0.0, 1.0, width)?;
    cut(shapes, &whole, &[&tunnel, &nut, &holes[0], &holes[1]])
}

/// The moving jaw with its square slide and the bore for the screw, in the closed place.
fn slide(shapes: &mut Shapes, width: f64) -> Result<Body> {
    let neck = across(shapes, 50.0, &[(-34.0, 6.0), (-30.0, 2.0), (-10.0, 2.0), (-10.0, 40.0), (-34.0, 40.0)])?;
    let jaw = across(
        shapes,
        width,
        &[(-34.0, 39.0), (-10.0, 39.0), (-10.0, 72.0), (-26.0, 72.0), (-30.0, 68.0), (-34.0, 41.0)],
    )?;
    let bar = block(shapes, Vec3::new(-20.0, -14.75, 12.25), Vec3::new(62.0, 14.75, 31.75))?;
    let whole = join(shapes, &[&neck, &jaw, &bar])?;
    let bore = rod(shapes, Vec3::new(-40.0, 0.0, AXIS), Vec3::new(70.0, 0.0, AXIS), 6.25)?;
    let holes = screw_holes(shapes, -10.0, -1.0, width)?;
    cut(shapes, &whole, &[&bore, &holes[0], &holes[1]])
}

/// The screw with its collar, the head with the cross hole and a thread of grooves at its end; x is along it, and 0
/// where the collar presses on the moving jaw.
fn screw(shapes: &mut Shapes) -> Result<Body> {
    let mut corners = vec![(-22.0, 0.0), (180.0, 0.0), (180.0, 4.8), (178.8, 6.0)];
    for groove in (0..12).rev() {
        let x = 128.0 + 4.0 * f64::from(groove);
        corners.extend([(x + 2.6, 6.0), (x + 1.8, 4.8), (x + 0.8, 4.8), (x, 6.0)]);
    }
    corners.extend([(0.0, 6.0), (0.0, 12.0), (-7.0, 12.0), (-8.5, 10.5), (-20.0, 10.5), (-22.0, 8.5)]);
    let whole = turned(shapes, Frame::WORLD, &[half(&corners)?])?;
    let eye = rod(shapes, Vec3::new(-14.5, 0.0, -15.0), Vec3::new(-14.5, 0.0, 15.0), 4.0)?;
    cut(shapes, &whole, &[&eye])
}

/// The knob on an end of the handle: a ball with a blind hole for the bar, which comes from below.
fn knob(shapes: &mut Shapes) -> Result<Body> {
    let ball = sphere(shapes, Vec3::ZERO, 7.0)?;
    let socket = rod(shapes, Vec3::Z * -9.0, Vec3::Z * -2.0, 4.0)?;
    cut(shapes, &ball, &[&socket])
}

/// A jaw plate with two countersunk holes and two grooves; its gripping face is at x = 0, its back at x = 5.
fn plate(shapes: &mut Shapes, width: f64) -> Result<Body> {
    let sheet = across(shapes, width, &[(0.0, -10.0), (5.0, -10.0), (5.0, 10.0), (0.0, 10.0)])?;
    let mut tools = Vec::new();
    for y in [width / 2.0 - 12.0, 12.0 - width / 2.0] {
        let sink = half(&[(-1.0, 0.0), (5.0, 0.0), (5.0, 2.75), (2.25, 2.75), (0.0, 5.0), (-1.0, 5.0)])?;
        tools.push(turned(shapes, Frame { origin: Vec3::Y * y, ..Frame::WORLD }, &[sink])?);
    }
    for z in [-7.0, 7.0] {
        tools.push(across(shapes, width + 2.0, &[(-1.0, z - 1.6), (0.9, z), (-1.0, z + 1.6)])?);
    }
    cut(shapes, &sheet, &tools.iter().collect::<Vec<_>>())
}

/// A countersunk screw with a socket for a hexagon key, along x from its head.
fn small_screw(shapes: &mut Shapes) -> Result<Body> {
    let outline = half(&[(0.0, 0.0), (11.0, 0.0), (11.0, 2.0), (10.25, 2.75), (2.25, 2.75), (0.0, 5.0)])?;
    let whole = turned(shapes, Frame::WORLD, &[outline])?;
    let corner = |k: u32| {
        let angle = TAU * f64::from(k) / 6.0;
        at(2.3 * angle.cos(), 2.3 * angle.sin())
    };
    let socket = polygon(&(0..6).map(corner).collect::<Vec<_>>())?;
    let front = Frame { origin: Vec3::X * -1.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let socket = raise(shapes, &front, &[socket], 3.0)?;
    cut(shapes, &whole, &[&socket])
}

/// The foot that is bolted to the left side: a slot for a bench bolt towards the back and a rib at the front. The right
/// one is its mirror image.
fn foot(shapes: &mut Shapes) -> Result<Body> {
    let tip = crate::draw::arc(at(70.0, 42.0), 10.0, 0.0, TAU / 4.0);
    let nose = crate::draw::arc(at(40.0, 42.0), 10.0, TAU / 4.0, TAU / 2.0);
    let outline = border([
        line(at(30.0, 25.0), at(80.0, 25.0))?,
        line(at(80.0, 25.0), tip.start_point())?,
        tip.clone(),
        line(tip.end_point(), nose.start_point())?,
        nose.clone(),
        line(nose.end_point(), at(30.0, 25.0))?,
    ]);
    let plate = raise(shapes, &Frame::WORLD, &[outline, round_hole(at(67.0, 39.0), 4.5)], 8.0)?;
    let side = polygon(&[at(25.0, 7.0), at(46.0, 7.0), at(46.0, 9.0), at(29.0, 28.0), at(25.0, 28.0)])?;
    let lengthwise = Frame { origin: Vec3::X * 34.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let rib = raise(shapes, &lengthwise, &[side], 6.0)?;
    join(shapes, &[&plate, &rib])
}

/// Base, moving jaw, screw, handle bar, knob, jaw plate, plate screw and foot, in this order.
pub(super) fn parts(shapes: &mut Shapes, width: f64) -> Result<Vec<Named>> {
    let bar = raise(shapes, &Frame { origin: Vec3::Z * -45.0, ..Frame::WORLD }, &[circle(Vec3::ZERO, 4.0)], 90.0)?;
    let named = |name, look, body| Named { name, look, body };
    Ok(vec![
        named("Base", Look::Blue, base(shapes, width)?),
        named("Moving jaw", Look::Blue, slide(shapes, width)?),
        named("Screw", Look::Steel, screw(shapes)?),
        named("Handle bar", Look::Aluminium, bar),
        named("Knob", Look::Black, knob(shapes)?),
        named("Jaw plate", Look::Aluminium, plate(shapes, width)?),
        named("Plate screw", Look::Black, small_screw(shapes)?),
        named("Foot", Look::Red, foot(shapes)?),
    ])
}
