// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whole bodies rolled over by a ball, against the formula of Steiner.

use crate::full::lies_on_its_surfaces;
use crate::parts::{Part, circle, close, half, hole, line, outline, polygon, prism, rectangle, v};
use body::{Shapes, join};
use feature::{Rule, edges_by_rule, round_all};
use num::{Fault, Result, Vec3};
use std::f64::consts::PI;

fn ball(part: &mut Part, radius: f64) -> Result<Part> {
    let body = round_all(&mut part.shapes, &part.body, &part.topology, radius)?;
    let made = Part::new(part.shapes.clone(), body);
    lies_on_its_surfaces(&made);
    let left = edges_by_rule(&made.shapes, &made.topology, &Rule::Outer).expect("edges");
    assert!(left.is_empty(), "sharp edges are left: {left:?}");
    Ok(made)
}

/// Volume of what a ball reaches from a convex body with this volume, area and mean bend.
fn steiner(volume: f64, area: f64, bend: f64, r: f64) -> f64 {
    volume + area * r + bend * r * r + 4.0 / 3.0 * PI * r.powi(3)
}

/// The convex body with these corners and faces, each walked with the face on the left seen from outside.
pub fn solid(points: &[Vec3], faces: &[&[usize]]) -> Part {
    let mut shapes = Shapes::default();
    let mut mesh = body::Mesh { points: points.to_vec(), ..body::Mesh::default() };
    for face in faces {
        let [a, b, c] = [0, 1, 2].map(|i| points[face[i]]);
        let normal = (b - a).cross(c - a).unit().expect("a face");
        let frame = geom::Frame::around(a, normal).expect("a frame");
        let number = shapes.number(geom::Surface::Plane { frame });
        for i in 1..face.len() - 1 {
            mesh.triangles.push([face[0] as u32, face[i] as u32, face[i + 1] as u32]);
            mesh.surfaces.push(number);
        }
    }
    Part::new(shapes, body::Body { mesh, solid: true })
}

/// A pyramid over a square of 2a, with its height.
fn pyramid(a: f64, high: f64) -> Part {
    let points = [v(-a, -a, 0.0), v(a, -a, 0.0), v(a, a, 0.0), v(-a, a, 0.0), v(0.0, 0.0, high)];
    solid(&points, &[&[3, 2, 1, 0], &[0, 1, 4], &[1, 2, 4], &[2, 3, 4], &[3, 0, 4]])
}

#[test]
fn a_block() {
    let mut part = Part::prism(&[rectangle(30.0, 20.0)], 0.0, 12.0);
    let made = ball(&mut part, 2.0).expect("a round block");
    let (a, b, c) = (26.0, 16.0, 8.0);
    let volume = steiner(a * b * c, 2.0 * (a * b + b * c + c * a), PI * (a + b + c), 2.0);
    close(made.volume(), volume);
    assert_eq!(made.round_faces(), [6, 12, 8, 0]);
}

#[test]
fn a_pin_and_a_tube() {
    // The last ball is larger than the way of its middle around the axis
    for r in [1.0, 2.4, 3.0, 4.5] {
        let mut part = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, 12.0);
        let made = ball(&mut part, r).expect("a round pin");
        let (a, h) = (5.0 - r, 12.0 - 2.0 * r);
        close(made.volume(), steiner(PI * a * a * h, 2.0 * PI * a * (a + h), PI * h + PI * PI * a, r));
    }
    let mut tube = Part::prism(&[circle(0.0, 0.0, 12.0), hole(circle(0.0, 0.0, 6.0))], 0.0, 20.0);
    let made = ball(&mut tube, 2.0).expect("a round tube");
    // A rounded rectangle of 6 x 20 around the axis at 9
    close(made.volume(), 2.0 * PI * 9.0 * (120.0 - (4.0 - PI) * 4.0));
}

#[test]
fn a_pyramid_with_four_faces_at_its_tip() {
    let (a, high) = (10.0, 15.0);
    for r in [0.5, 2.0, 4.0] {
        let made = ball(&mut pyramid(a, high), r).expect("a round pyramid");
        // One ball touches all faces, so the smaller body is the old one, scaled
        let slope = high.hypot(a);
        let rho = a * high / (a + slope);
        let k = (rho - r) / rho;
        let volume = 4.0 * a * a * high / 3.0 * k.powi(3);
        let area = (4.0 * a * a + 4.0 * a * slope) * k * k;
        // At the foot the normals stand apart by the angle outside, at the sides by that between two neighbours
        let foot = PI - (high / a).atan();
        let side = (a * a / (slope * slope)).acos();
        let long = (2.0 * a * a + high * high).sqrt();
        let bend = 0.5 * (4.0 * 2.0 * a * foot + 4.0 * long * side) * k;
        close(made.volume(), steiner(volume, area, bend, r));
        assert_eq!(made.round_faces(), [5, 8, 5, 0]);
    }
}

