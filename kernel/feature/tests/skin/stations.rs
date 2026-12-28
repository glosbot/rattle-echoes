// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts through many sections, as long things have them: outlines that change their kind on the way, an end in a point,
//! an outline that bends inwards, and a band that follows a bent way.

use crate::shapes::*;
use body::Shapes;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn ellipse(centre: Vec3, along_x: f64, along_y: f64) -> Border {
    let (major, minor, x) = if along_x > along_y { (along_x, along_y, Vec3::X) } else { (along_y, along_x, Vec3::Y) };
    let frame = Frame::new(centre, Vec3::Z, x).expect("a frame");
    border(vec![Segment { curve: Curve::Ellipse { frame, major, minor }, start: 0.0, end: TAU }])
}

/// A rectangle whose round corners are made of five lines each: 24 lines.
fn cut_corners(centre: Vec3, half_x: f64, half_y: f64, radius: f64) -> Border {
    let (x, y) = (half_x - radius, half_y - radius);
    let mut points = Vec::new();
    for (corner, middle) in [v(x, y), v(-x, y), v(-x, -y), v(x, -y)].into_iter().enumerate() {
        for k in 0..=5 {
            let (sin, cos) = (PI / 2.0 * (corner as f64 + k as f64 / 5.0)).sin_cos();
            points.push(centre + middle + v(radius * cos, radius * sin));
        }
    }
    polygon(&points)
}

#[test]
fn round_outlines_go_over_into_many_sided_ones() {
    let size = |z: f64| 1.5 + 2.5 * (PI * z / 40.0).sin();
    let outline = |z: f64, round: bool| {
        let (x, y, centre) = (size(z), 0.6 * size(z), v(0.0, 0.02 * z));
        if round { ellipse(centre, x, y) } else { cut_corners(centre, x, y, 0.25 * size(z)) }
    };
    let sections: Vec<_> = (0..14).map(|i| (at(2.0 * i as f64), vec![outline(2.0 * i as f64, i < 2)])).collect();
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &sections);
    // One face for each line, and two ends
    assert_eq!(shapes.surfaces.len(), 26);
    // The areas of both kinds grow with the square of the size; between the last round outline and the first other one
    // lies something between them
    let (round, cut) = (PI * 0.6, areas(&[outline(0.0, false)]).0 / size(0.0).powi(2));
    let mut exact = 0.0;
    for i in 0..2600 {
        let z = (i as f64 + 0.5) / 100.0;
        let kind = if z < 2.0 { round } else { cut + (round - cut) * ((4.0 - z) / 2.0).max(0.0) };
        exact += kind * size(z).powi(2) / 100.0;
    }
    near(volume(&body), exact, 0.002 * exact);
}

#[test]
fn half_an_ellipsoid_ends_in_a_point() {
    let (wide, long, deep) = (3.0, 5.0, 4.0);
    let mut sections: Vec<(Frame, Vec<Border>)> = Vec::new();
    for depth in [0.0, 0.3, 0.55, 0.75, 0.9, 0.97] {
        let scale = f64::sqrt(1.0 - depth * depth);
        sections.push((at(depth * deep), vec![ellipse(Vec3::ZERO, wide * scale, long * scale)]));
    }
    sections.push((at(deep), vec![]));
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &sections);
    assert_eq!(shapes.surfaces.len(), 2);
    let exact = 2.0 / 3.0 * PI * wide * long * deep;
    near(volume(&body), exact, 0.02 * exact);
    assert!(body.mesh.points.iter().all(|p| p.z <= deep + 1e-9));
}

#[test]
fn a_star_that_leans_and_shrinks_is_a_prismatoid() {
    let star = |size: f64, turn: f64, centre: Vec3| -> Vec<Vec3> {
        let corner = |i: usize| {
            let (sin, cos) = (turn + PI * i as f64 / 7.0).sin_cos();
            centre + v(cos, sin) * if i % 2 == 0 { size } else { 0.45 * size }
        };
        (0..14).map(corner).collect()
    };
    let (low, high) = (star(6.0, 0.0, Vec3::ZERO), star(3.5, 0.15, v(4.0, -2.0)));
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &[(at(0.0), vec![polygon(&low)]), (at(5.0), vec![polygon(&high)])]);
    // All corners move on lines, so Simpson's rule holds
    let area = |corners: &[Vec3]| -> f64 { (0..14).map(|i| corners[i].cross(corners[(i + 1) % 14]).z / 2.0).sum() };
    let middle: Vec<Vec3> = low.iter().zip(&high).map(|(a, b)| (*a + *b) / 2.0).collect();
    let exact = 5.0 / 6.0 * (area(&low) + 4.0 * area(&middle) + area(&high));
    near(volume(&body), exact, 0.0005 * exact);
    assert_eq!(shapes.surfaces.len(), 16);
}

/// The way of a screw, and its direction: 60 mm long.
fn screw(share: f64) -> (Vec3, Vec3) {
    let (radius, turn, length) = (10.0, 1.6 * PI, 60.0f64);
    let (sin, cos) = (turn * share).sin_cos();
    let rise = (length * length - (radius * turn) * (radius * turn)).sqrt();
    let way = Vec3::new(-radius * turn * sin, radius * turn * cos, rise) / length;
    (Vec3::new(radius * cos, radius * sin, rise * share), way)
}

/// Sections across the screw with their middle on it.
fn along_the_screw(count: usize, outline: impl Fn(f64) -> Border) -> Vec<(Frame, Vec<Border>)> {
    let place = |i: usize| {
        let share = i as f64 / (count - 1) as f64;
        let (origin, way) = screw(share);
        let out = v(origin.x, origin.y) * (3.0 * share).cos() + Vec3::Z * (3.0 * share).sin() * 10.0;
        (Frame::new(origin, way, out).expect("a frame"), vec![outline(share)])
    };
    (0..count).map(place).collect()
}

/// The content of a body across a way is the area times the length, when the middle of the area lies on the way.
#[test]
fn a_band_along_a_screw_that_turns_around_itself() {
    let (wide, thick, corner) = (1.6, 0.5, 0.1);
    let band = |_: f64| rounded(v(-wide / 2.0, -thick / 2.0), v(wide / 2.0, thick / 2.0), corner);
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &along_the_screw(41, band));
    let exact = 60.0 * (wide * thick - (4.0 - PI) * corner * corner);
    near(volume(&body), exact, 0.003 * exact);
    // One side that goes around, and two ends
    assert_eq!(shapes.surfaces.len(), 3);
}

#[test]
fn a_strand_along_a_screw_grows_and_shrinks() {
    let size = |share: f64| 0.5 + 0.8 * share * (1.0 - share);
    let strand = |share: f64| closed_spline(&ellipse_points(size(share), 0.6 * size(share), 0.0, 20));
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &along_the_screw(41, strand));
    // The mean of size², by hand: 0.25 + 0.8/6 + 0.64/30
    let exact = 60.0 * PI * 0.6 * (0.25 + 0.8 / 6.0 + 0.64 / 30.0);
    near(volume(&body), exact, 0.003 * exact);
    let Surface::Spline(side) = &shapes.surfaces[0] else { panic!("no spline") };
    // It passes through its sections
    for (place, borders) in along_the_screw(41, strand).iter().step_by(8) {
        let Curve::Spline(curve) = &borders[0][0].1.curve else { panic!("no spline") };
        let curve: &Spline = curve;
        for i in 0..6 {
            let p = place.point(curve.point(curve.domain().1 * i as f64 / 6.0));
            assert!(side.nearest(p).distance.abs() < 1e-5);
        }
    }
}
