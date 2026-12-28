// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Borders for the tests, and what is known about them without the function that is tested.

use body::{Body, Mesh, Shapes};
use feature::{Extrude, extrude};
use geom::{Curve, DISTANCE, Frame, Segment};
use num::{Matrix, Result, Vec2, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

pub fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// Clockwise when `end` is smaller than `start`.
pub fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

pub fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

pub fn polygon(corners: &[Vec3]) -> Border {
    let next = |i: usize| corners[(i + 1) % corners.len()];
    border((0..corners.len()).map(|i| line(corners[i], next(i))).collect())
}

pub fn rectangle(low: Vec3, high: Vec3) -> Border {
    polygon(&[low, v(high.x, low.y), high, v(low.x, high.y)])
}

pub fn rounded(low: Vec3, high: Vec3, radius: f64) -> Border {
    let (a, b) = (low + v(radius, radius), high - v(radius, radius));
    let quarter = |x: f64, y: f64, from: f64| arc(v(x, y), radius, from * TAU / 4.0, (from + 1.0) * TAU / 4.0);
    border(vec![
        line(v(a.x, low.y), v(b.x, low.y)),
        quarter(b.x, a.y, 3.0),
        line(v(high.x, a.y), v(high.x, b.y)),
        quarter(b.x, b.y, 0.0),
        line(v(b.x, high.y), v(a.x, high.y)),
        quarter(a.x, b.y, 1.0),
        line(v(low.x, b.y), v(low.x, a.y)),
        quarter(a.x, a.y, 2.0),
    ])
}

pub fn circle(centre: Vec3, radius: f64) -> Border {
    border(vec![arc(centre, radius, 0.0, TAU)])
}

pub fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect()
}

pub fn areas(borders: &[Border]) -> (f64, f64) {
    areas_in(&Frame::WORLD, borders)
}

/// The same border, each piece moved by `by` to another side, so that the ends miss each other by nearly twice that.
pub fn apart(border: &Border, by: f64) -> Border {
    let moved = |(i, (number, piece)): (usize, &(u32, Segment))| {
        let (sin, cos) = (2.4 * i as f64).sin_cos();
        let space = Matrix { x: Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: v(by * cos, by * sin) };
        (*number, piece.moved(&space).expect("a move"))
    };
    border.iter().enumerate().map(moved).collect()
}

/// The area that the borders enclose: the exact one, and the one between the facets that their curves have in `place`.
pub fn areas_in(place: &Frame, borders: &[Border]) -> (f64, f64) {
    let space = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
    let (mut exact, mut facets) = (0.0, 0.0);
    for (_, piece) in borders.iter().flatten() {
        let part = |a: Vec3, b: Vec3| (a.x * b.y - a.y * b.x) / 2.0;
        exact += match &piece.curve {
            Curve::Line { .. } => part(piece.start_point(), piece.end_point()),
            Curve::Circle { frame, radius } => {
                // The triangle at the centre becomes a sector.
                let (centre, turn) = (frame.origin, (piece.end - piece.start) * frame.z.z.signum());
                part(centre, piece.end_point()) - part(centre, piece.start_point()) + radius * radius * turn / 2.0
            }
            _ => panic!("only lines and circles"),
        };
        let stops = piece.moved(&space).unwrap().facets(DISTANCE, &[]).unwrap();
        facets += stops.windows(2).map(|t| part(piece.curve.point(t[0]), piece.curve.point(t[1]))).sum::<f64>();
    }
    (exact, facets)
}

pub fn push(shapes: &mut Shapes, place: Frame, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    let body = extrude(shapes, &Extrude { place, borders, start, end, taper: [0.0, 0.0], solid: true })?;
    let mut used: Vec<u32> = body.mesh.triangles.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    assert_eq!(used.len(), body.mesh.points.len(), "points without a triangle");
    Ok(body)
}

pub struct Size {
    pub volume: f64,
    pub area: f64,
    pub centre: Vec3,
}

/// The size of the facets themselves. `body::measure` answers for the exact surfaces.
pub fn size(mesh: &Mesh) -> Size {
    let base = mesh.points[0];
    let (mut volume, mut area, mut moment) = (0.0, 0.0, Vec3::new(0.0, 0.0, 0.0));
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize] - base);
        let part = a.dot(b.cross(c)) / 6.0;
        volume += part;
        area += (b - a).cross(c - a).length() / 2.0;
        moment = moment + (a + b + c) * (part / 4.0);
    }
    Size { volume, area, centre: base + moment / volume }
}

pub fn volume(body: &Body) -> f64 {
    size(&body.mesh).volume
}

/// The points of a body at one height, in the plane of the sketch.
pub fn level(body: &Body, height: f64) -> Vec<Vec2> {
    body.mesh.points.iter().filter(|p| p.z == height).map(|p| Vec2::new(p.x, p.y)).collect()
}

pub fn near(a: f64, b: f64, limit: f64) {
    assert!((a - b).abs() <= limit, "{a} is not {b}: {:e} apart", a - b);
}

/// The same numbers in every run.
pub struct Random(pub u64);

impl Random {
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }

    pub fn chance(&mut self, share: f64) -> bool {
        self.between(0.0, 1.0) < share
    }

    pub fn frame(&mut self) -> Frame {
        let mut vector =
            |size: f64| Vec3::new(self.between(-size, size), self.between(-size, size), self.between(-size, size));
        Frame::new(vector(200.0), vector(1.0), vector(1.0)).expect("a frame")
    }
}
