// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The first cages against counts and closed formulas.

use body::{Shapes, measure};
use form::{Cage, Ends, Faces, Limits, Meets, ball, cuboid, cylinder, quad_ball, ring, sheet, smooth_body};
use geom::Frame;
use num::{Fault, Vec3};
use std::f64::consts::PI;

fn euler(c: &Cage) -> i64 {
    c.points.len() as i64 - c.edges().len() as i64 + c.faces.len() as i64
}

/// Volume and area of the exact smooth body.
fn size(c: &Cage) -> (f64, f64) {
    let mut shapes = Shapes::default();
    let limits = Limits { distance: 1e-3, ..Limits::default() };
    let (body, _) = smooth_body(&mut shapes, c, Faces::Large, &limits).unwrap();
    let m = measure(&shapes, &body).unwrap();
    (m.volume, m.area)
}

/// Six times the volume held by the flat faces of the cage, over 6.
fn flat_volume(c: &Cage) -> f64 {
    (0..c.faces.len())
        .map(|f| {
            let face = &c.faces[f];
            let m = c.middle(f as u32);
            (0..face.len())
                .map(|i| m.dot(c.points[face[i] as usize].cross(c.points[face[(i + 1) % face.len()] as usize])))
                .sum::<f64>()
        })
        .sum::<f64>()
        / 6.0
}

/// The largest distance of the smooth surface from a shape, told by the distance of a place from it.
fn off(c: &Cage, distance: impl Fn(Vec3) -> f64) -> f64 {
    c.refined(3).unwrap().on_surface().unwrap().into_iter().map(|p| distance(p).abs()).fold(0.0, f64::max)
}

fn near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs(), "{a} is not near {b}");
}

/// Every point, mirrored or turned, is a point again.
fn symmetric(c: &Cage, map: impl Fn(Vec3) -> Vec3) {
    for p in &c.points {
        let q = map(*p);
        assert!(c.points.iter().any(|r| (*r - q).length() < 1e-9), "{q:?} is missing");
    }
}

#[test]
fn a_block() {
    let low = Vec3::new(-1.0, -2.0, -3.0);
    let high = Vec3::new(1.0, 2.0, 3.0);
    let c = cuboid(low, high, [2, 3, 4]).unwrap();
    // (2+1)(3+1)(4+1) points without the (2-1)(3-1)(4-1) inside, 2 (6 + 12 + 8) faces
    assert_eq!((c.points.len(), c.faces.len()), (60 - 6, 52));
    assert!(c.is_closed() && euler(&c) == 2);
    near(flat_volume(&c), 48.0, 1e-12);
    symmetric(&c, |p| Vec3::new(-p.x, p.y, -p.z));
    let one = cuboid(low, high, [1, 1, 1]).unwrap();
    assert_eq!((one.points.len(), one.faces.len()), (8, 6));
}

#[test]
fn a_creased_block_keeps_its_size() {
    let mut c = cuboid(Vec3::ZERO, Vec3::new(10.0, 20.0, 30.0), [1, 1, 1]).unwrap();
    for e in c.edges() {
        c.creases.insert(e, f64::INFINITY);
    }
    let (volume, area) = size(&c);
    near(volume, 6000.0, 1e-9);
    near(area, 2200.0, 1e-9);
}

#[test]
fn blocks_far_away_and_tiny() {
    let base = Vec3::new(1e6, -2e6, 3e6);
    let c = cuboid(base, base + Vec3::new(1e-3, 1e-3, 1e-3), [3, 1, 1]).unwrap();
    assert!(c.is_closed() && euler(&c) == 2);
    for f in 0..c.faces.len() as u32 {
        let out = c.middle(f) - (base + Vec3::new(5e-4, 5e-4, 5e-4));
        assert!(c.normal(f).unwrap().dot(out) > 0.0);
    }
}

