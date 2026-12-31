// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Neighbouring parts fit together: joined again they are the whole body, with its volume, its area and its faces.

use body::{Body, Shapes, Topology, measure, topology};
use feature::{
    Axis, End, Extrude, Knife, cone, cone_slice, cuboid, elliptical_cone, extrude, half_space, sphere, sphere_part,
    split, torus, torus_slice,
};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::f64::consts::{PI, TAU};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1e-3), "{a} is not {b}");
}

/// A slanted place away from the origin, turned around its own axis.
fn place(turned: f64) -> Frame {
    let base = Frame::new(Vec3::new(8.0, -3.0, 11.0), Vec3::new(1.0, 2.0, 3.0), Vec3::new(2.0, -1.0, 1.0));
    let base = base.expect("the axes are not parallel");
    let (sin, cos) = turned.sin_cos();
    Frame { x: base.x * cos + base.y * sin, y: base.y * cos - base.x * sin, ..base }
}

fn faces(shapes: &Shapes, body: &Body) -> Topology {
    topology(shapes, body).unwrap()
}

/// `make` builds the slice of an angle in a frame. The angles add up to a whole turn.
fn whole_again(angles: &[f64], make: impl Fn(&mut Shapes, &Frame, f64) -> Body) {
    let mut shapes = Shapes::default();
    let (mut from, mut parts) = (0.0, Vec::new());
    for angle in angles {
        parts.push(make(&mut shapes, &place(from), *angle));
        from += angle;
    }
    let whole = make(&mut shapes, &place(0.0), TAU);
    let parts: Vec<&Body> = parts.iter().collect();
    let joined = body::join(&shapes, &parts).unwrap();
    assert_eq!(body::pieces(&joined).unwrap().len(), 1);
    let (one, all) = (measure(&shapes, &joined).unwrap(), measure(&shapes, &whole).unwrap());
    near(one.volume, all.volume);
    near(one.area, all.area);
    near(parts.iter().map(|part| measure(&shapes, part).unwrap().volume).sum(), all.volume);
    let (one, all) = (faces(&shapes, &joined), faces(&shapes, &whole));
    assert_eq!((one.faces.len(), one.edges.len()), (all.faces.len(), all.edges.len()));
}

#[test]
fn slices_make_the_whole_again() {
    for angles in [vec![PI, PI], vec![PI / 2.0; 4], vec![1.0, 2.0, TAU - 3.0]] {
        whole_again(&angles, |shapes, at, angle| cone_slice(shapes, at, [9.0, 9.0], 7.0, angle).unwrap());
        whole_again(&angles, |shapes, at, angle| cone_slice(shapes, at, [9.0, 0.0], 7.0, angle).unwrap());
        whole_again(&angles, |shapes, at, angle| torus_slice(shapes, at, 12.0, 3.0, angle).unwrap());
        whole_again(&angles, |shapes, at, angle| sphere_part(shapes, at, 9.0, [-9.0, 9.0], angle).unwrap());
        whole_again(&angles, |shapes, at, angle| sphere_part(shapes, at, 9.0, [-2.0, 6.0], angle).unwrap());
    }
}

#[test]
fn a_whole_turn_is_the_whole_body() {
    let mut shapes = Shapes::default();
    let at = place(0.0);
    let up = |height: f64, radius: f64| End { centre: at.point(Vec3::Z * height), radius };
    let axis = Axis { origin: at.origin, direction: at.z };
    let pairs = [
        (cone_slice(&mut shapes, &at, [9.0, 4.0], 7.0, TAU), cone(&mut shapes, up(0.0, 9.0), up(7.0, 4.0))),
        (sphere_part(&mut shapes, &at, 9.0, [9.0, -9.0], TAU), sphere(&mut shapes, at.origin, 9.0)),
        (torus_slice(&mut shapes, &at, 12.0, 3.0, TAU), torus(&mut shapes, &axis, 12.0, 3.0)),
    ];
    for (part, whole) in pairs {
        let (part, whole) = (part.unwrap(), whole.unwrap());
        let (one, all) = (measure(&shapes, &part).unwrap(), measure(&shapes, &whole).unwrap());
        near(one.volume, all.volume);
        near(one.area, all.area);
        let (one, all) = (faces(&shapes, &part), faces(&shapes, &whole));
        assert_eq!((one.faces.len(), one.edges.len()), (all.faces.len(), all.edges.len()));
    }
}

/// Zones on top of each other are the ball again.
#[test]
fn zones_make_the_ball_again() {
    let mut shapes = Shapes::default();
    let at = place(0.0);
    let heights = [-9.0, -4.0, 0.0, 5.0, 9.0];
    let zones: Vec<Body> =
        heights.windows(2).map(|h| sphere_part(&mut shapes, &at, 9.0, [h[0], h[1]], TAU).unwrap()).collect();
    let ball = body::join(&shapes, &zones.iter().collect::<Vec<_>>()).unwrap();
    let size = measure(&shapes, &ball).unwrap();
    near(size.volume, 4.0 / 3.0 * PI * 729.0);
    near(size.area, 4.0 * PI * 81.0);
    assert_eq!(faces(&shapes, &ball).faces.len(), 1);
}

