// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which faces a skin has, and that it is smooth where it is one.

use crate::shapes::*;
use body::{Shapes, cut, topology};
use feature::cuboid;
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::PI;

/// The largest angle between the normals on both sides of the kinks along u, and at the seam.
fn crease(surface: &SplineSurface, seam: bool) -> f64 {
    let mut places: Vec<f64> = surface.knots_u.clone();
    places.dedup();
    let mut worst = 0.0f64;
    for i in 0..places.len() {
        let (before, behind) = match (i, places.len() - 1) {
            (0, last) if seam => (places[last] - 1e-9, places[0] + 1e-9),
            (i, last) if i > 0 && i < last => (places[i] - 1e-9, places[i] + 1e-9),
            _ => continue,
        };
        for k in 0..=40 {
            let v = k as f64 / 40.0;
            if let (Some(a), Some(b)) = (surface.normal(before, v), surface.normal(behind, v)) {
                worst = worst.max(a.cross(b).length().atan2(a.dot(b)));
            }
        }
    }
    worst
}

fn splines(shapes: &Shapes) -> Vec<&SplineSurface> {
    let mut result: Vec<&SplineSurface> = Vec::new();
    for surface in &shapes.surfaces {
        if let Surface::Spline(spline) = surface {
            result.push(spline);
        }
    }
    result
}

#[test]
fn round_corners_go_over_into_the_sides_without_a_crease() {
    // Long sides become short and the other way round, and the corners grow
    let one = rounded(v(-10.0, -2.0), v(10.0, 2.0), 0.5);
    let two = rounded(v(-3.0, -8.0), v(3.0, 8.0), 2.9);
    let three = rounded(v(-6.0, -6.0), v(6.0, 6.0), 1.0);
    for sections in [
        vec![(at(0.0), vec![one.clone()]), (at(9.0), vec![two.clone()])],
        vec![(at(0.0), vec![one]), (at(9.0), vec![two]), (at(15.0), vec![three])],
    ] {
        let mut shapes = Shapes::default();
        solid(&mut shapes, &sections);
        let sides = splines(&shapes);
        assert_eq!((sides.len(), shapes.surfaces.len()), (1, 3));
        assert!(crease(sides[0], true) < 1e-5, "{}", crease(sides[0], true));
        // It passes through every section
        for (place, borders) in &sections {
            for (_, piece) in &borders[0] {
                for i in 0..=8 {
                    let t = piece.start + (piece.end - piece.start) * i as f64 / 8.0;
                    let off = sides[0].nearest(place.point(piece.curve.point(t))).distance;
                    assert!(off.abs() < 1.1e-5, "{off}");
                }
            }
        }
    }
}

#[test]
fn corners_stay_corners() {
    // A round corner between two sharp ones: four faces, no stored borders
    let shape = |size: f64| {
        let (a, b, c) = (v(0.0, 0.0), v(size, 0.0), v(size, size));
        vec![border(vec![line(a, b), line(b, c), arc(v(size, 0.0), size, PI / 2.0, PI)])]
    };
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &[(at(0.0), shape(4.0)), (at(5.0), shape(6.0))]);
    let area = |size: f64| size * size * PI / 4.0;
    let exact = 5.0 / 3.0 * (area(4.0) + area(6.0) + (area(4.0) * area(6.0)).sqrt());
    near(volume(&body), exact, 0.0005 * exact);
    assert_eq!((shapes.surfaces.len(), shapes.borders.len()), (5, 0));
}

#[test]
fn an_outline_with_one_corner_gives_two_faces_with_a_stored_border() {
    // A drop: from its tip along two lines around a circle
    let drop = |size: f64| {
        let (sin, cos) = (PI / 6.0).sin_cos();
        let foot = v(size * sin, size * cos);
        let tip = v(size / sin, 0.0);
        let round = arc(Vec3::ZERO, size, PI / 3.0, 2.0 * PI - PI / 3.0);
        vec![border(vec![line(tip, foot), round, line(v(foot.x, -foot.y), tip)])]
    };
    let mut shapes = Shapes::default();
    let sections = [(at(0.0), drop(2.0)), (at(3.0), drop(3.0)), (at(7.0), drop(2.0))];
    let body = solid(&mut shapes, &sections);
    assert_eq!((shapes.surfaces.len(), shapes.borders.len()), (4, 1));
    let border = &shapes.borders[0];
    for i in 0..=10 {
        let p = border.curve.curve.point(i as f64 / 10.0);
        for surface in border.surfaces {
            let Surface::Spline(side) = &shapes.surfaces[surface as usize] else { panic!("no spline") };
            assert!(side.nearest(p).distance.abs() < 1e-9);
        }
    }
    assert!(body.mesh.triangles.len() > 100);
}

