// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An outline that is one closed curve with a corner where it begins, as the section of a wing: its walls are one surface
//! each, and that surface meets itself in the edge of the corner.

use crate::make::{line, pushed, v};
use crate::seen::written;
use body::{Body, Shapes};
use feature::{Axis, Loft, Revolve, Section, Sweep};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

type Make = fn(&mut Shapes) -> Body;

/// The wing in the plane, moved along x.
fn wing(x: f64, size: f64) -> area2d::Border {
    let points = [[90.0, 0.0], [40.0, 14.0], [-50.0, 18.0], [-90.0, 0.0], [-50.0, -8.0], [40.0, -3.0], [90.0, 0.0]];
    let points = points.map(|[px, y]| v(x + size * px, size * y, 0.0)).to_vec();
    let knots = [vec![0.0; 4], vec![0.25, 0.5, 0.75], vec![1.0; 4]].concat();
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    vec![(0, Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 })]
}

fn extruded(shapes: &mut Shapes) -> Body {
    pushed(shapes, &[wing(0.0, 0.2)], 0.0, 10.0)
}

fn revolved(shapes: &mut Shapes, angle: f64) -> Body {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let borders = [wing(40.0, 0.2)];
    let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: angle, solid: true };
    feature::revolve(shapes, &step).unwrap()
}

fn swept(shapes: &mut Shapes) -> Body {
    let borders = [wing(0.0, 0.2)];
    let circle = Curve::Circle {
        frame: Frame { origin: v(0.0, 40.0, 0.0), x: -Vec3::Y, y: Vec3::Z, z: -Vec3::X },
        radius: 40.0,
    };
    let path = [Segment { curve: circle, start: 0.0, end: 1.0 }];
    let step = Sweep {
        place: Frame::WORLD,
        borders: &borders,
        path: &path,
        keeps_direction: false,
        twist: 0.3,
        scale: 1.0,
        solid: true,
    };
    feature::sweep(shapes, &step).unwrap()
}

fn lofted(shapes: &mut Shapes) -> Body {
    let (low, high) = ([wing(0.0, 0.2)], [wing(0.0, 0.1)]);
    let up = |z: f64| Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    let sections = [Section { place: up(0.0), borders: &low }, Section { place: up(30.0), borders: &high }];
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    feature::loft(shapes, &step).unwrap()
}

/// A drop whose tip lies on the axis.
fn drop_on_axis(shapes: &mut Shapes) -> Body {
    let points = vec![v(0.0, 0.0, 0.0), v(9.0, 6.0, 0.0), v(9.0, 12.0, 0.0), v(0.0, 18.0, 0.0)];
    let knots = [vec![0.0; 4], vec![1.0; 4]].concat();
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    let curve = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 };
    let border = [vec![(0, curve), (1, line(v(0.0, 18.0, 0.0), Vec3::ZERO))]];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let step = Revolve { place: Frame::WORLD, borders: &border, axis, start: 0.0, end: TAU, solid: true };
    feature::revolve(shapes, &step).unwrap()
}

pub fn all() -> Vec<(&'static str, Make)> {
    vec![
        ("wing extruded", extruded),
        ("wing turned once", |shapes| revolved(shapes, TAU)),
        ("wing turned in part", |shapes| revolved(shapes, 1.0)),
        ("wing swept", swept),
        ("wing lofted", lofted),
        ("drop on the axis", drop_on_axis),
    ]
}

/// The area inside the wing at a size of 1, and the distance of its centre from its origin, by the Green integral of a
/// spline of degree 3: exact with four Gauss places on each piece.
fn inside() -> (f64, f64) {
    let border = wing(0.0, 1.0);
    let curve = &border[0].1.curve;
    let places =
        [(-0.861_136_311_594_052_6, 0.347_854_845_137_453_9), (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1)];
    let (mut area, mut moment) = (0.0, 0.0);
    for piece in 0..4 {
        // Two halves of each piece: the moment has degree 8
        for half in 0..2 {
            let (from, wide) = (f64::from(piece) / 4.0 + f64::from(half) / 8.0, 1.0 / 16.0);
            for (at, weight) in places.into_iter().flat_map(|(at, weight)| [(at, weight), (-at, weight)]) {
                let [p, along, _] = curve.derivatives(from + wide * (1.0 + at));
                area += weight * wide * p.x * along.y;
                moment += weight * wide * p.x * p.x / 2.0 * along.y;
            }
        }
    }
    (area, moment / area)
}

#[test]
fn walls_of_one_curve_have_the_edge_of_its_corner() {
    let (area, off) = inside();
    let (area, off) = (area * 0.04, off * 0.2);
    for (name, make, right) in [
        ("extruded", extruded as Make, 10.0 * area),
        // Pappus
        ("turned once", |shapes| revolved(shapes, TAU), TAU * (40.0 + off) * area),
        ("turned in part", |shapes| revolved(shapes, 1.0), (40.0 + off) * area),
        // A pyramid without its tip
        ("lofted", lofted, 30.0 * area * (1.0 + 0.5 + 0.25) / 3.0),
    ] {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes);
        let file = written(&shapes, &body).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert!((file.volume - right).abs() < 1e-5 * right, "{name}: {} instead of {right}", file.volume);
        assert!(file.notes.is_empty(), "{name}: {:?}", file.notes);
        file.comes_back().unwrap_or_else(|why| panic!("{name}: {why}"));
    }
}
