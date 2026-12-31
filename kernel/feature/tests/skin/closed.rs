// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closed lofts along rails and centre lines. A round outline that stands across a closed line and keeps its middle on
//! it holds its area times the length of the line (Pappus in a plane, and also outside of one for a disc).

use crate::shapes::*;
use body::{Body, Shapes, measure};
use feature::{Loft, Section, loft};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type Place = (Frame, Vec<Border>);

fn closed(shapes: &mut Shapes, places: &[Place], rails: &[Vec<Segment>], centre: Option<&[Segment]>) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft(shapes, &Loft { sections: &sections, rails, centre_line: centre, closed: true, solid: true })
}

fn holds(places: &[Place], rails: &[Vec<Segment>], centre: Option<&[Segment]>, exact: f64) {
    let mut shapes = Shapes::default();
    let body = closed(&mut shapes, places, rails, centre).expect("a closed loft");
    sound(&shapes, &body);
    let found = measure(&shapes, &body).expect("a size").volume;
    assert!((found - exact).abs() < 2e-5 * exact, "{found} instead of {exact}");
}

/// The plane across a ring around the z axis: x points outwards.
fn around(radius: f64, angle: f64) -> Frame {
    let out = v(angle.cos(), angle.sin());
    Frame::new(out * radius, out.cross(Vec3::Z), out).expect("a frame")
}

fn arc(centre: Vec3, axis: Vec3, from: Vec3, angle: f64) -> Segment {
    let frame = Frame::new(centre, axis, from - centre).expect("a frame");
    Segment { curve: Curve::Circle { frame, radius: (from - centre).length() }, start: 0.0, end: angle }
}

const R: f64 = 10.0;

fn discs(count: usize, borders: &[Border]) -> Vec<Place> {
    (0..count).map(|i| (around(R, i as f64 / count as f64 * TAU), borders.to_vec())).collect()
}

#[test]
fn rails_make_a_ring_of_four_discs() {
    let ring = |out: f64, z: f64| vec![arc(Vec3::Z * z, Vec3::Z, Vec3::new(out, 0.0, z), TAU)];
    let rails = [ring(R + 3.0, 0.0), ring(R, 3.0), ring(R - 3.0, 0.0), ring(R, -3.0)];
    let disc = circle(Vec3::ZERO, 3.0);
    holds(&discs(4, &[disc.clone()]), &rails, None, TAU * R * PI * 9.0);
    // With a hole, which has no rails and follows the outside
    let hollow = [disc, reversed(&circle(Vec3::ZERO, 1.0))];
    holds(&discs(4, &hollow), &rails, None, TAU * R * PI * 8.0);
}

#[test]
fn a_closed_centre_line_in_a_plane() {
    let line = [arc(Vec3::ZERO, Vec3::Z, Vec3::X * R, TAU)];
    holds(&discs(3, &[circle(Vec3::ZERO, 3.0)]), &[], Some(&line), TAU * R * PI * 9.0);
    holds(&discs(4, &[square(2.0)]), &[], Some(&line), TAU * R * 16.0);
    let hollow = [square(2.0), reversed(&circle(Vec3::ZERO, 1.0))];
    holds(&discs(5, &hollow), &[], Some(&line), TAU * R * (16.0 - PI));
}

#[test]
fn a_closed_centre_line_through_points() {
    // An outline that keeps its middle on the line keeps its content, whatever the line is
    let way = |angle: f64| v(angle.cos(), angle.sin()) * (40.0 + 6.0 * (3.0 * angle).cos());
    let line = closed_spline(&(0..24).map(|i| way(f64::from(i) / 24.0 * TAU)).collect::<Vec<_>>())[0].1.clone();
    let place = |i: usize| {
        let angle = i as f64 / 6.0 * TAU;
        let out = v(angle.cos(), angle.sin());
        (Frame::new(way(angle), out.cross(Vec3::Z), out).expect("a frame"), vec![square(6.0)])
    };
    let places: Vec<Place> = (0..6).map(place).collect();
    let (start, end) = (line.start, line.end);
    let count = 20000;
    let at = |i: usize| line.curve.point(start + (end - start) * i as f64 / count as f64);
    let long: f64 = (0..count).map(|i| (at(i + 1) - at(i)).length()).sum();
    holds(&places, &[], Some(&[line.clone()]), 144.0 * long);
}

/// Four halves of circles on the sides of a cube, like the seam of a tennis ball. It leaves every plane.
#[test]
fn a_closed_centre_line_in_space() {
    let line = [
        arc(Vec3::Z * R, Vec3::Z, Vec3::new(R, 0.0, R), PI),
        arc(-Vec3::X * R, Vec3::X, Vec3::new(-R, 0.0, R), PI),
        arc(-Vec3::Z * R, -Vec3::Z, Vec3::new(-R, 0.0, -R), PI),
        arc(Vec3::X * R, -Vec3::X, Vec3::new(R, 0.0, -R), PI),
    ];
    for i in 0..4 {
        let (one, two) = (&line[i], &line[(i + 1) % 4]);
        assert!((one.end_point() - two.start_point()).length() < 1e-9, "arc {i} does not meet the next one");
    }
    let disc = |one: &Segment| {
        let (from, near) = (one.start_point(), one.curve.point(one.start + (one.end - one.start) * 1e-6));
        let way = (near - from).unit().expect("a way");
        (Frame::around(from, way).expect("a frame"), vec![circle(Vec3::ZERO, 2.0)])
    };
    let places: Vec<Place> = line.iter().map(disc).collect();
    holds(&places, &[], Some(&line), 4.0 * PI * 4.0 * PI * R);
}