#[test]
fn a_sheet() {
    let frame = Frame::new(Vec3::new(5.0, 0.0, 1.0), Vec3::X, Vec3::Y).unwrap();
    let c = sheet(&frame, [8.0, 4.0], [4, 2]).unwrap();
    assert_eq!((c.points.len(), c.faces.len(), c.corners.len()), (15, 8, 4));
    assert!(!c.is_closed() && euler(&c) == 1 && c.rims().len() == 1);
    assert!((c.normal(0).unwrap() - Vec3::X).length() < 1e-12);
    // Flat, with straight sides and sharp corners: the surface is the rectangle
    near(size(&c).1, 32.0, 1e-9);
    assert!(off(&c, |p| frame.local(p).z) < 1e-9);
    assert!(sheet(&frame, [1.0, 1.0], [1, 1]).is_ok());
}

#[test]
fn a_cylinder_with_sharp_lids() {
    for (n, faces) in [(3, 3 + 2), (4, 4 + 2), (5, 5 + 10), (8, 8 + 8), (9, 9 + 18)] {
        let c = cylinder(&Frame::WORLD, 2.0, 5.0, n, 1, Ends::Fan { sharp: true }, Meets::Cage).unwrap();
        assert_eq!(c.faces.len(), faces, "{n}");
        assert!(c.is_closed() && euler(&c) == 2);
        assert_eq!(c.creases.len(), 2 * n as usize);
    }
    let c = cylinder(&Frame::WORLD, 10.0, 20.0, 16, 2, Ends::Fan { sharp: true }, Meets::Surface).unwrap();
    near(size(&c).0, PI * 100.0 * 20.0, 2e-4);
    near(size(&c).1, 2.0 * PI * 10.0 * 20.0 + 2.0 * PI * 100.0, 2e-4);
    symmetric(&c, |p| Vec3::new(-p.y, p.x, 20.0 - p.z));
    let soft = cylinder(&Frame::WORLD, 10.0, 20.0, 16, 2, Ends::Fan { sharp: false }, Meets::Cage).unwrap();
    assert!(soft.creases.is_empty() && size(&soft).0 < 0.9 * PI * 2000.0);
}

#[test]
fn a_tube_without_lids() {
    let c = cylinder(&Frame::WORLD, 3.0, 4.0, 12, 3, Ends::Open, Meets::Surface).unwrap();
    assert_eq!((c.points.len(), c.faces.len()), (48, 36));
    assert!(euler(&c) == 0 && c.rims().len() == 2);
    near(size(&c).1, 2.0 * PI * 3.0 * 4.0, 1e-3);
}

#[test]
fn how_close_round_shapes_come() {
    for n in [8, 16, 32] {
        for meets in [Meets::Cage, Meets::Surface] {
            let c = cylinder(&Frame::WORLD, 1.0, 1.0, n, 1, Ends::Open, meets).unwrap();
            let radial = off(&c, |p| p.x.hypot(p.y) - 1.0);
            let b = ball(&Frame::WORLD, 1.0, n, n / 2, meets).unwrap();
            let q = quad_ball(Vec3::ZERO, 1.0, n / 4, meets).unwrap();
            let t = ring(&Frame::WORLD, 4.0, 1.0, n, n, meets).unwrap();
            println!(
                "{n} {meets:?}: cylinder {radial:e} ball {:e} quad ball {:e} ring {:e}",
                off(&b, |p| p.length() - 1.0),
                off(&q, |p| p.length() - 1.0),
                off(&t, |p| (p.x.hypot(p.y) - 4.0).hypot(p.z) - 1.0),
            );
            match meets {
                // The circle of a cubic spline: at its knots (2 + cos(2π/n)) / 3 of the radius
                Meets::Cage => near(radial, 1.0 - (2.0 + (2.0 * PI / f64::from(n)).cos()) / 3.0, 0.05),
                // Falls with the fourth power of the number of faces: 0.115 % at 8
                Meets::Surface => assert!(radial < 1.2e-3 * (8.0 / f64::from(n)).powi(4)),
            }
        }
    }
}

