// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sections for the tests, and what is known about a skin without the function that is tested.

#[path = "../extrude/outlines.rs"]
#[allow(dead_code)]
mod outlines;

use body::{Body, Shapes};
use feature::{Loft, LoftWays, Section, loft, loft_with};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, Surface};
use num::{Result, Vec3};
pub use outlines::*;
use sketch::Border;
use std::sync::Arc;

/// Borders at a height over the floor.
pub fn at(height: f64) -> Frame {
    Frame { origin: Vec3::Z * height, ..Frame::WORLD }
}

pub fn through(shapes: &mut Shapes, sections: &[(Frame, Vec<Border>)], closed: bool, solid: bool) -> Result<Body> {
    let sections: Vec<Section> = sections.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed, solid })
}

/// The same with conditions, straight sides or lines by hand.
pub fn with(shapes: &mut Shapes, sections: &[(Frame, Vec<Border>)], closed: bool, ways: &LoftWays) -> Result<Body> {
    let sections: Vec<Section> = sections.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft_with(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed, solid: true }, ways)
}

/// A solid that is closed, stands the right way out, has no idle points, and whose facets are within `DISTANCE`
/// of their surfaces.
pub fn solid(shapes: &mut Shapes, sections: &[(Frame, Vec<Border>)]) -> Body {
    let body = through(shapes, sections, false, true).expect("a loft through good sections");
    sound(shapes, &body);
    assert!(volume(&body) > 0.0);
    body
}

pub fn sound(shapes: &Shapes, body: &Body) {
    if body.solid {
        assert_eq!(body.mesh.check(), Ok(()));
    }
    let mut used: Vec<u32> = body.mesh.triangles.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    assert_eq!(used.len(), body.mesh.points.len(), "points without a triangle");
    // A spline surface answers slowly, so a few hundred triangles stand for all
    let step = body.mesh.triangles.len() / 200 + 1;
    let finders: Vec<_> = shapes
        .surfaces
        .iter()
        .map(|surface| if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None })
        .collect();
    for (t, &surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces).step_by(step) {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        let off = |p: Vec3| match &finders[surface as usize] {
            Some(finder) => finder.nearest(p).distance.abs(),
            None => shapes.surfaces[surface as usize].nearest(p).distance.abs(),
        };
        for corner in [a, b, c] {
            assert!(off(corner) < 1e-7, "a corner is {} off its surface", off(corner));
        }
        for inside in [(a + b + c) / 3.0, (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0] {
            assert!(off(inside) <= DISTANCE, "a facet is {} off its surface", off(inside));
        }
    }
}

/// A closed curve through points, as a sketch makes it.
pub fn closed_spline(points: &[Vec3]) -> Border {
    let spline = Spline::fitted(points, true, [None, None]).expect("a curve through different points");
    let (start, end) = spline.domain();
    border(vec![Segment { curve: Curve::Spline(Arc::new(spline)), start, end }])
}

pub fn ellipse_points(a: f64, b: f64, turn: f64, count: usize) -> Vec<Vec3> {
    let point = |i: usize| {
        let (sin, cos) = (i as f64 / count as f64 * std::f64::consts::TAU).sin_cos();
        let (x, y) = (a * cos, b * sin);
        v(x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos())
    };
    (0..count).map(point).collect()
}

pub fn square(half: f64) -> Border {
    rectangle(v(-half, -half), v(half, half))
}

/// A curve through points, as a sketch makes it.
pub fn spline(points: &[Vec3], start: Option<Vec3>) -> Segment {
    let spline = Spline::through(points, start, None).expect("different points");
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// How many surfaces of each kind: planes, cylinders, cones, balls, rings, splines.
pub fn kinds(shapes: &Shapes) -> [usize; 6] {
    let mut kinds = [0; 6];
    for surface in &shapes.surfaces {
        kinds[match surface {
            Surface::Plane { .. } => 0,
            Surface::Cylinder { .. } => 1,
            Surface::Cone { .. } => 2,
            Surface::Sphere { .. } => 3,
            Surface::Torus { .. } => 4,
            Surface::Spline(_) => 5,
        }] += 1;
    }
    kinds
}
