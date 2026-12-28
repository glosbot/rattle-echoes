// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat sections, against areas worked out by hand.

use crate::models::{
    Model, box_model, cone, cylinder, drilled_block, places, plane, post, ring, round_bar, rounded_bar, slanted_bar,
    zones,
};
use crate::shapes::{block, v};
use area2d::Area;
use body::{Sections, section};
use geom::{Curve, Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_1_SQRT_2, PI};

fn cut(model: &Model, place: &Frame) -> Vec<Area> {
    let areas = section(&model.shapes, &model.body, place).unwrap();
    areas.iter().for_each(|area| sound(model, place, area));
    areas
}

/// What holds for every area: its borders are closed, each piece lies on the surface that it names, and the mesh shows
/// the same.
fn sound(model: &Model, place: &Frame, area: &Area) {
    for border in &area.borders {
        for (i, (surface, piece)) in border.iter().enumerate() {
            let next = &border[(i + 1) % border.len()].1;
            assert!((piece.end_point() - next.start_point()).length() <= 1e-9, "piece {i} is not closed");
            for k in 0..=8 {
                let p = place.point(piece.curve.point(piece.start + (piece.end - piece.start) * k as f64 / 8.0));
                let off = model.shapes.surfaces[*surface as usize].nearest(p).distance.abs();
                assert!(off < 1.5e-6, "{off} mm beside surface {surface}");
            }
        }
    }
}

fn level(height: f64) -> Frame {
    Frame { origin: v(0.0, 0.0, height), ..Frame::WORLD }
}

/// The plane at right angles to y, with x to the right and z up.
fn along(y: f64) -> Frame {
    Frame::new(v(0.0, y, 0.0), -Vec3::Y, Vec3::X).unwrap()
}

fn near(value: f64, wanted: f64) {
    assert!((value - wanted).abs() <= 1e-9 * wanted.max(1.0), "{value} instead of {wanted}");
}

/// The only area, with the kinds of its pieces: how many lines and how many circles and ellipses.
fn only(areas: &[Area]) -> (f64, [usize; 2]) {
    assert_eq!(areas.len(), 1);
    let pieces: Vec<&Curve> = areas[0].borders.iter().flatten().map(|(_, piece)| &piece.curve).collect();
    let lines = pieces.iter().filter(|curve| matches!(curve, Curve::Line { .. })).count();
    (areas[0].size, [lines, pieces.len() - lines])
}

#[test]
fn a_box() {
    let model = box_model(v(1.0, 2.0, 3.0), v(5.0, 5.0, 10.0));
    for height in [3.5, 7.0, 9.999] {
        let areas = cut(&model, &level(height));
        let (size, kinds) = only(&areas);
        near(size, 12.0);
        assert_eq!((kinds, areas[0].borders.len()), ([4, 0], 1));
        near(areas[0].centre.x, 3.0);
        near(areas[0].centre.y, 3.5);
        let mut surfaces: Vec<u32> = areas[0].borders[0].iter().map(|piece| piece.0).collect();
        surfaces.sort();
        assert_eq!(surfaces, [0, 1, 2, 3], "one straight line for each side, whatever the triangles are");
    }
    assert_eq!((cut(&model, &level(2.0)).len(), cut(&model, &level(11.0)).len()), (0, 0));
}

#[test]
fn a_face_in_the_plane_shows_what_is_below_it() {
    let model = box_model(v(0.0, 0.0, 0.0), v(4.0, 3.0, 10.0));
    near(only(&cut(&model, &level(10.0))).0, 12.0);
    assert!(cut(&model, &level(0.0)).is_empty());
    // Seen from the other side
    let turned = |height: f64| Frame::new(v(0.0, 0.0, height), -Vec3::Z, Vec3::X).unwrap();
    assert!(cut(&model, &turned(10.0)).is_empty());
    near(only(&cut(&model, &turned(0.0))).0, 12.0);
}