#[test]
fn half_a_pin() {
    // Corners of three beside a round face
    let mut part = Part::prism(&[half(10.0)], 0.0, 15.0);
    let r = 2.0;
    let made = ball(&mut part, r).expect("a round half pin");
    // The smaller section: a half disc of 8 without the strip of 2 beside its flat side
    let (big, d) = (8.0f64, 2.0f64);
    let half_angle = (d / big).acos();
    let area = big * big * (half_angle - half_angle.sin() * half_angle.cos());
    let (bow, chord) = (2.0 * half_angle * big, 2.0 * big * half_angle.sin());
    let h = 11.0;
    let volume = area * h;
    let skin = 2.0 * area + (bow + chord) * h;
    // Rims: a right angle along both outlines; upright: a whole turn of the normal around each section
    let bend = 0.5 * PI * (bow + chord) + PI * h;
    close(made.volume(), steiner(volume, skin, bend, r));
}

#[test]
fn a_cone_with_its_tip() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| feature::End { centre: v(0.0, 0.0, z), radius };
    let body = feature::cone(&mut shapes, end(0.0, 8.0), end(16.0, 0.0)).expect("a cone");
    let mut part = Part::new(shapes, body);
    let r = 1.5;
    let made = ball(&mut part, r).expect("a round cone");
    let long = 8f64.hypot(16.0);
    let rho = 8.0 * 16.0 / (8.0 + long);
    let k = (rho - r) / rho;
    let volume = PI * 64.0 * 16.0 / 3.0 * k.powi(3);
    let area = PI * 8.0 * (8.0 + long) * k * k;
    // The rim, and the bend 1/(2R) over the wall: R = radius / cos of the slope, so it is π h
    let bend = (0.5 * 2.0 * PI * 8.0 * (PI - (16f64 / 8.0).atan()) + PI * 16.0) * k;
    close(made.volume(), steiner(volume, area, bend, r));
}

#[test]
fn a_wedge_with_sharp_edges() {
    // 20 degrees at one edge
    let (x, y) = (30.0, 30.0 * 20f64.to_radians().tan());
    let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (x, 0.0), (x, y)])], 0.0, 25.0);
    let r = 1.2;
    let made = ball(&mut part, r).expect("a round wedge");
    let slope = x.hypot(y);
    let rho = x * y / (x + y + slope);
    let k = (rho - r) / rho;
    let (area, around, h) = (x * y / 2.0 * k * k, (x + y + slope) * k, 25.0 - 2.0 * r);
    close(made.volume(), steiner(area * h, 2.0 * area + around * h, 0.5 * PI * around + PI * h, r));
}

#[test]
fn a_wall_with_a_free_outline() {
    // An outline with a bow that is no circle on one side
    let spline = geom::Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: vec![v(30.0, 20.0, 0.0), v(20.0, 28.0, 0.0), v(10.0, 26.0, 0.0), v(0.0, 16.0, 0.0)],
        weights: Vec::new(),
    };
    let bow = geom::Segment { curve: geom::Curve::Spline(spline.into()), start: 0.0, end: 1.0 };
    let border = outline(vec![
        line(v(0.0, 0.0, 0.0), v(30.0, 0.0, 0.0)),
        line(v(30.0, 0.0, 0.0), v(30.0, 20.0, 0.0)),
        bow,
        line(v(0.0, 16.0, 0.0), v(0.0, 0.0, 0.0)),
    ]);
    let mut part = Part::prism(&[border], 0.0, 10.0);
    let made = ball(&mut part, 1.5).expect("a round wall");
    assert_eq!(made.topology.faces.len(), 6 + 12 + 8);
    assert!(made.volume() < part.volume());
}

#[test]
fn an_angle_with_an_inner_edge() {
    let border = polygon(&[(0.0, 0.0), (30.0, 0.0), (30.0, 8.0), (8.0, 8.0), (8.0, 25.0), (0.0, 25.0)]);
    let mut part = Part::prism(&[border], 0.0, 20.0);
    let made = ball(&mut part, 1.5).expect("a round angle");
    let inner = edges_by_rule(&made.shapes, &made.topology, &Rule::Inner).expect("edges");
    assert!(!inner.is_empty());
}