/// Cut and common part of a half space are the whole body, and the two that `split` makes.
#[test]
fn a_half_space_divides_without_loss() {
    let mut shapes = Shapes::default();
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let bodies = [
        cuboid(&mut shapes, &place(0.3), Vec3::new(30.0, 20.0, 12.0)).unwrap(),
        sphere(&mut shapes, Vec3::new(4.0, 1.0, 9.0), 10.0).unwrap(),
        torus(&mut shapes, &axis, 14.0, 5.0).unwrap(),
    ];
    for whole in &bodies {
        let size = measure(&shapes, whole).unwrap();
        let through = (size.low + size.high) / 2.0 + Vec3::new(1.0, 0.5, -0.7);
        let plane = Frame::around(through, Vec3::new(1.0, -2.0, 2.0)).unwrap();
        let below = half_space(&mut shapes, &plane, &[whole]).unwrap();
        let (kept, rest) =
            (body::intersect(&shapes, whole, &below).unwrap(), body::cut(&shapes, whole, &[&below]).unwrap());
        let [one, two] = [&kept, &rest].map(|part| measure(&shapes, part).unwrap().volume);
        near(one + two, size.volume);
        let mut parts: Vec<f64> = split(&mut shapes, whole, Knife::Plane(&plane))
            .unwrap()
            .iter()
            .map(|part| measure(&shapes, part).unwrap().volume)
            .collect();
        parts.sort_by(f64::total_cmp);
        near(parts[0], one.min(two));
        near(parts[parts.len() - 1], one.max(two));
    }
}

/// One room for several bodies reaches all of them, and its upper face lies in the plane.
#[test]
fn a_half_space_reaches_all_bodies() {
    let mut shapes = Shapes::default();
    let one = sphere(&mut shapes, Vec3::new(-400.0, 0.0, 0.0), 3.0).unwrap();
    let two = sphere(&mut shapes, Vec3::new(900.0, 50.0, -20.0), 8.0).unwrap();
    let below = half_space(&mut shapes, &Frame::WORLD, &[&one, &two]).unwrap();
    let size = measure(&shapes, &below).unwrap();
    assert_eq!(size.high.z, 0.0);
    assert!(size.low.x < -404.0 && size.high.x > 909.0 && size.low.z < -29.0);
    for (ball, volume) in [(&one, 2.0 / 3.0 * PI * 27.0), (&two, 4.0 / 3.0 * PI * 512.0)] {
        near(measure(&shapes, &body::intersect(&shapes, ball, &below).unwrap()).unwrap().volume, volume);
    }
}

fn ellipse(major: f64, minor: f64) -> Vec<(u32, Segment)> {
    vec![(0, Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major, minor }, start: 0.0, end: TAU })]
}

/// The elliptical cylinder is the one that `extrude` makes, point for point.
#[test]
fn an_elliptical_cylinder_is_an_extruded_ellipse() {
    let mut shapes = Shapes::default();
    let up = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let one = elliptical_cone(&mut shapes, up(0.0, 15.0), up(10.0, 15.0), Vec3::X, 6.0).unwrap();
    let borders = [ellipse(15.0, 6.0)];
    let step = Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 10.0, taper: [0.0; 2], solid: true };
    let two = extrude(&mut shapes, &step).unwrap();
    assert_eq!(one.mesh.points.len(), two.mesh.points.len());
    for p in &one.mesh.points {
        assert!(two.mesh.points.iter().any(|q| (*q - *p).length() < 1e-11), "{p:?}");
    }
}

/// Every facet of the side stays within the distance for facets, also from many points at one end to few at the other,
/// and all points lie on the exact side.
#[test]
fn facets_of_an_elliptical_cone_stay_close() {
    let up = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    for (low, high, minor, height) in [
        (100.0, 0.01, 60.0, 50.0),
        (0.0, 80.0, 12.0, 100.0),
        (20.0, 12.0, 0.2, 25.0),
        (6.0, 7.0, 5.0, 3.0),
        (0.02, 0.0, 0.01, 0.05),
    ] {
        let mut shapes = Shapes::default();
        let body = elliptical_cone(&mut shapes, up(0.0, low), up(height, high), Vec3::Y, minor).unwrap();
        assert_eq!(body.mesh.check(), Ok(()));
        for (t, number) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
            let surface = &shapes.surfaces[*number as usize];
            if matches!(surface, Surface::Plane { .. }) {
                continue;
            }
            let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
            for p in [a, b, c] {
                assert!(surface.nearest(p).distance.abs() < 1e-9, "{p:?} from {low} to {high}");
            }
            for (i, j) in (0..5).flat_map(|i| (0..=4 - i).map(move |j| (f64::from(i) / 4.0, f64::from(j) / 4.0))) {
                let p = a * i + b * j + c * (1.0 - i - j);
                let off = surface.nearest(p).distance.abs();
                assert!(off < 0.002, "a facet lies {off} mm beside the cone from {low} to {high}");
            }
        }
    }
}

/// An elliptical cone standing on the elliptical cylinder of the same edge: one body, and no face between them.
#[test]
fn an_elliptical_cone_stands_on_its_cylinder() {
    let mut shapes = Shapes::default();
    let up = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let foot = elliptical_cone(&mut shapes, up(0.0, 15.0), up(10.0, 15.0), Vec3::X, 6.0).unwrap();
    let roof = elliptical_cone(&mut shapes, up(10.0, 15.0), up(30.0, 0.0), Vec3::X, 6.0).unwrap();
    let both = body::join(&shapes, &[&foot, &roof]).unwrap();
    near(measure(&shapes, &both).unwrap().volume, PI * 90.0 * (10.0 + 20.0 / 3.0));
    assert_eq!(faces(&shapes, &both).faces.len(), 3);
}
