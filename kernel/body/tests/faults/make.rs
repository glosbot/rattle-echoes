// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines and bodies that the tests of the faults need.

use body::{Body, Mesh, Shapes};
use feature::{End, Extrude};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn at(x: f64, y: f64) -> Vec3 {
    v(x, y, 0.0)
}

pub fn level(z: f64) -> Frame {
    Frame { origin: Vec3::Z * z, ..Frame::WORLD }
}

pub fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let direction = way.unit().expect("two places");
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
}

pub fn arc(centre: Vec3, radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: centre, ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

pub fn border(pieces: impl IntoIterator<Item = Segment>) -> Border {
    (0..).zip(pieces).collect()
}

pub fn polygon(corners: &[Vec3]) -> Border {
    let count = corners.len();
    border((0..count).map(|i| line(corners[i], corners[(i + 1) % count])))
}

pub fn rectangle(low: Vec3, high: Vec3) -> Border {
    polygon(&[at(low.x, low.y), at(high.x, low.y), at(high.x, high.y), at(low.x, high.y)])
}

/// A rectangle around the origin with round corners.
pub fn rounded(wide: f64, deep: f64, r: f64) -> Border {
    let (x, y, q) = (wide / 2.0, deep / 2.0, FRAC_PI_2);
    border([
        line(at(r - x, -y), at(x - r, -y)),
        arc(at(x - r, r - y), r, -q, 0.0),
        line(at(x, r - y), at(x, y - r)),
        arc(at(x - r, y - r), r, 0.0, q),
        line(at(x - r, y), at(r - x, y)),
        arc(at(r - x, y - r), r, q, 2.0 * q),
        line(at(-x, y - r), at(-x, r - y)),
        arc(at(r - x, r - y), r, 2.0 * q, 3.0 * q),
    ])
}

pub fn circle(centre: Vec3, radius: f64) -> Border {
    border([arc(centre, radius, 0.0, TAU)])
}

pub fn hole(centre: Vec3, radius: f64) -> Border {
    border([arc(centre, radius, TAU, 0.0)])
}

pub fn raise(shapes: &mut Shapes, place: Frame, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    feature::extrude(shapes, &Extrude { place, borders, start, end, taper: [0.0; 2], solid: true })
}

pub fn sheet(shapes: &mut Shapes, place: Frame, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    feature::extrude(shapes, &Extrude { place, borders, start, end, taper: [0.0; 2], solid: false })
}

pub fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    raise(shapes, level(0.0), &[rectangle(low, high)], low.z, high.z)
}

pub fn cone(shapes: &mut Shapes, from: Vec3, r: f64, to: Vec3, s: f64) -> Result<Body> {
    feature::cone(shapes, End { centre: from, radius: r }, End { centre: to, radius: s })
}

pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, r: f64) -> Result<Body> {
    cone(shapes, from, r, to, r)
}

/// Bodies that lie apart as one.
pub fn together(bodies: &[Body]) -> Body {
    let mut mesh = Mesh::default();
    for body in bodies {
        let before = mesh.points.len() as u32;
        mesh.points.extend_from_slice(&body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|corners| corners.map(|corner| corner + before)));
        mesh.surfaces.extend_from_slice(&body.mesh.surfaces);
    }
    Body { mesh, solid: bodies[0].solid }
}

/// `count` places evenly around the z axis.
pub fn around(count: usize, radius: f64, first: f64) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let (sin, cos) = (first.to_radians() + TAU * i as f64 / count as f64).sin_cos();
        at(radius * cos, radius * sin)
    })
}

/// The clocks of these tests only tell seconds from minutes: a computer that does other work meanwhile may take so many
/// times as long as a quiet one.
pub const BUSY: f64 = 4.0;

/// Runs a work and prints how long it took.
pub fn timed<T>(name: &str, work: impl FnOnce() -> T) -> (T, f64) {
    let start = std::time::Instant::now();
    let done = work();
    let seconds = start.elapsed().as_secs_f64();
    println!("TIME {name}: {seconds:.2} s");
    (done, seconds)
}

/// Volume and area.
pub fn size(shapes: &Shapes, body: &Body) -> [f64; 2] {
    let size = body::measure(shapes, body).expect("a size");
    [size.volume, size.area]
}

/// How many faces, edges and corners.
pub fn counts(shapes: &Shapes, body: &Body) -> [usize; 3] {
    let all = body::topology(shapes, body).expect("faces and edges");
    [all.faces.len(), all.edges.len(), all.corners.len()]
}

pub fn near(what: &str, found: f64, wanted: f64, slack: f64) {
    assert!((found - wanted).abs() <= slack, "{what}: {found} instead of {wanted}, {:.3e} off", found - wanted);
}