#[test]
fn a_cube_through_its_corners() {
    for place in places() {
        let model = box_model(v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0)).at(&place);
        let plane = |through: Vec3, normal: Vec3, x: Vec3| {
            Frame::new(place.point(through), place.vector(normal), place.vector(x)).unwrap()
        };
        let diagonal = v(1.0, 1.0, 1.0);
        // Through three corners: a triangle with sides of 2 √2
        let areas = cut(&model, &plane(v(2.0, 0.0, 0.0), diagonal, v(1.0, -1.0, 0.0)));
        let (size, kinds) = only(&areas);
        assert!((size - 2.0 * 3f64.sqrt()).abs() < 1e-7);
        assert_eq!(kinds, [3, 0]);
        // Through the middle: a hexagon with sides of √2
        let (size, kinds) = only(&cut(&model, &plane(v(1.0, 1.0, 1.0), diagonal, v(1.0, -1.0, 0.0))));
        assert!((size - 3.0 * 3f64.sqrt()).abs() < 1e-7);
        assert_eq!(kinds, [6, 0]);
        // Through two of its edges
        let (size, _) = only(&cut(&model, &plane(v(0.0, 0.0, 0.0), v(1.0, -1.0, 0.0), Vec3::Z)));
        assert!((size - 4.0 * 2f64.sqrt()).abs() < 1e-7);
    }
}

#[test]
fn a_round_bar_across_along_and_at_a_slope() {
    let model = round_bar(3.0, 0.0, 20.0);
    let areas = cut(&model, &level(7.0));
    let (size, kinds) = only(&areas);
    near(size, 9.0 * PI);
    assert_eq!(kinds, [0, 1]);
    assert!(matches!(areas[0].borders[0][0].1.curve, Curve::Circle { radius, .. } if radius == 3.0));
    // Lengthwise, through the axis and 1.8 mm beside it, where the bar is 2 · 2.4 mm wide; and just inside its skin,
    // where that is nearer to the wrong side than the facets are to the right one
    for (y, width) in [(0.0, 6.0), (1.8, 4.8), (-1.8, 4.8), (2.9999, 2.0 * (9.0 - 2.9999f64.powi(2)).sqrt())] {
        let (size, kinds) = only(&cut(&model, &along(y)));
        near(size, 20.0 * width);
        assert_eq!(kinds, [4, 0]);
    }
    let slope = Frame::new(v(0.0, 0.0, 10.0), v(0.6, 0.0, 0.8), Vec3::Y).unwrap();
    let (size, kinds) = only(&cut(&model, &slope));
    near(size, 9.0 * PI / 0.8);
    assert_eq!(kinds, [0, 1]);
}

#[test]
fn a_cone() {
    // 10 mm wide at the bottom and 10 mm high: at height h the radius is 10 - h
    let model = cone(10.0, 0.0, 10.0);
    near(only(&cut(&model, &level(4.0))).0, 36.0 * PI);
    // Through the axis: a triangle
    let (size, kinds) = only(&cut(&model, &along(0.0)));
    near(size, 100.0);
    assert_eq!(kinds, [3, 0]);
    // On the plane z = 6 + 0.2 x the distance from the axis is r = 4 - 0.2 x: seen from above, an ellipse with a focus
    // on the axis, p = 4 and e = 0.2
    let slope = Frame::new(v(0.0, 0.0, 6.0), v(-0.2, 0.0, 1.0), Vec3::Y).unwrap();
    let (a, b) = (4.0 / 0.96, 4.0 / 0.96f64.sqrt());
    let (size, kinds) = only(&cut(&model, &slope));
    near(size, PI * a * b * 1.04f64.sqrt());
    assert_eq!(kinds, [0, 1]);
}

#[test]
fn two_boxes_that_touch_along_an_edge() {
    let mut model = box_model(Vec3::ZERO, v(2.0, 2.0, 10.0));
    let other = box_model(v(2.0, 2.0, 0.0), v(5.0, 5.0, 10.0));
    // The points of the common edge are the same, so that four triangles hang on it.
    let points = &mut model.body.mesh.points;
    let mut numbers = Vec::new();
    for &p in &other.body.mesh.points {
        let known = points.iter().position(|&q| q == p).unwrap_or(points.len());
        if known == points.len() {
            points.push(p);
        }
        numbers.push(known as u32);
    }
    assert_eq!(points.len(), 14);
    let triangles = other.body.mesh.triangles.iter().map(|t| t.map(|point| numbers[point as usize]));
    model.body.mesh.triangles.extend(triangles);
    model.body.mesh.surfaces.extend(other.body.mesh.surfaces.iter().map(|surface| surface + 6));
    model.shapes.surfaces.extend(other.shapes.surfaces);
    let sizes: Vec<f64> = cut(&model, &level(5.0)).iter().map(|area| area.size).collect();
    assert_eq!(sizes.len(), 2);
    near(sizes[0], 4.0);
    near(sizes[1], 9.0);
}

