// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the designs of the examples have found.

use crate::parts::{Part, arc, circle, close, line, v};
use crate::{area, face, hollow, try_offset};
use body::Shapes;
use feature::{Loft, PathCorners, Pipe, PipeSection, Section, loft, pipe, thicken};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use std::f64::consts::PI;
use std::time::Instant;

/// Half a round bottom edge with the radius `r` around a cylinder with the radius `big` takes this away.
fn lost(big: f64, r: f64) -> f64 {
    // The square corner less a quarter of a circle, turned around the axis
    let whole = PI * (big * big - (big - r) * (big - r)) * r;
    whole - 2.0 * PI * ((big - r) * PI * r * r / 4.0 + r * r * r / 3.0)
}

#[test]
fn a_rounding_that_stays_beside_a_flat_floor() {
    for (r, high, round, wall) in [(10.0, 10.0, 2.0, 1.0), (26.0, 30.0, 1.5, 0.8), (20.0, 30.0, 4.0, 2.0)] {
        let mut can = Part::prism(&[circle(0.0, 0.0, r)], 0.0, high);
        let rim = can.edges(|p| p.z == 0.0);
        let can = can.round(rim, round);
        let top = face(&can, 0.0, 0.0, high);
        let made = hollow(&can, &[top], wall, 0.0);
        let solid = |r: f64, high: f64, round: f64| PI * r * r * high - lost(r, round);
        close(made.volume(), solid(r, high, round) - solid(r - wall, high - wall, round - wall));
        let made = hollow(&can, &[top], 0.0, 2.0);
        close(made.volume(), solid(r + 2.0, high + 2.0, round + 2.0) - solid(r, high, round));
    }
}

