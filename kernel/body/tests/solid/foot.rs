// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A rib that runs into the rounded foot of a post.

use crate::shapes::{prism, v, volume};
use body::{Body, Mesh, Shapes, cut, join};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};

const STEPS: u32 = 192;
const ROWS: u32 = 48;

/// A plate with a post of radius 5 on it, whose foot is rounded by 2.
fn post(shapes: &mut Shapes) -> Body {
    let plane = |height: f64, way: Vec3| Surface::Plane { frame: Frame::around(Vec3::Z * height, way).unwrap() };
    let tube = Frame { origin: Vec3::Z * 2.0, ..Frame::WORLD };
    let rod = |radius: f64| Surface::Cylinder { frame: Frame::WORLD, radius };
    let surfaces = [plane(-1.0, -Vec3::Z), rod(9.0), plane(0.0, Vec3::Z), rod(5.0), plane(4.0, Vec3::Z)];
    let [under, rim, floor, side, top] = surfaces.map(|surface| shapes.number(surface));
    let ring = shapes.number(Surface::Torus { frame: tube, major: 7.0, minor: 2.0 });
    // The radius and the height of each circle, and the surface that ends there.
    let mut circles = vec![(9.0, -1.0, under), (9.0, 0.0, rim), (7.0, 0.0, floor)];
    circles.extend((1..=ROWS).map(|i| {
        let (sine, cosine) = (FRAC_PI_2 * i as f64 / ROWS as f64).sin_cos();
        (7.0 - 2.0 * sine, 2.0 - 2.0 * cosine, ring)
    }));
    circles.push((5.0, 4.0, side));
    let mut mesh = Mesh::default();
    for &(radius, height, _) in &circles {
        mesh.points.extend((0..STEPS).map(|i| {
            let (sine, cosine) = (TAU * i as f64 / STEPS as f64).sin_cos();
            v(radius * cosine, radius * sine, height)
        }));
    }
    let last = STEPS * (circles.len() as u32 - 1);
    for i in 0..STEPS {
        let next = (i + 1) % STEPS;
        for (row, &(_, _, surface)) in (0..last).step_by(STEPS as usize).zip(&circles[1..]) {
            mesh.triangles.push([row + i, row + next, row + STEPS + next]);
            mesh.triangles.push([row + i, row + STEPS + next, row + STEPS + i]);
            mesh.surfaces.extend([surface; 2]);
        }
        if i > 0 && next > 0 {
            mesh.triangles.extend([[0, next, i], [last, last + i, last + next]]);
            mesh.surfaces.extend([under, top]);
        }
    }
    Body { mesh, solid: true }
}

/// A wall of width 2 from the axis outwards, in the direction `turn`.
fn wall(shapes: &mut Shapes, turn: f64) -> Body {
    let along = v(turn.cos(), turn.sin(), 0.0);
    let frame = Frame::new(Vec3::ZERO, Vec3::Z, along).unwrap();
    let corners = [(0.0, -1.0), (8.5, -1.0), (8.5, 1.0), (0.0, 1.0)];
    let mut mesh = prism(&corners, 0.0, 3.0, 0);
    mesh.points.iter_mut().for_each(|p| *p = frame.point(*p));
    let sides = [
        (v(0.0, 0.0, 0.0), -Vec3::Z),
        (v(0.0, 0.0, 3.0), Vec3::Z),
        (v(0.0, -1.0, 0.0), -Vec3::Y),
        (v(8.5, 0.0, 0.0), Vec3::X),
        (v(0.0, 1.0, 0.0), Vec3::Y),
        (v(0.0, 0.0, 0.0), -Vec3::X),
    ];
    let numbers = sides.map(|(origin, way)| {
        let frame = Frame::around(frame.point(origin), frame.vector(way)).unwrap();
        shapes.number(Surface::Plane { frame })
    });
    mesh.surfaces.iter_mut().for_each(|surface| *surface = numbers[*surface as usize]);
    Body { mesh, solid: true }
}

/// The area of the facets of the foot that do not look to the middle of its tube, as all of them should.
fn folded(shapes: &Shapes, body: &Body) -> f64 {
    let mut found = 0.0;
    for (t, &surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        if matches!(shapes.surfaces[surface as usize], Surface::Torus { .. }) {
            let [a, b, c] = t.map(|corner| body.mesh.points[corner as usize]);
            let (across, at) = ((b - a).cross(c - a), (a + b + c) / 3.0);
            let middle = v(at.x, at.y, 0.0).unit().unwrap() * 7.0 + Vec3::Z * 2.0;
            if across.dot((middle - at).unit().unwrap()) < 0.9 * across.length() {
                found += across.length() / 2.0;
            }
        }
    }
    found
}

/// What the post leaves of the wall has the same foot, with facets of its own where the wall ends. Both have to have the
/// same edges there, also beside the end, or the facets of one lie folded over those of the other.
#[test]
fn a_rib_on_a_rounded_foot() {
    for turn in [0.1, 0.4, 0.785, 1.3, 2.356, 4.0] {
        let mut shapes = Shapes::default();
        let (post, wall) = (post(&mut shapes), wall(&mut shapes, turn));
        assert_eq!(folded(&shapes, &post), 0.0);
        let rib = cut(&shapes, &wall, &[&post]).unwrap();
        let whole = join(&shapes, &[&post, &rib]).unwrap();
        assert_eq!(folded(&shapes, &whole), 0.0, "turned by {turn}");
        let [post, rib, whole] = [&post, &rib, &whole].map(|body| volume(&body.mesh));
        assert!((post + rib - whole).abs() < 1e-3, "turned by {turn}: {whole} instead of {}", post + rib);
    }
}