#[test]
fn a_cone_cut_in_a_parabola() {
    // The plane z = 5 - x runs beside the outline z = 10 - x. It leaves through the bottom at x = 5, where the cone is
    // 2 √75 wide, and its highest point is at x = -2.5, 7.5 √2 mm up the plane. A parabola fills two thirds.
    let model = cone(10.0, 0.0, 10.0);
    let place = Frame::new(v(5.0, 0.0, 0.0), v(1.0, 0.0, 1.0), Vec3::Y).unwrap();
    let areas = cut(&model, &place);
    let (size, kinds) = only(&areas);
    let wanted = 2.0 / 3.0 * (2.0 * 75f64.sqrt()) * (7.5 * 2f64.sqrt());
    near(size, wanted);
    assert_eq!(kinds, [1, 1], "a line and one spline");
    // The line at the bottom is still the exact one: its ends are the only corners.
    let bottom = areas[0].borders[0].iter().filter(|piece| piece.0 == 1).collect::<Vec<_>>();
    assert_eq!(bottom.len(), 1);
}

#[test]
fn a_ball() {
    for place in places() {
        let model = zones(5.0, &[]).at(&place);
        for height in [0.0, 3.0, -4.9, 4.9999] {
            let normal = v(FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2);
            let areas = cut(&model, &Frame::around(place.point(normal * height), place.vector(normal)).unwrap());
            let (size, kinds) = only(&areas);
            assert!((size - (25.0 - height * height) * PI).abs() < 1e-7);
            assert_eq!(kinds, [0, 1]);
        }
    }
}

#[test]
fn a_ring_across_along_and_aslant() {
    let model = ring(10.0, 3.0);
    for (height, half) in [(0.0, 3.0), (1.8, 2.4), (-2.9, 0.59f64.sqrt())] {
        let areas = cut(&model, &level(height));
        assert_eq!((areas.len(), areas[0].borders.len()), (1, 2), "one ring with its hole");
        near(areas[0].size, PI * ((10.0 + half).powi(2) - (10.0 - half).powi(2)));
        assert!(areas[0].borders.iter().all(|border| border.len() == 1));
    }
    let areas = cut(&model, &along(0.0));
    assert_eq!(areas.len(), 2);
    for area in &areas {
        near(area.size, 9.0 * PI);
        near(area.centre.x.abs(), 10.0);
        assert!(matches!(area.borders[0][0].1.curve, Curve::Circle { radius, .. } if radius == 3.0));
    }
    // Beside the axis the curve has no name: 2 mm away the outlines are x² = r² - 4 with r = 10 ± √(9 - z²)
    let width = |z: f64| {
        let s = (9.0 - z * z).max(0.0).sqrt();
        ((10.0 + s).powi(2) - 4.0).sqrt() - ((10.0 - s).powi(2) - 4.0).sqrt()
    };
    // Points that are dense where the width goes to 0
    let steps = 20_000;
    let strip = |i: usize| {
        let angle = PI * (i as f64 + 0.5) / steps as f64;
        width(-3.0 * angle.cos()) * 3.0 * angle.sin() * PI / steps as f64
    };
    let wanted: f64 = (0..steps).map(strip).sum();
    let areas = cut(&model, &along(2.0));
    assert_eq!(areas.len(), 2);
    for area in &areas {
        assert!((area.size - wanted).abs() < 1e-5, "{} instead of {wanted}", area.size);
        assert_eq!(area.borders[0].len(), 1);
    }
}

