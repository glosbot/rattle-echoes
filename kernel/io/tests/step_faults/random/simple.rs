// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The primitives.

use super::Make;
use super::dice::Dice;
use crate::make::{arc, line, outline, v};
use body::{Body, Shapes};
use feature::{Axis, End, Revolve, Wedge};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub fn all() -> Vec<(&'static str, Make)> {
    vec![
        ("cuboid", cuboid),
        ("cylinder", cylinder),
        ("cone", cone),
        ("sphere", sphere),
        ("torus", torus),
        ("fruit", fruit),
        ("wedge", wedge),
        ("prism", prism),
        ("elliptic", elliptic),
        ("ellipsoid", ellipsoid),
    ]
}

pub fn cuboid(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let size = v(dice.size(2.0, 200.0), dice.size(2.0, 200.0), dice.size(2.0, 200.0));
    feature::cuboid(shapes, &Frame::WORLD, size)
}

pub fn cylinder(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let radius = dice.size(1.0, 60.0);
    let top = v(0.0, 0.0, dice.size(2.0, 150.0));
    feature::cone(shapes, End { centre: Vec3::ZERO, radius }, End { centre: top, radius })
}

fn cone(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let radius = dice.size(2.0, 60.0);
    let other = if dice.whole(3) == 0 { 0.0 } else { dice.size(0.5, 60.0) };
    let top = v(0.0, 0.0, dice.size(2.0, 150.0));
    feature::cone(shapes, End { centre: Vec3::ZERO, radius }, End { centre: top, radius: other })
}

pub fn sphere(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let radius = dice.size(2.0, 80.0);
    if dice.coin() {
        return feature::sphere(shapes, Vec3::ZERO, radius);
    }
    let one = dice.size(-radius, radius);
    let other = if dice.coin() { radius } else { dice.size(-radius, radius) };
    let angle = if dice.coin() { TAU } else { dice.real(0.3, 6.0) };
    feature::sphere_part(shapes, &Frame::WORLD, radius, [one, other], angle)
}

pub fn torus(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let minor = dice.size(1.0, 25.0);
    let major = minor + dice.size(0.5, 70.0);
    let angle = dice.real(0.3, 6.0);
    match dice.whole(3) {
        0 => feature::torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, major, minor),
        1 => feature::torus_slice(shapes, &Frame::WORLD, major, minor, angle),
        _ => {
            // Both angles on the outer half of the tube, or both on the inner one
            let middle = if dice.coin() { 0.0 } else { PI };
            let tube = [middle + dice.real(-1.5, -0.2), middle + dice.real(0.2, 1.5)];
            let angle = if dice.coin() { TAU } else { angle };
            feature::torus_part(shapes, &Frame::WORLD, major, minor, tube, angle)
        }
    }
}

/// An outline in the plane of x and y turned around the y axis, wholly or in part.
fn turned(dice: &mut Dice, shapes: &mut Shapes, pieces: Vec<Segment>) -> Result<Body> {
    let borders = [outline(pieces)];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let end = if dice.coin() { TAU } else { dice.real(0.3, 6.0) };
    let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end, solid: true };
    feature::revolve(shapes, &step)
}

/// A lemon when the centre of its arc lies across the axis, otherwise an apple.
fn fruit(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let r = dice.size(3.0, 80.0);
    let centre = dice.size(-0.9 * r, 0.9 * r);
    let end = (-centre / r).acos();
    let curve = arc(centre, 0.0, r, -end, end);
    let back = line(curve.end_point(), curve.start_point());
    turned(dice, shapes, vec![curve, back])
}

fn wedge(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let bottom = [dice.size(2.0, 100.0), dice.size(2.0, 100.0)];
    let mut top = [dice.size(1.0, 100.0), dice.size(1.0, 100.0)];
    match dice.whole(4) {
        0 => top[0] = 0.0,
        1 => top = [0.0; 2],
        _ => {}
    }
    let shift = [dice.size(-40.0, 40.0), dice.size(-40.0, 40.0)];
    let height = dice.size(2.0, 100.0);
    feature::wedge(shapes, &Frame::WORLD, &Wedge { bottom, top, shift, height })
}

pub fn prism(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let sides = 3 + dice.whole(10);
    let radius = dice.size(3.0, 80.0);
    let other = match dice.whole(4) {
        0 => 0.0,
        1 => dice.size(1.0, 80.0),
        _ => radius,
    };
    feature::pyramid(shapes, &Frame::WORLD, sides, [radius, other], dice.size(2.0, 150.0))
}

fn elliptic(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let radius = dice.size(4.0, 60.0);
    let minor = dice.size(2.0, radius);
    let other = match dice.whole(4) {
        0 => 0.0,
        1 => dice.size(2.0, 60.0),
        _ => radius,
    };
    let top = v(dice.size(-20.0, 20.0), 0.0, dice.size(2.0, 150.0));
    let ends = [End { centre: Vec3::ZERO, radius }, End { centre: top, radius: other }];
    feature::elliptical_cone(shapes, ends[0], ends[1], Vec3::X, minor)
}

/// Half an ellipse turned around one of its axes, a long or a flat ellipsoid.
fn ellipsoid(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let major = dice.size(5.0, 90.0);
    let minor = dice.size(2.0, major);
    let is_long = dice.coin();
    let x = if is_long { Vec3::Y } else { Vec3::X };
    let frame = Frame { origin: Vec3::ZERO, x, y: Vec3::Z.cross(x), z: Vec3::Z };
    let (start, end) = if is_long { (PI, TAU) } else { (-FRAC_PI_2, FRAC_PI_2) };
    let curve = Segment { curve: Curve::Ellipse { frame, major, minor }, start, end };
    let back = line(curve.end_point(), curve.start_point());
    turned(dice, shapes, vec![curve, back])
}
