// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies whose surfaces cross at a flat angle, where their facets go through each other many times.

use crate::grid::Maker;
use crate::shapes::v;
use body::exact::{self, Face, Shell};
use body::{Body, Edge, Shapes, Topology, cut, faces, intersect, join, measure, rough, topology};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::{PI, TAU};

fn ball(shapes: &mut Shapes, centre: Vec3, radius: f64) -> Body {
    let surface = Surface::Sphere { frame: Frame { origin: centre, ..Frame::WORLD }, radius };
    let face = Face { name: String::new(), color: None, surface, flipped: false, loops: Vec::new() };
    let shells = vec![Shell { closed: true, faces: vec![0] }];
    faces::body(shapes, &exact::Body { solid: true, shells, faces: vec![face], ..exact::Body::default() }).unwrap()
}

fn counts(found: &Topology) -> [usize; 3] {
    [found.faces.len(), found.edges.len(), found.corners.len()]
}

/// How far the points of an edge are from the place that `off` measures.
fn worst(edge: &Edge, off: impl Fn(Vec3) -> f64) -> f64 {
    let at = |i: usize| edge.curve.start + (edge.curve.end - edge.curve.start) * i as f64 / 1000.0;
    (0..=1000).map(|i| off(edge.curve.curve.point(at(i))).abs()).fold(0.0, f64::max)
}