#[test]
fn a_circle_goes_over_into_a_square() {
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &[(at(0.0), vec![circle(Vec3::ZERO, 5.0)]), (at(8.0), vec![square(5.0)])]);
    assert_eq!(shapes.surfaces.len(), 6);
    // The rim of the lower end is the circle, the upper one has the corners of the square
    for p in &body.mesh.points {
        if p.z == 0.0 {
            near(p.length(), 5.0, 1.1e-5);
        }
    }
    for corner in [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)] {
        let there = |p: &Vec3| (*p - Vec3::new(corner.0, corner.1, 8.0)).length() < 1e-9;
        assert_eq!(body.mesh.points.iter().filter(|p| there(p)).count(), 1);
    }
    // By Simpson's rule: in the middle lies the mean of the circle and the square at the same share of a quarter
    let middle = |i: usize| {
        let t = i as f64 / 1000.0;
        let (sin, cos) = (PI / 4.0 + PI / 2.0 * t).sin_cos();
        (v(5.0 * cos, 5.0 * sin) + v(5.0 - 10.0 * t, 5.0)) / 2.0
    };
    let quarter: f64 = (0..1000).map(|i| middle(i).cross(middle(i + 1)).z / 2.0).sum();
    let exact = 8.0 / 6.0 * (25.0 * PI + 16.0 * quarter + 100.0);
    near(volume(&body), exact, 0.0005 * exact);
}

#[test]
fn closed_splines_are_matched_without_twist() {
    // The curve of the second section begins a quarter turn later, but the bodies are the same
    let points = ellipse_points(4.0, 2.5, 0.0, 24);
    let later: Vec<Vec3> = (0..24).map(|i| points[(i + 6) % 24]).collect();
    let volume_with = |high: &[Vec3]| {
        let mut shapes = Shapes::default();
        let sections = [(at(0.0), vec![closed_spline(&points)]), (at(6.0), vec![closed_spline(high)])];
        let body = solid(&mut shapes, &sections);
        assert_eq!(shapes.surfaces.len(), 3);
        volume(&body)
    };
    let (one, two) = (volume_with(&points), volume_with(&later));
    near(one, two, 0.0005 * one);
    near(one, 60.0 * PI, 0.001 * 60.0 * PI);
}

#[test]
fn a_flat_side_stays_one_face_when_it_is_cut_flat() {
    // All sections but the first two and the last have their backs in one plane, to which the cut goes down. Narrow strips
    // lead over to the sides at flat angles, and the border of the back is bent
    let oval = |middle: Vec3, half: f64, high: f64| {
        let frame = Frame { origin: middle, x: Vec3::Y, y: -Vec3::X, ..Frame::WORLD };
        border(vec![Segment { curve: Curve::Ellipse { frame, major: high, minor: half }, start: 0.0, end: 2.0 * PI }])
    };
    let rounded = |middle: Vec3, half: f64, high: f64| {
        let corner = |i: usize| {
            let (quarter, step) = (i / 6, i % 6);
            let x = if quarter % 3 == 0 { half - 0.5 } else { 0.5 - half };
            let y = if quarter < 2 { high - 0.5 } else { 0.5 - high };
            let (sin, cos) = (PI / 2.0 * (quarter as f64 + step as f64 / 5.0)).sin_cos();
            middle + v(x, y) + v(cos, sin) * 0.5
        };
        polygon(&(0..24).map(corner).collect::<Vec<_>>())
    };
    let slices = [(0.15, 1.2), (0.3, 1.7), (0.45, 1.9), (0.6, 2.0), (0.75, 1.9), (0.9, 1.6)];
    let long = 24.0;
    for (sway, first) in [(0.0, 0.04), (0.0, 0.06), (0.6, 0.04)] {
        let middle = |share: f64, low: f64| v(sway * (PI * (2.0 * share - 1.0)).sin(), 0.3 - low);
        let mut sections = vec![
            (at(0.0), vec![oval(middle(0.0, 0.3), 0.24, 0.506)]),
            (at(first * long), vec![oval(middle(first, 0.0), 0.64, 1.078)]),
        ];
        sections.extend(slices.map(|(share, half)| (at(share * long), vec![rounded(middle(share, 0.0), half, 2.2)])));
        sections.push((at(long), vec![rounded(middle(1.0, 0.05), 1.12, 2.15)]));
        let mut shapes = Shapes::default();
        let body = solid(&mut shapes, &sections);
        let slab = Frame { origin: Vec3::new(0.0, 5.5, long / 2.0), ..Frame::WORLD };
        let slab = cuboid(&mut shapes, &slab, Vec3::new(8.0, 6.0, 0.74 * long)).unwrap();
        let body = cut(&shapes, &body, &[&slab]).unwrap();
        assert_eq!(body.mesh.check(), Ok(()));
        let is_flat = |t: &u32| {
            let corners = body.mesh.triangles[*t as usize].map(|corner| body.mesh.points[corner as usize]);
            corners.iter().all(|p| (p.y - 2.5).abs() < 1e-6)
        };
        let mut faces = topology(&shapes, &body).unwrap().faces;
        faces.retain(|face| face.triangles.iter().all(is_flat));
        // The back itself and what the cut has left at both ends
        let areas: Vec<f64> = faces.iter().map(|face| face.area).collect();
        assert!(areas.len() == 3 && areas.iter().all(|area| *area > 1.0), "sway {sway}, first {first}: {areas:?}");
    }
}