#[test]
fn a_closed_loft_asks_for_closed_guides() {
    let open = [arc(Vec3::ZERO, Vec3::Z, Vec3::X * R, 3.0 * FRAC_PI_2)];
    let disc = discs(3, &[circle(Vec3::ZERO, 3.0)]);
    let error = closed(&mut Shapes::default(), &disc, &[], Some(&open)).unwrap_err().to_string();
    assert!(error.contains("centre line"), "{error}");
    let rail = vec![arc(Vec3::ZERO, Vec3::Z, Vec3::X * (R + 3.0), 3.0 * FRAC_PI_2)];
    let error = closed(&mut Shapes::default(), &disc, &[rail], None).unwrap_err().to_string();
    assert!(error.contains("rail 1"), "{error}");
}

/// The skin along an arc and a line behind it, or two arcs that bend to different sides, is that of the pieces.
#[test]
fn where_the_centre_line_changes_its_bend() {
    let bent = arc(Vec3::X * R, Vec3::Y, Vec3::ZERO, FRAC_PI_2);
    let there = bent.end_point();
    let straight = line(there, there + Vec3::X * 7.0);
    let back = arc(there + Vec3::Z * R, -Vec3::Y, there, FRAC_PI_2);
    for (second, long) in [(straight, 7.0), (back, R * FRAC_PI_2)] {
        let end = second.end_point();
        let near = second.curve.point(second.end - 1e-6 * (second.end - second.start));
        let place = Frame::new(end, (end - near).unit().expect("a way"), Vec3::Y).expect("a frame");
        let first = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::Y).expect("a frame");
        let borders = [square(2.0)];
        let sections = [first, place].map(|place| Section { place, borders: &borders });
        let line = [bent.clone(), second];
        let step = Loft { sections: &sections, rails: &[], centre_line: Some(&line), closed: false, solid: true };
        let mut shapes = Shapes::default();
        let body = loft(&mut shapes, &step).expect("a loft");
        sound(&shapes, &body);
        let exact = 16.0 * (R * FRAC_PI_2 + long);
        let found = measure(&shapes, &body).expect("a size").volume;
        // The skin is within 0.00001 mm of the exact one
        assert!((found - exact).abs() < 1e-5 * 16.0 * (long + 16.0), "{found} instead of {exact}");
    }
}

/// Squares across a ring, each turned a little more than the one before.
fn turning(count: usize, half: f64, whole: f64) -> Vec<Place> {
    let place = |i: usize| {
        let part = i as f64 / count as f64;
        let flat = around(17.0, part * TAU);
        let (sin, cos) = (part * whole).sin_cos();
        let frame = Frame::new(flat.origin, flat.z, flat.x * cos + flat.y * sin).expect("a frame");
        (frame, vec![square(half)])
    };
    (0..count).map(place).collect()
}

/// The area across the skin between two sections, in the mean. In the plane that the line carries, a corner runs from
/// one section to the next on a curve of degree 3, whose ways at both ends are half the chord over the two neighbours.
fn mean_area(half: f64, step: f64) -> f64 {
    let square = |t: f64| {
        let (sin, cos) = step.sin_cos();
        let (from, to) = ((1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t), t * t * (3.0 - 2.0 * t));
        let (leave, enter) = (t * (1.0 - t) * (1.0 - t), -t * t * (1.0 - t));
        let x = from + to * cos - enter * sin * sin;
        let y = to * sin + leave * sin + enter * sin * cos;
        4.0 * half * half * (x * x + y * y)
    };
    let count = 1000;
    (0..count).map(|k| square((f64::from(k) + 0.5) / f64::from(count))).sum::<f64>() / f64::from(count)
}

/// An outline that turns evenly on its way around and comes back on another corner of itself. Its middle runs along the
/// line, so it holds its mean area times the length of the line.
#[test]
fn a_twisted_ring_along_its_centre_line() {
    let line = [arc(Vec3::ZERO, Vec3::Z, Vec3::X * 17.0, TAU)];
    for (count, whole) in [(8, PI), (6, -FRAC_PI_2)] {
        let places = turning(count, 4.0, whole);
        let mut shapes = Shapes::default();
        let body =
            closed(&mut shapes, &places, &[], Some(&line)).unwrap_or_else(|why| panic!("{count} {whole}: {why}"));
        sound(&shapes, &body);
        assert!(body::crosses_itself(&shapes, &body).expect("an answer").is_empty());
        let found = measure(&shapes, &body).expect("a size").volume;
        let exact = TAU * 17.0 * mean_area(4.0, whole / count as f64);
        assert!((found - exact).abs() < 1e-5 * exact, "{count} {whole}: {found} instead of {exact}");
    }
}
