// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turned bodies.

use crate::shapes::*;
use crate::ways::{integral, made, same};
use body::topology;
use feature::{Axis, Revolve, revolve, revolve_aslant};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::TAU;

/// Upright, with x to the right and y up.
const WALL: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };

fn upright(y: f64) -> Axis {
    Axis { origin: Vec3::Y * y, direction: Vec3::Z }
}

fn all_around<'a>(borders: &'a [Border], axis: Axis, solid: bool) -> Revolve<'a> {
    Revolve { place: WALL, borders, axis, start: 0.0, end: TAU, solid }
}

/// The integral of a value over a curve.
fn over(piece: &Segment, value: impl Fn(Vec3, Vec3) -> f64) -> f64 {
    let mut stops = vec![piece.start];
    if let Curve::Spline(spline) = &piece.curve {
        stops.extend(spline.knots.iter().filter(|&&t| t > piece.start && t < piece.end));
    }
    stops.push(piece.end);
    let at = |t: f64| {
        let [point, way, _] = piece.curve.derivatives(t);
        value(point, way)
    };
    stops.windows(2).map(|ends| integral([ends[0], ends[1]], 8, at)).sum()
}

/// Around an axis beside its plane a line leaves a hyperboloid. It took 28.7 s.
#[test]
fn a_line_beside_the_axis() {
    let side = line(v(48.0, 112.0), v(16.0, 168.0));
    let outline = [border(vec![side.clone()])];
    let beside = 22.0;
    let (shapes, body, sizes) =
        made("a hyperboloid", |shapes| revolve_aslant(shapes, &all_around(&outline, upright(beside), false)));
    // A piece of the line moves along the circle, and its part along that circle sweeps over nothing
    let exact = TAU
        * over(&side, |p, way| {
            let radius = p.x.hypot(beside);
            let along = way.x * beside / radius;
            radius * (way.dot(way) - along * along).sqrt()
        });
    same("the area of a hyperboloid", sizes.area, exact, 1e-9);
    assert_eq!(topology(&shapes, &body).expect("a sound sheet").faces.len(), 1);
}

/// Four lines around an axis 10 mm beside their plane. It took 70 s. Seen along the axis every point goes around as if
/// the axis were in the plane, and only the distance from its shadow there counts (Pappus).
#[test]
fn a_ring_beside_the_axis() {
    let outline = [rectangle(v(38.0, 0.0), v(58.0, 30.0))];
    for part in [1.0, 0.75, 0.1] {
        let step = Revolve { end: TAU * part, ..all_around(&outline, upright(10.0), true) };
        let (shapes, body, sizes) = made("a ring", |shapes| revolve_aslant(shapes, &step));
        same("the volume of a ring", sizes.volume, TAU * part * 48.0 * 600.0, 1e-9);
        // The walls are round, and the floor and the top flat
        let (inner, outer) = (38f64.hypot(10.0), 58f64.hypot(10.0));
        let ends = if part < 1.0 { 1200.0 } else { 0.0 };
        let area = TAU * part * (30.0 * (inner + outer) + 58.0 * 58.0 - 38.0 * 38.0) + ends;
        same("the area of a ring", sizes.area, area, 1e-9);
        let faces = topology(&shapes, &body).expect("a sound body").faces.len();
        assert_eq!(faces, if part < 1.0 { 6 } else { 4 });
    }
}

/// An arc, a spline and slanted lines around an axis beside their plane and leaning in it.
#[test]
fn curves_beside_the_axis() {
    let bow = spline(&[v(30.0, 0.0), v(42.0, 9.0), v(33.0, 20.0), v(38.0, 30.0)], None);
    let outline = [border(vec![
        line(v(20.0, 0.0), v(30.0, 0.0)),
        bow,
        line(v(38.0, 30.0), v(24.0, 30.0)),
        arc(v(24.0, 20.0), 10.0, TAU / 4.0, TAU / 2.0),
        line(v(14.0, 20.0), v(20.0, 0.0)),
    ])];
    let moment: f64 = outline[0].iter().map(|(_, piece)| over(piece, |p, way| p.x * p.x / 2.0 * way.y)).sum();
    for part in [1.0, 0.4] {
        let step = Revolve { end: TAU * part, ..all_around(&outline, upright(-6.0), true) };
        let (_, _, sizes) = made("a bent ring", |shapes| revolve_aslant(shapes, &step));
        same("a bent ring", sizes.volume, TAU * part * moment, 1e-8);
    }
}

/// A vessel with a wall of two splines, open for 100 degrees. Measuring took 33 s.
#[test]
fn a_vessel_of_splines() {
    let out = [v(45.0, 0.0), v(62.0, 40.0), v(58.0, 110.0), v(24.0, 180.0), v(38.0, 260.0)];
    let inside: Vec<Vec3> = out.iter().rev().map(|p| *p - v(3.0, 0.0)).collect();
    let outline =
        [border(vec![spline(&out, None), line(out[4], inside[0]), spline(&inside, None), line(inside[4], out[0])])];
    let angle = 260f64.to_radians();
    let step = Revolve { end: angle, ..all_around(&outline, upright(0.0), true) };
    let (_, _, sizes) = made("a vessel", |shapes| revolve(shapes, &step));
    let pieces = || outline[0].iter().map(|(_, piece)| piece);
    let moment: f64 = pieces().map(|piece| over(piece, |p, way| p.x * p.x / 2.0 * way.y)).sum();
    same("the volume of a vessel", sizes.volume, angle * moment, 1e-8);
    let walls: f64 = pieces().map(|piece| over(piece, |p, way| p.x * way.length())).sum();
    let ends: f64 = pieces().map(|piece| over(piece, |p, way| p.x * way.y)).sum();
    same("the area of a vessel", sizes.area, angle * walls + 2.0 * ends, 1e-7);
}