#[test]
fn a_spline_sheet_cut_across() {
    // The lining of a boat hull: this took 16 s, because every triangle was led back to the free surface
    let mut shapes = Shapes::default();
    let section = |s: f64| {
        let half = 38.0 * [0.76, 1.0, 0.9, 0.6][(s * 3.0).round() as usize];
        let points = [(half, 30.0), (0.78 * half, 9.6), (0.0, 0.0), (-0.78 * half, 9.6), (-half, 30.0)]
            .map(|(x, y)| v(x, y, 0.0));
        let curve = Spline::through(&points, None, None).unwrap();
        let (start, end) = curve.domain();
        vec![(0, Segment { curve: Curve::Spline(curve.into()), start, end })]
    };
    let across = |x: f64| Frame { origin: v(x, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let shares = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let outlines: Vec<_> = shares.iter().map(|s| [section(*s)]).collect();
    let sections: Vec<Section> =
        shares.iter().zip(&outlines).map(|(s, borders)| Section { place: across(s * 170.0), borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: false };
    let body = loft(&mut shapes, &step).expect("a hull");
    let hull = Part::new(shapes, body);
    let made = try_offset(&hull, &[0], 5.0).expect("a lining");
    let start = Instant::now();
    let mut shapes = made.shapes.clone();
    let parts = feature::split(&mut shapes, &made.body, feature::Knife::Plane(&across(85.0))).expect("two parts");
    println!("cut across: {:?}", start.elapsed());
    assert_eq!(parts.len(), 2);
    // Together both are the whole again, and each one ends in the plane
    let parts: Vec<Part> = parts.into_iter().map(|part| Part::new(shapes.clone(), part)).collect();
    close(parts.iter().map(area).sum(), area(&made));
    for part in &parts {
        let ends = part.body.mesh.points.iter().filter(|p| (p.x - 85.0).abs() < 1e-6).count();
        assert!(ends > 2, "{ends}");
        let sides = part.body.mesh.points.iter().map(|p| p.x - 85.0).filter(|x| x.abs() > 1e-6);
        let front = sides.clone().filter(|x| *x > 0.0).count();
        assert!(front == 0 || front == sides.count());
    }
}

#[test]
fn a_loft_through_arches() {
    // Its borders lie in the planes of the sections; there is no slant
    let arch = |wide: f64, high: f64| {
        let points = [(-0.5, 0.0), (-0.3, 0.8), (0.0, 1.0), (0.3, 0.8), (0.5, 0.0)];
        let points: Vec<Vec3> = points.iter().map(|(x, y)| v(x * wide, y * high, 0.0)).collect();
        let curve = Spline::through(&points, None, None).expect("an arch");
        let (start, end) = curve.domain();
        vec![(0, Segment { curve: Curve::Spline(curve.into()), start, end })]
    };
    let mut shapes = Shapes::default();
    let sizes = [(96.0, 14.0), (104.0, 20.0), (106.0, 24.0), (98.0, 18.0)];
    let borders = sizes.map(|(wide, high)| [arch(wide, high)]);
    let place = |i: usize| Frame { origin: v(0.0, 140.0 * i as f64 / 3.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let sections: Vec<Section> =
        borders.iter().enumerate().map(|(i, borders)| Section { place: place(i), borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: false };
    let body = loft(&mut shapes, &step).expect("a hood");
    let hood = Part::new(shapes, body);
    let all: Vec<u32> = (0..hood.topology.faces.len() as u32).collect();
    let size = |by: f64| area(&try_offset(&hood, &all, by).unwrap_or_else(|error| panic!("{by}: {error}")));
    // Steiner: the area is a square function of the distance, so any four values with the middle one belong together
    let whole = size(0.0);
    let odd = [3.0, 6.0].map(|by| (size(by) - size(-by)) / (2.0 * by));
    let even = [3.0, 6.0].map(|by| (size(by) + size(-by) - 2.0 * whole) / (2.0 * by * by));
    assert!((odd[0] - odd[1]).abs() < 1e-5 * odd[0].abs(), "{odd:?}");
    assert!((even[0] - even[1]).abs() < 1e-3 * even[0].abs(), "{even:?}");
}

#[test]
fn a_pipe_with_a_bend() {
    // Its thick sleeve took 37 s, and takes 4
    bent(6.0, [30.0, 40.0, 30.0], 6.0);
}

#[test]
#[ignore = "takes 30 s; before, the sleeve alone took 27 s, and the thick one did not end in 5 minutes"]
fn a_large_pipe_with_a_bend() {
    bent(24.0, [130.0, 100.0, 190.0], 22.0);
}

/// Guldin: everything goes around with the middle of the pipe.
fn bent(r: f64, [one, bend, two]: [f64; 3], by: f64) {
    let path = [
        line(v(0.0, 0.0, 0.0), v(one, 0.0, 0.0)),
        arc(one, bend, bend, -PI / 2.0, 0.0),
        line(v(one + bend, bend, 0.0), v(one + bend, bend + two, 0.0)),
    ];
    let long = one + two + bend * PI / 2.0;
    let mut shapes = Shapes::default();
    let (section, corners) = (PipeSection::Round, PathCorners::Cut);
    let step = Pipe { path: &path, section, size: 2.0 * r, wall: None, corners, part: 1.0 };
    let body = pipe(&mut shapes, &step).expect("a pipe");
    let rod = Part::new(shapes, body);
    let is_round = |face: &body::Face| !matches!(rod.shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    let sides: Vec<u32> = (0..).zip(&rod.topology.faces).filter(|(_, face)| is_round(face)).map(|(i, _)| i).collect();
    let start = Instant::now();
    let sleeve = try_offset(&rod, &sides, by).expect("a sleeve");
    println!("sleeve {r} by {by}: {:?}", start.elapsed());
    close(area(&sleeve), 2.0 * PI * (r + by) * long);
    let start = Instant::now();
    let mut shapes = sleeve.shapes.clone();
    let thick = thicken(&mut shapes, &sleeve.body, 2.0, false).expect("a thick sleeve");
    println!("2 mm thick: {:?}", start.elapsed());
    close(Part::new(shapes, thick).volume(), PI * ((r + by + 2.0).powi(2) - (r + by).powi(2)) * long);
}

#[test]
fn a_wavy_saucer() {
    // Six waves in a closed spline: the way across the flank was looked for in another wave, and the flank called gone
    let point = |i: u32| {
        let angle = PI * f64::from(i) / 12.0;
        let reach = 22.0 + 1.8 * (6.0 * angle).cos();
        v(reach * angle.cos(), reach * angle.sin(), 0.0)
    };
    let spline = Spline::through_closed(&(0..24).map(point).collect::<Vec<_>>()).unwrap();
    let (start, end) = spline.domain();
    let outline = Segment { curve: Curve::Spline(spline.into()), start, end };
    // Length, and the area by Green
    let steps = 200_000;
    let (mut long, mut size) = (0.0, 0.0);
    for i in 0..steps {
        let [p, way, _] = outline.curve.derivatives(start + (end - start) * (f64::from(i) + 0.5) / f64::from(steps));
        long += way.length() * (end - start) / f64::from(steps);
        size += (p.x * way.y - p.y * way.x) / 2.0 * (end - start) / f64::from(steps);
    }
    let low = Part::prism(&[vec![(0, outline)]], 0.0, 7.0);
    let top = (low.topology.faces.iter()).position(|face| {
        low.body.mesh.triangles[face.triangles[0] as usize].iter().all(|i| low.body.mesh.points[*i as usize].z > 6.9)
    });
    let saucer = hollow(&low, &[top.expect("a top") as u32], 0.0, 1.6);
    // Steiner in the plane: the offset outline holds the area A + L t + pi t²
    let wide = size + long * 1.6 + PI * 1.6 * 1.6;
    close(saucer.volume(), wide * 8.6 - size * 7.0);
}