#[test]
fn balls_almost_in_one_place() {
    let radius = 10.0f64;
    let mut wrong = Vec::new();
    for degrees in [0.1f64, 0.25, 0.5] {
        let apart = 2.0 * radius * (degrees.to_radians() / 2.0).sin();
        let way = v(0.3, -0.5, 0.8).unit().unwrap();
        let mut shapes = Shapes::default();
        let a = ball(&mut shapes, Vec3::ZERO, radius);
        let b = ball(&mut shapes, way * apart, radius);
        let round = TAU * (radius * radius - apart * apart / 4.0).sqrt();
        let common = PI * (4.0 * radius + apart) * (2.0 * radius - apart).powi(2) / 12.0;
        let both = 8.0 / 3.0 * PI * radius.powi(3) - common;
        for (name, body, wanted) in
            [("join", join(&shapes, &[&a, &b]), both), ("intersect", intersect(&shapes, &a, &b), common)]
        {
            let body = body.unwrap();
            let found = topology(&shapes, &body).unwrap();
            let counts = counts(&found);
            let beside = worst(&found.edges[0], |p| (p - way * (apart / 2.0)).dot(way));
            let (length, volume) = (found.edges[0].length - round, measure(&shapes, &body).unwrap().volume - wanted);
            if counts != [2, 1, 0] || beside > 1e-5 || length.abs() > 1e-5 || volume.abs() > 1e-4 {
                wrong.push(format!("{name} at {degrees} degrees: {counts:?}, off by {beside} {length} {volume}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn rods_almost_in_one_place() {
    // Their sides cross in two lines that end in the flat ends of both
    let radius = 25.0f64;
    let mut wrong = Vec::new();
    for degrees in [0.1f64, 0.3, 0.5] {
        let apart = 2.0 * radius * (degrees.to_radians() / 2.0).sin();
        let mut make = Maker::new(Frame::WORLD, radius, 0.0);
        let a = make.rod(180, 0.1, 0.0, 12.0);
        make.frame.origin = Vec3::X * apart;
        let b = make.rod(171, 0.4, 0.0, 12.0);
        for (name, body) in [("join", join(&make.shapes, &[&a, &b])), ("intersect", intersect(&make.shapes, &a, &b))] {
            let found = topology(&make.shapes, &body.unwrap()).unwrap();
            let at = (radius * radius - apart * apart / 4.0).sqrt();
            let off = |corner: &Vec3| (corner.x - apart / 2.0).abs().max((corner.y.abs() - at).abs());
            let off = found.corners.iter().map(off).fold(0.0, f64::max);
            if counts(&found) != [4, 6, 4] || off > 1e-6 {
                wrong.push(format!("{name} at {degrees} degrees: {:?}, a corner off by {off}", counts(&found)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_ball_closes_the_end_of_a_rod() {
    // The two surfaces touch all along the end of the rod and cross nowhere
    let mut wrong = Vec::new();
    for (radius, sides) in [(0.3f64, 24), (1.0, 48), (1.0, 45), (12.0, 171)] {
        for way in [Vec3::X, Vec3::Z, v(0.3, -0.5, 0.8)] {
            let long = 2.0 * radius;
            let mut make = Maker::new(Frame::around(Vec3::ZERO, way).unwrap(), radius, 0.0);
            let rod = make.rod(sides, 0.1, 0.0, long);
            let end = make.frame.point(Vec3::Z * long);
            let ball = ball(&mut make.shapes, end, radius);
            let both = join(&make.shapes, &[&rod, &ball]).unwrap();
            let found = topology(&make.shapes, &both).unwrap();
            let off = |body: &Body, long: f64| {
                measure(&make.shapes, body).unwrap().volume / (PI * radius * radius * long) - 1.0
            };
            // Of a rod with few sides nobody can measure the volume so well: 7e-8 with 24
            let (volume, alone) = (off(&both, long + 2.0 / 3.0 * radius), off(&rod, long));
            let is_told = rough(&make.shapes, &[&rod, &ball], &both).is_some();
            if counts(&found) != [3, 2, 0] || volume.abs() > 1e-9 + alone.abs() || is_told {
                wrong.push(format!(
                    "{radius} mm, {sides} sides, along {way:?}: {:?}, volume {volume:e}",
                    counts(&found)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_shallow_cut() {
    // What is left of a ball inside of a hollow, whose wall looks the same way as the ball
    let mut shapes = Shapes::default();
    let [a, hollow, block] = [(0.0, 10.0), (0.05, 10.0), (0.0, 14.0)].map(|(z, r)| ball(&mut shapes, Vec3::Z * z, r));
    let shell = cut(&shapes, &block, &[&hollow]).unwrap();
    let left = cut(&shapes, &a, &[&shell]).unwrap();
    let found = topology(&shapes, &left).unwrap();
    assert_eq!(counts(&found), [2, 1, 0]);
}

#[test]
fn a_dent_in_a_rod() {
    // The ball is in the axis of the rod and stands out of it by 0.0004 mm only, less than the facets are fine: a band
    // between two circles
    let (radius, half) = (10.0f64, 0.0873f64);
    let mut make = Maker::new(Frame::WORLD, radius, 0.0);
    let rod = make.rod(180, 0.1, -4.0, 5.0);
    let bead = ball(&mut make.shapes, Vec3::ZERO, radius.hypot(half));
    let found = topology(&make.shapes, &join(&make.shapes, &[&rod, &bead]).unwrap()).unwrap();
    // The flat ends of the rod have the ball around their middle, too
    assert_eq!(counts(&found), [7, 6, 0]);
    let circles = found.edges.iter().filter(|edge| worst(edge, |p| p.z.abs() - half) < 1e-6).count();
    assert_eq!(circles, 2);
}

/// The heights of the edges of a body around the z axis, from the lowest on.
fn heights(found: &Topology) -> Vec<f64> {
    let mut heights: Vec<f64> = found.edges.iter().map(|edge| edge.curve.curve.point(edge.curve.start).z).collect();
    heights.sort_by(f64::total_cmp);
    heights
}

#[test]
fn skins_that_are_one_have_no_wall_between_them() {
    // Two rods in one line that go into each other; one is so little thicker that points so close are one point
    let mut make = Maker::new(Frame::WORLD, 10.0, 0.0);
    let thin = make.rod(180, 0.1, 0.0, 5.0);
    make.radius += 1.5e-6;
    let thick = make.rod(171, 0.4, 3.0, 9.0);
    let both = join(&make.shapes, &[&thin, &thick]).unwrap();
    let common = intersect(&make.shapes, &thin, &thick).unwrap();
    for (body, wanted, at) in [(both, [4, 3, 0], &[0.0, 3.0, 9.0][..]), (common, [3, 2, 0], &[3.0, 5.0])] {
        let found = topology(&make.shapes, &body).unwrap();
        assert_eq!(counts(&found), wanted);
        assert!(heights(&found).iter().zip(at).all(|(z, at)| (z - at).abs() < 1e-9), "{:?}", heights(&found));
        assert_eq!(rough(&make.shapes, &[&thin, &thick], &body), None);
    }
}

#[test]
fn a_small_step_stays() {
    // One rod is 0.003 mm thicker: less than the facets are fine
    let mut make = Maker::new(Frame::WORLD, 10.0, 0.0);
    let thin = make.rod(180, 0.1, 0.0, 5.0);
    make.radius += 0.003;
    let thick = make.rod(171, 0.4, 3.0, 9.0);
    let found = topology(&make.shapes, &join(&make.shapes, &[&thin, &thick]).unwrap()).unwrap();
    assert_eq!(counts(&found), [5, 4, 0]);
    let around = |radius: f64| found.edges.iter().filter(|edge| (edge.length - TAU * radius).abs() < 1e-6).count();
    assert_eq!([around(10.0), around(10.003)], [2, 2]);
}

#[test]
fn a_small_step_stays_beside_a_flat_crossing() {
    // Two rods side by side in almost one place, one so much longer. At the lower end the wall of the step becomes narrower
    // than the facets are fine and ends where the sides of both cross
    let (radius, apart) = (10.0f64, 0.05);
    let mut make = Maker::new(Frame::WORLD, radius, 0.0);
    let long = make.rod(180, 0.1, 0.0, 6.003);
    make.frame.origin = Vec3::X * apart;
    let short = make.rod(171, 0.4, 0.0, 6.0);
    let body = join(&make.shapes, &[&long, &short]).unwrap();
    let found = topology(&make.shapes, &body).unwrap();
    assert_eq!(counts(&found), [5, 7, 4]);
    let y = (radius * radius - apart * apart / 4.0).sqrt();
    let off = |p: &Vec3| (p.x - apart / 2.0).abs().max((p.y.abs() - y).abs()).max(p.z.min((p.z - 6.0).abs()));
    assert!(found.corners.iter().all(|corner| off(corner) < 1e-9), "{:?}", found.corners);
    assert_eq!(rough(&make.shapes, &[&long, &short], &body), None);
}

#[test]
fn a_small_gap_and_a_thin_skin_stay() {
    // Two balls that cross at a flat angle, and 0.003 mm around them a hollow, or the outside of what they are cut from
    let (radius, apart) = (3.0f64, 0.003);
    let mut shapes = Shapes::default();
    let a = ball(&mut shapes, Vec3::ZERO, radius);
    let b = ball(&mut shapes, Vec3::Z * apart, radius);
    let middle = Vec3::Z * (apart / 2.0);
    let close = ball(&mut shapes, middle, radius + apart / 2.0 + 0.003);
    let block = ball(&mut shapes, middle, 4.0);
    let around = cut(&shapes, &block, &[&close]).unwrap();
    let size = |radius: f64| 4.0 / 3.0 * PI * radius.powi(3);
    let common = PI * (4.0 * radius + apart) * (2.0 * radius - apart).powi(2) / 12.0;
    let both = 2.0 * size(radius) - common;
    let hollow = size(radius + apart / 2.0 + 0.003);
    let gap = join(&shapes, &[&a, &b, &around]).unwrap();
    let skin = cut(&shapes, &close, &[&a, &b]).unwrap();
    for (body, wanted, volume) in [(gap, [4, 1, 0], size(4.0) - hollow + both), (skin, [3, 1, 0], hollow - both)] {
        assert_eq!(counts(&topology(&shapes, &body).unwrap()), wanted);
        let off = measure(&shapes, &body).unwrap().volume - volume;
        assert!(off.abs() < 1e-5, "{off}");
    }
}

/// Two rods of one size through each other, whose sides touch in two points, and the angle between them less than a right
/// one by `degrees`.
fn crossed_rods(radius: f64, degrees: f64) -> (Shapes, [Body; 2]) {
    let mut make = Maker::new(Frame::WORLD, radius, 0.0);
    let one = make.rod(180, 0.1, -12.0, 12.0);
    let (sin, cos) = degrees.to_radians().sin_cos();
    make.frame = Frame::new(Vec3::ZERO, v(cos, 0.0, -sin), v(sin, 0.0, cos)).unwrap();
    let two = make.rod(171, 0.4, -13.0, 11.0);
    (make.shapes, [one, two])
}

#[test]
fn two_rods_of_one_size_become_one_body() {
    for degrees in [0.0f64, 0.1, 1.0, 3.0] {
        let (shapes, [one, two]) = crossed_rods(10.0, degrees);
        let whole = join(&shapes, &[&one, &two]).unwrap();
        // Four ends, and of each side the two parts beside the other rod
        assert_eq!(counts(&topology(&shapes, &whole).unwrap()), [8, 8, 2], "at {degrees} degrees");
        assert_eq!(rough(&shapes, &[&one, &two], &whole), None);
        let size = |body: &Body| measure(&shapes, body).unwrap().volume;
        let common = 16.0 / 3.0 * 1000.0 / degrees.to_radians().cos();
        let off = size(&whole) - (size(&one) + size(&two) - common);
        assert!(off.abs() < 1e-2, "{off} at {degrees} degrees");
    }
}

#[test]
fn says_where_only_facets_know_a_border() {
    // The borders of what they have in common cross in the two points where the sides touch
    let (shapes, [one, two]) = crossed_rods(10.0, 0.1);
    let common = intersect(&shapes, &one, &two).unwrap();
    let place = rough(&shapes, &[&one, &two], &common).expect("a place");
    assert!(place.x.hypot(place.z) < 1.0 && 10.0 - place.y.abs() < 0.1, "{place:?}");
    // A body with a border from the facets is closed all the same
    assert!(measure(&shapes, &common).is_ok() && topology(&shapes, &common).is_ok());
}

#[test]
fn two_rods_of_one_size_have_an_exact_part_in_common() {
    let radius = 10.0f64;
    let mut make = Maker::new(Frame::WORLD, radius, 0.0);
    let one = make.rod(180, 0.1, -12.0, 12.0);
    make.frame = Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X).unwrap();
    let two = make.rod(171, 0.4, -13.0, 11.0);
    let common = intersect(&make.shapes, &one, &two).unwrap();
    assert_eq!(counts(&topology(&make.shapes, &common).unwrap()), [4, 4, 2]);
    assert_eq!(rough(&make.shapes, &[&one, &two], &common), None);
    // `measure` promises a millionth part
    let off = measure(&make.shapes, &common).unwrap().volume / (16.0 / 3.0 * radius.powi(3)) - 1.0;
    assert!(off.abs() < 1e-6, "{off}");
}