#[test]
fn a_pin_on_a_plate() {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 30.0)], 0.0, 6.0);
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, 6.0)], 3.0, 18.0);
    let body = join(&shapes, &[&plate, &pin]).expect("one body");
    let mut part = Part::new(shapes, body);
    let made = ball(&mut part, 2.0).expect("round");
    let taken = |r: f64| (1.0 - PI / 4.0) * r * r;
    let rim = 2.0 * PI * 6.0 * taken(2.0) - 2.0 * PI * 0.223_366_f64 * 2.0 * taken(2.0);
    let block = steiner(36.0 * 26.0 * 2.0, 2.0 * (36.0 * 26.0 + 2.0 * 62.0), PI * 64.0, 2.0);
    assert!((made.volume() - (block + PI * 36.0 * 12.0 - rim)).abs() < 1e-2, "{}", made.volume());
}

#[test]
fn no_room() {
    let fault = |mut part: Part, radius: f64| {
        let why = ball(&mut part, radius).err().expect("a refusal");
        assert!(why.fault != Fault::Broken, "{}", why.text);
        println!("{radius}: {}", why.text);
        why.fault
    };
    let block = || Part::prism(&[rectangle(30.0, 20.0)], 0.0, 12.0);
    assert_eq!(fault(block(), 6.5), Fault::Refused);
    assert_eq!(fault(block(), 50.0), Fault::Refused);
    for radius in [0.0, -1.0, f64::NAN] {
        assert_eq!(fault(block(), radius), Fault::Argument);
    }
    // A thin wall between two holes
    let holes =
        Part::prism(&[rectangle(40.0, 20.0), hole(circle(-5.5, 0.0, 5.0)), hole(circle(5.5, 0.0, 5.0))], 0.0, 12.0);
    assert_eq!(fault(holes, 1.0), Fault::Refused);
    let pin = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, 12.0);
    assert_eq!(fault(pin, 5.2), Fault::Refused);
    // A ball has no edges
    let mut shapes = Shapes::default();
    let body = feature::sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    assert_eq!(fault(Part::new(shapes, body), 1.0), Fault::Refused);
}

/// Bodies in all directions, small, large and far away: the volume goes with the third power.
#[test]
fn turned_tiny_and_far() {
    let block = |size: f64, at: Vec3| {
        let mut shapes = Shapes::default();
        let place = geom::Frame::around(at, v(1.0, -2.0, 0.7).unit().expect("a way")).expect("a frame");
        let body = crate::parts::placed(&mut shapes, place, &[half(10.0 * size)], 0.0, 15.0 * size);
        ball(&mut Part::new(shapes, body), 2.0 * size).expect("round").volume() / size.powi(3)
    };
    let own = block(1.0, Vec3::ZERO);
    for (size, at, near) in [(0.05, Vec3::ZERO, 1e-6), (30.0, Vec3::ZERO, 1e-9), (1.0, v(3000.0, -2000.0, 500.0), 1e-7)]
    {
        let got = block(size, at);
        assert!((got / own - 1.0).abs() < near, "{size}: {got} and {own}");
    }
}

/// A corner that two flat faces, a round one and a second round one share, with an oval rim.
#[test]
fn a_pin_cut_at_a_slant() {
    let mut shapes = Shapes::default();
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, 8.0)], 0.0, 30.0);
    let place = geom::Frame::around(v(0.0, 0.0, 18.0), v(0.5, 0.0, 1.0).unit().expect("a way")).expect("a frame");
    let block = crate::parts::placed(&mut shapes, place, &[rectangle(60.0, 60.0)], 0.0, 40.0);
    let body = body::cut(&shapes, &pin, &[&block]).expect("a cut pin");
    let mut part = Part::new(shapes, body);
    let made = ball(&mut part, 1.5).expect("a round pin");
    assert_eq!(made.topology.faces.len(), 5);
    // Steiner: the smaller body is a pin of 6.5 from 1.5 up to the moved plane, whose middle lies lower by r √1.25
    let (r, a) = (1.5, 6.5);
    let slope = 1.25f64.sqrt();
    let middle = 18.0 - r * slope - r;
    let volume = PI * a * a * middle;
    let area = PI * a * a * (1.0 + slope) + 2.0 * PI * a * middle;
    // At the upper rim the angle between the normals changes around it
    let count = 20_000;
    let step = 2.0 * PI / f64::from(count);
    let rim: f64 = (0..count)
        .map(|k| {
            let u = (f64::from(k) + 0.5) * step;
            let angle = (0.5 * u.cos() / slope).acos();
            (a * a + (0.5 * a * u.sin()).powi(2)).sqrt() * angle * step
        })
        .sum();
    let bend = 0.5 * (2.0 * PI * a * PI / 2.0 + rim) + PI * middle;
    close(made.volume(), steiner(volume, area, bend, r));
}