#[test]
fn a_hollow_is_a_hole() {
    let mut model = box_model(v(0.0, 0.0, 0.0), v(10.0, 10.0, 10.0));
    let (inner, first) = (block(v(2.0, 3.0, 4.0), v(5.0, 7.0, 9.0)), model.body.mesh.points.len() as u32);
    model.shapes.surfaces.extend(box_model(v(2.0, 3.0, 4.0), v(5.0, 7.0, 9.0)).shapes.surfaces);
    model.body.mesh.points.extend(&inner.points);
    model.body.mesh.triangles.extend(inner.triangles.iter().map(|&[a, b, c]| [first + a, first + c, first + b]));
    model.body.mesh.surfaces.extend(inner.surfaces.iter().map(|surface| surface + 6));
    for (height, size, borders) in [(3.0, 100.0, 1), (4.0, 100.0, 1), (6.0, 88.0, 2), (9.0, 88.0, 2), (9.5, 100.0, 1)] {
        let areas = cut(&model, &level(height));
        near(only(&areas).0, size);
        assert_eq!(areas[0].borders.len(), borders, "at {height}");
    }
}

#[test]
fn a_block_with_a_hole() {
    let model = drilled_block(10.0, 4.0, 0.0, 6.0);
    let areas = cut(&model, &level(2.0));
    let (size, kinds) = only(&areas);
    near(size, 400.0 - 16.0 * PI);
    assert_eq!((kinds, areas[0].borders.len()), ([4, 1], 2));
    // Lengthwise through the hole, 2.4 mm beside its axis: it is 6.4 mm wide there, and two pieces are left
    let areas = cut(&model, &along(2.4));
    assert_eq!(areas.len(), 2);
    areas.iter().for_each(|area| near(area.size, 6.8 * 6.0));
}

#[test]
fn a_rounded_rim_goes_over_into_its_neighbours() {
    // The rounding touches the side at height 8 and the top 3 mm from the axis
    let border = |radius, height| Curve::Circle { frame: level(height), radius };
    let model = rounded_bar(5.0, 10.0, 2.0, 0.0).with_border([0, 3], border(5.0, 8.0));
    let model = model.with_border([2, 3], border(3.0, 10.0));
    let (size, kinds) = only(&cut(&model, &along(0.0)));
    near(size, 100.0 - 2.0 * (4.0 - PI));
    assert_eq!(kinds, [4, 2]);
    // Beside the axis the rounding has no name, and still ends at the lines beside it
    let areas = cut(&model, &along(1.4));
    let (size, _) = only(&areas);
    let half = |z: f64| {
        let r = if z < 8.0 { 5.0 } else { 3.0 + (4.0 - (z - 8.0).powi(2)).max(0.0).sqrt() };
        (r * r - 1.96f64).sqrt()
    };
    let steps = 200_000;
    let wanted: f64 =
        (0..steps).map(|i| 2.0 * half(10.0 * (i as f64 + 0.5) / steps as f64)).sum::<f64>() * 10.0 / steps as f64;
    assert!((size - wanted).abs() < 1e-5, "{size} instead of {wanted}");
    let ends = |surface: u32| {
        let on = areas[0].borders[0].iter().filter(|piece| piece.0 == surface);
        on.flat_map(|piece| [piece.1.start_point(), piece.1.end_point()]).collect::<Vec<Vec3>>()
    };
    let corner = v((25.0 - 1.96f64).sqrt(), 8.0, 0.0);
    assert!(ends(0).iter().any(|end| (*end - corner).length() < 1e-9));
    assert!(ends(3).iter().any(|end| (*end - corner).length() < 1e-9));
}

