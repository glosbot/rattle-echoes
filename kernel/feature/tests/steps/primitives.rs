// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::*;
use crate::sound::sound;
use body::{Body, Measure, Shapes};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::Vec3;
use std::f64::consts::PI;

struct Exact {
    volume: f64,
    area: f64,
    centre: Vec3,
    faces: usize,
    /// The smallest one.
    radius: f64,
}

/// The exact numbers; the facets may be off by 0.05 % of the volume, or 0.0015 mm times the surface.
/// `body::measure` is right to a millionth, but on a small radius less: its error grows with the square of what the
/// facets cut off, 0.0004 for a ball with a radius of 0.09 mm.
fn check(shapes: &Shapes, body: &Body, exact: Exact) -> Measure {
    let Exact { volume, area, centre, faces, radius } = exact;
    let measure = sound(shapes, body);
    let share = 1e-6 + 4.0 * (0.001 / radius).powi(2);
    near(measure.volume, volume, share * volume);
    near(measure.area, area, share * area);
    let length = (measure.high - measure.low).length();
    // Worst at the tip of a thin cone.
    assert!((measure.centre - centre).length() < 2.0 * share * length, "{:?} {centre:?}", measure.centre);
    near(size(&body.mesh).volume, volume, (0.0005 * volume).max(0.0015 * area));
    assert_eq!(body::topology(shapes, body).unwrap().faces.len(), faces);
    measure
}

#[test]
fn boxes() {
    let mut random = Random(21);
    for _ in 0..50 {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let [x, y, z] = [0; 3].map(|_| random.between(0.05, 300.0));
        let body = cuboid(&mut shapes, &place, Vec3::new(x, y, z)).unwrap();
        let area = 2.0 * (x * y + y * z + z * x);
        let exact = Exact { volume: x * y * z, area, centre: place.origin, faces: 6, radius: f64::INFINITY };
        check(&shapes, &body, exact);
        assert_eq!((body.mesh.points.len(), body.mesh.triangles.len()), (8, 12));
        assert!(body.mesh.points.contains(&place.point(Vec3::new(x / 2.0, -y / 2.0, z / 2.0))));
    }
    for size in [Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 1.0, -2.0), Vec3::new(f64::NAN, 1.0, 1.0)] {
        assert!(cuboid(&mut Shapes::default(), &Frame::WORLD, size).is_err());
    }
}

#[test]
fn cylinders_and_cones() {
    let mut random = Random(22);
    for round in 0..24 {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let (a, height) = (10f64.powf(random.between(-1.3, 2.3)), 10f64.powf(random.between(-1.0, 2.0)));
        let b = [a, 0.0, a * random.between(0.1, 3.0)][round % 3];
        let end = |h: f64, radius: f64| End { centre: place.point(Vec3::Z * h), radius };
        let body = cone(&mut shapes, end(0.0, a), end(height, b)).unwrap();
        let square = a * a + a * b + b * b;
        let area = PI * (a * a + b * b + (a + b) * (a - b).hypot(height));
        let centre = place.point(Vec3::Z * height * ((a * a + 2.0 * a * b + 3.0 * b * b) / (4.0 * square)));
        let (faces, radius) = if b == 0.0 { (2, a) } else { (3, a.min(b)) };
        check(&shapes, &body, Exact { volume: PI * height * square / 3.0, area, centre, faces, radius });
        // From the other end it is the same body.
        let other = cone(&mut shapes, end(height, b), end(0.0, a)).unwrap();
        let common = body::intersect(&shapes, &body, &other).unwrap();
        // Not to the last digit: on a cone the facets still depend on the direction of its frame.
        near(volume(&common), volume(&body), if a == b { 1e-6 * area } else { 0.001 * area });
        // And a cylinder is the one that an extrusion makes.
        if a == b {
            let border = [circle(v(0.0, 0.0), a)];
            let pushed = push(&mut shapes, place, &border, 0.0, height).unwrap();
            assert_eq!(pushed.mesh.points.len(), body.mesh.points.len());
            for p in &pushed.mesh.points {
                assert!(body.mesh.points.iter().any(|q| (*q - *p).length() < 1e-11), "{p:?}");
            }
        }
    }
    let end = |h: f64, radius: f64| End { centre: Vec3::Z * h, radius };
    for (a, b) in [
        (end(0.0, 1.0), end(0.0, 1.0)),
        (end(0.0, 0.0), end(1.0, 0.0)),
        (end(0.0, -1.0), end(1.0, 1.0)),
        (end(0.0, 1.0), end(f64::NAN, 1.0)),
    ] {
        assert!(cone(&mut Shapes::default(), a, b).is_err(), "{a:?} {b:?}");
    }
}

#[test]
fn balls_and_rings() {
    let mut random = Random(23);
    for _ in 0..12 {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let r = 10f64.powf(random.between(-1.3, 1.6));
        let ball = sphere(&mut shapes, place.origin, r).unwrap();
        let (volume, area) = (4.0 / 3.0 * PI * r.powi(3), 4.0 * PI * r * r);
        let measure = check(&shapes, &ball, Exact { volume, area, centre: place.origin, faces: 1, radius: r });
        for side in [measure.high - place.origin, place.origin - measure.low] {
            assert!([side.x, side.y, side.z].iter().all(|s| (*s - r).abs() < 0.002), "{side:?} {r}");
        }
        let major = r * random.between(1.05, 6.0);
        let axis = Axis { origin: place.origin, direction: place.z };
        let ring = torus(&mut shapes, &axis, major, r).unwrap();
        let (volume, area) = (2.0 * PI * PI * major * r * r, 4.0 * PI * PI * major * r);
        check(&shapes, &ring, Exact { volume, area, centre: place.origin, faces: 1, radius: r });
    }
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let mut shapes = Shapes::default();
    assert!(sphere(&mut shapes, Vec3::ZERO, 0.0).is_err() && sphere(&mut shapes, Vec3::ZERO, -2.0).is_err());
    assert!(torus(&mut shapes, &axis, 1.0, 1.0).is_err() && torus(&mut shapes, &axis, 5.0, 0.0).is_err());
}

/// Bodies made one after the other and put together: a box, minus a ball, plus a pin, minus a countersink.
#[test]
fn temporary_bodies_combine() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 10.0)).unwrap();
    let ball = sphere(&mut shapes, Vec3::new(10.0, 0.0, 5.0), 4.0).unwrap();
    let end = |x: f64, z: f64, radius: f64| End { centre: Vec3::new(x, 0.0, z), radius };
    let pin = cone(&mut shapes, end(-10.0, 0.0, 3.0), end(-10.0, 12.0, 3.0)).unwrap();
    let sink = cone(&mut shapes, end(0.0, 2.0, 0.0), end(0.0, 5.0, 3.0)).unwrap();
    let dented = body::cut(&shapes, &block, &[&ball, &sink]).unwrap();
    let whole = body::join(&shapes, &[&dented, &pin]).unwrap();
    let exact = 12000.0 - 2.0 / 3.0 * PI * 64.0 - PI * 9.0 + PI * 9.0 * 7.0;
    let measure = body::measure(&shapes, &whole).unwrap();
    near(measure.volume, exact, 1e-6 * exact);
    // The box, the pin's side and end, the dent, the countersink.
    assert_eq!(body::topology(&shapes, &whole).unwrap().faces.len(), 10);
}
