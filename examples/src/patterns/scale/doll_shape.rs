// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The shape of a nesting doll: its outline of three arcs, the body turned from it, and its volume by formula.

use crate::draw::{arc, at, border, line};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3,
    solid::{Revolve, revolve},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The outline is three arcs that go on into each other: a round belly, a hollow neck and a round head. The belly and
/// the head have their middles on the axis, at these heights.
pub(super) const BELLY: [f64; 2] = [16.0, 19.0];
pub(super) const HEAD: [f64; 2] = [41.0, 13.0];
pub(super) const NECK: f64 = 8.0;
pub(super) const TOP: f64 = HEAD[0] + HEAD[1];

/// The middle of the circle of the neck: beside the axis, where it touches both others from outside.
fn neck() -> Vec3 {
    let (apart, one, two) = (HEAD[0] - BELLY[0], BELLY[1] + NECK, HEAD[1] + NECK);
    let up = (one * one - two * two + apart * apart) / (2.0 * apart);
    at((one * one - up * up).sqrt(), BELLY[0] + up)
}

/// The doll, grown outwards by `more` millimetres: the outline turned around the axis.
pub(super) fn turned(shapes: &mut Shapes, more: f64) -> Result<Body> {
    let (belly, head, neck) = (BELLY[1] + more, HEAD[1] + more, neck());
    let (low, high) = (at(0.0, BELLY[0]), at(0.0, HEAD[0]));
    let angle = |from: Vec3, to: Vec3| (to - from).y.atan2((to - from).x);
    let foot = (belly * belly - BELLY[0] * BELLY[0]).sqrt();
    // The neck runs the other way round: it curves inwards.
    let turn = |a: f64| if a < 0.0 { a + TAU } else { a };
    let outline = border([
        line(at(0.0, 0.0), at(foot, 0.0))?,
        arc(low, belly, (-BELLY[0]).atan2(foot), angle(low, neck)),
        arc(neck, NECK - more, turn(angle(neck, low)), turn(angle(neck, high))),
        arc(high, head, angle(high, neck), FRAC_PI_2),
        line(at(0.0, HEAD[0] + head), at(0.0, 0.0))?,
    ]);
    // The plane that holds the axis and looks to the side: the seams of the faces are at the back.
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}

/// Two parts of a ball and the hollow ring between them, each by the formula for a turned circle.
pub(super) fn volume_of_outline() -> f64 {
    let neck = neck();
    let toward = |height: f64, radius: f64| (neck - at(0.0, height)).y / (radius + NECK) * radius + height;
    // Where the arcs meet, seen from the axis.
    let (below, above) = (toward(BELLY[0], BELLY[1]), toward(HEAD[0], HEAD[1]));
    let ball = |[middle, radius]: [f64; 2], from: f64, to: f64| {
        let part = |z: f64| radius * radius * z - (z - middle).powi(3) / 3.0;
        PI * (part(to) - part(from))
    };
    let ring = |z: f64| {
        let u = z - neck.y;
        let root = (NECK * NECK - u * u).sqrt();
        let half = (u * root + NECK * NECK * (u / NECK).asin()) / 2.0;
        PI * ((neck.x * neck.x + NECK * NECK) * u - u.powi(3) / 3.0 - 2.0 * neck.x * half)
    };
    ball(BELLY, 0.0, below) + ring(above) - ring(below) + ball(HEAD, above, TOP)
}