#[test]
fn every_cut_shows_what_the_triangles_show() {
    let models = [
        box_model(v(-4.0, -3.0, -2.0), v(5.0, 6.0, 7.0)),
        round_bar(4.0, -5.0, 5.0),
        drilled_block(6.0, 2.5, -4.0, 4.0),
        cone(5.0, 2.0, 6.0),
        cone(5.0, 0.0, 4.0),
        ring(6.0, 2.0),
        slanted_bar(4.0, 6.0, 0.5),
        post(2.0, 6.0),
        crate::models::crossing(5.0),
        zones(5.0, &[-1.0, 2.0]),
    ];
    let mut random = 7u64;
    let mut next = || {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        2.0 * ((random >> 11) as f64 / (1u64 << 53) as f64) - 1.0
    };
    for (number, model) in models.iter().enumerate() {
        for _ in 0..200 {
            let origin = v(next(), next(), next()) * 3.0 + Vec3::Z;
            let Some(place) = Frame::around(origin, v(next(), next(), next())) else { continue };
            let found: f64 = cut(model, &place).iter().map(|area| area.size).sum();
            // The way through every triangle, with the material on its left
            let mesh = &model.body.mesh;
            let (mut wanted, mut length) = (0.0, 0.0);
            for t in &mesh.triangles {
                let p = t.map(|i| place.local(mesh.points[i as usize]));
                let (mut from, mut to) = (None, None);
                for k in 0..3 {
                    let (a, b) = (p[k], p[(k + 1) % 3]);
                    let at = a + (b - a) * (a.z / (a.z - b.z));
                    if a.z >= 0.0 && b.z < 0.0 {
                        from = Some(at);
                    } else if a.z < 0.0 && b.z >= 0.0 {
                        to = Some(at);
                    }
                }
                if let (Some(from), Some(to)) = (from, to) {
                    wanted += (from.x * to.y - from.y * to.x) / 2.0;
                    length += (to - from).length();
                }
            }
            // A facet that is nearly level can lie much farther beside the border than 0.002 mm
            assert!((found - wanted).abs() < 0.02 * length + 0.05, "model {number}: {found} instead of {wanted}");
        }
    }
}

#[test]
fn one_body_and_many_heights() {
    let model = cone(5.0, 2.0, 6.0);
    let sections = Sections::new(&model.shapes, &model.body, &Frame::WORLD).unwrap();
    for i in -1..=61 {
        let height = 0.1 * i as f64;
        assert_eq!(sections.at(height), section(&model.shapes, &model.body, &level(height)), "at {height}");
    }
}

#[test]
fn what_has_no_section() {
    let place = level(5.0);
    let fault = |model: &Model| section(&model.shapes, &model.body, &place).unwrap_err();
    let open = box_model(Vec3::ZERO, v(4.0, 3.0, 10.0)).open();
    assert_eq!(fault(&open).fault, Fault::Refused);
    // One of the two triangles of the side at y = 0 is missing. The border is open at both ends of the way through it:
    // in the middle and at a corner.
    let mut torn = box_model(Vec3::ZERO, v(4.0, 3.0, 10.0));
    torn.body.mesh.triangles.remove(0);
    torn.body.mesh.surfaces.remove(0);
    let error = fault(&torn);
    assert_eq!(error.fault, Fault::Broken);
    let ends = ["(0.0000, 0.0000, 5.0000)", "(2.0000, 0.0000, 5.0000)", "(4.0000, 0.0000, 5.0000)"];
    assert!(ends.iter().any(|end| error.text.contains(end)), "{}", error.text);
    // Two sides that should cross are parallel in the table
    let mut wrong = box_model(Vec3::ZERO, v(4.0, 3.0, 10.0));
    wrong.shapes.surfaces[1] = plane(v(4.0, 0.0, 0.0), Vec3::Y);
    let error = fault(&wrong);
    assert_eq!(error.fault, Fault::Broken);
    // Both ends of that side are open, and the border names the one that it comes to first
    let ends = ["(4.0000, 0.0000, 5.0000)", "(4.0000, 3.0000, 5.0000)"];
    assert!(ends.iter().any(|end| error.text.contains(&format!("does not close at {end}"))), "{}", error.text);
    // A stored edge that the plane does not reach
    let far = Curve::Circle { frame: Frame::new(v(0.0, 0.0, 20.0), Vec3::Y, Vec3::X).unwrap(), radius: 1.0 };
    assert_eq!(fault(&box_model(Vec3::ZERO, v(4.0, 3.0, 10.0)).with_border([0, 1], far)).fault, Fault::Broken);
    let mut strange = round_bar(3.0, 0.0, 20.0);
    strange.shapes.surfaces.truncate(1);
    assert_eq!(fault(&strange).fault, Fault::Argument);
    strange.shapes.surfaces = vec![cylinder(Vec3::ZERO, Vec3::Z, 3.0), Surface::Plane { frame: level(0.0) }];
    assert_eq!(fault(&strange).fault, Fault::Argument);
}