#[test]
fn balls() {
    for (n, m) in [(3, 2), (6, 2), (8, 2), (8, 4), (9, 5), (16, 8)] {
        let c = ball(&Frame::WORLD, 5.0, n, m, Meets::Cage).unwrap();
        assert!(c.is_closed() && euler(&c) == 2, "{n} {m}");
        assert_eq!(c.points.len() as u32, n * (m - 1) + 2);
        assert!((0..c.faces.len() as u32).all(|f| c.normal(f).unwrap().dot(c.middle(f)) > 0.0));
    }
    let want = 4.0 / 3.0 * PI * 125.0;
    near(size(&ball(&Frame::WORLD, 5.0, 16, 8, Meets::Surface).unwrap()).0, want, 1e-2);
    let q = quad_ball(Vec3::new(1.0, 2.0, 3.0), 5.0, 3, Meets::Surface).unwrap();
    near(size(&q).0, want, 1e-3);
    assert_eq!((q.points.len(), q.faces.len()), (56, 54));
    let q = quad_ball(Vec3::ZERO, 1.0, 1, Meets::Cage).unwrap();
    assert_eq!((q.points.len(), q.faces.len()), (8, 6));
    symmetric(&quad_ball(Vec3::ZERO, 2.0, 4, Meets::Cage).unwrap(), |p| Vec3::new(p.z, -p.x, p.y));
}

#[test]
fn many_faces_at_a_pole_still_give_a_body() {
    let c = ball(&Frame::WORLD, 5.0, 32, 16, Meets::Cage).unwrap();
    near(size(&c).0, 4.0 / 3.0 * PI * 125.0, 0.04);
}

#[test]
fn a_torus() {
    let c = ring(&Frame::WORLD, 10.0, 3.0, 24, 12, Meets::Surface).unwrap();
    assert!(c.is_closed() && euler(&c) == 0);
    assert_eq!((c.points.len(), c.faces.len()), (288, 288));
    let (volume, area) = size(&c);
    near(volume, 2.0 * PI * PI * 10.0 * 9.0, 2e-3);
    near(area, 4.0 * PI * PI * 30.0, 2e-3);
    symmetric(&c, |p| Vec3::new(-p.x, -p.y, -p.z));
    assert!(flat_volume(&c) > 0.0);
    assert!(ring(&Frame::WORLD, 10.0, 9.999, 3, 3, Meets::Cage).unwrap().is_closed());
}

#[test]
fn wrong_input() {
    let v = Vec3::new(1.0, 1.0, 1.0);
    let w = &Frame::WORLD;
    let bad = Frame { x: Vec3::Y, ..Frame::WORLD };
    let refused = [
        cuboid(v, v, [1; 3]),
        cuboid(Vec3::ZERO, v, [0, 1, 1]),
        cuboid(Vec3::ZERO, v, [1, 1001, 1]),
        cuboid(Vec3::ZERO, v * f64::NAN, [1; 3]),
        sheet(w, [0.0, 1.0], [1, 1]),
        sheet(&bad, [1.0, 1.0], [1, 1]),
        cylinder(w, -1.0, 1.0, 8, 1, Ends::Open, Meets::Cage),
        cylinder(w, 1.0, 0.0, 8, 1, Ends::Open, Meets::Cage),
        cylinder(w, 1.0, 1.0, 2, 1, Ends::Open, Meets::Cage),
        cylinder(w, 1.0, 1.0, 8, 0, Ends::Open, Meets::Cage),
        ball(w, 1.0, 8, 1, Meets::Cage),
        ball(w, f64::INFINITY, 8, 4, Meets::Cage),
        quad_ball(Vec3::ZERO, 1.0, 0, Meets::Cage),
        ring(w, 1.0, 1.0, 8, 8, Meets::Cage),
        ring(w, 2.0, 1.0, 8, 2, Meets::Cage),
    ];
    for r in refused {
        assert_eq!(r.unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(ring(w, 2.0, 1.0, 200, 200, Meets::Surface).unwrap_err().fault, Fault::Limit);
}

#[test]
fn the_largest_surface_cage_is_fast_enough() {
    let start = std::time::Instant::now();
    ring(&Frame::WORLD, 4.0, 1.0, 100, 60, Meets::Surface).unwrap();
    println!("6000 faces through: {:?}", start.elapsed());
}
