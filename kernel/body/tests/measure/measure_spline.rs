// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies on spline surfaces. Arcs with weights are exact circles, so round bodies have the measures of their formulas;
//! a parabola and a twisted plane are exact splines without weights.

use crate::models::*;
use crate::shapes::*;
use body::Mesh;
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub fn spline(surface: SplineSurface) -> Surface {
    Surface::Spline(Arc::new(surface))
}

/// The side of a round bar with its seam at `seam`, an angle. Its normal points outwards.
pub fn round_side(radius: f64, low: f64, high: f64, seam: f64) -> SplineSurface {
    let curve = Curve::Circle { frame: Frame { origin: v(0.0, 0.0, low), ..Frame::WORLD }, radius };
    SplineSurface::extruded(&Segment { curve, start: seam, end: seam + TAU }.to_spline(), Vec3::Z * (high - low))
}

/// What a half circle or a whole one sweeps around the z axis; its middle is `out` beside the axis.
pub fn swept(out: f64, radius: f64, from: f64, to: f64) -> SplineSurface {
    let frame = Frame::new(Vec3::X * out, -Vec3::Y, Vec3::X).unwrap();
    let curve = Curve::Circle { frame, radius };
    SplineSurface::revolved(&Segment { curve, start: from, end: to }.to_spline(), &Frame::WORLD, 0.3, 0.3 + TAU)
}

fn near_part(have: f64, want: f64, part: f64) {
    assert!((have / want - 1.0).abs() < part, "{have} instead of {want}");
}

#[test]
fn a_round_bar() {
    // The seam runs through mesh points, and through the middle of facets.
    for seam in [0.0, 0.123] {
        for back in [false, true] {
            for by in places() {
                let mut model = round_bar(5.0, 0.0, 8.0);
                let side = round_side(5.0, 0.0, 8.0, seam);
                model.shapes.surfaces[0] = spline(if back { side.reversed_u() } else { side });
                let model = model.at(&by);
                let (m, t) = (model.measure(), model.topology());
                near_part(m.volume, 200.0 * PI, 1e-7);
                near_part(m.area, 130.0 * PI, 1e-7);
                assert!(close(m.centre, by.point(v(0.0, 0.0, 4.0)), 1e-7), "{m:?}");
                assert_eq!(counts(&t), [3, 2, 0]);
                let side = &t.faces[face_on(&t, 0) as usize];
                assert_eq!(side.reversed, back);
                near_part(side.area, 80.0 * PI, 1e-7);
                for (surface, height) in [(1, 0.0), (2, 8.0)] {
                    let [rim] = between(&t, 0, surface)[..] else { panic!() };
                    let (centre, _, radius) = circle_of(rim);
                    assert!((radius - 5.0).abs() < 1e-8, "{rim:?}");
                    assert!(close(centre, by.point(v(0.0, 0.0, height)), 1e-8), "{rim:?}");
                }
            }
        }
    }
}

/// The facets of a thin wire are long and narrow. Only the narrow way they bend, and there as much as those of a short
/// bar with as many sides.
#[test]
fn a_thin_wire() {
    let mut model = round_bar(0.5, 0.0, 60.0);
    model.shapes.surfaces[0] = spline(round_side(0.5, 0.0, 60.0, 0.123));
    let (m, t) = (model.measure(), model.topology());
    // So few sides stand around a wire this thin that six places in each facet leave 2.5e-7 out
    near_part(m.volume, 15.0 * PI, 3e-7);
    near_part(t.faces[face_on(&t, 0) as usize].area, 60.0 * PI, 3e-7);
}

/// A tall cone without its tip, against its formulas. The area was 4e-7 out.
#[test]
fn a_tall_cone() {
    let (radius, high, part) = (11.0, 140.0, 0.6);
    let mut model = round_bar(radius, 0.0, high);
    let mut side = round_side(radius, 0.0, high, 0.123);
    // Each point moves towards the axis by a part that grows evenly with its height
    let narrow = |p: &mut Vec3| {
        let by = 1.0 - (1.0 - part) * p.z / high;
        (p.x, p.y) = (p.x * by, p.y * by);
    };
    side.points.iter_mut().for_each(narrow);
    model.body.mesh.points.iter_mut().for_each(narrow);
    model.shapes.surfaces[0] = spline(side);
    let (m, t) = (model.measure(), model.topology());
    let slant = high.hypot(radius * (1.0 - part));
    near_part(t.faces[face_on(&t, 0) as usize].area, PI * radius * (1.0 + part) * slant, 1e-7);
    near_part(m.volume, PI * radius * radius * high / 3.0 * (1.0 + part + part * part), 1e-7);
}

#[test]
fn a_round_hole() {
    let mut model = drilled_block(5.0, 2.0, 0.0, 4.0);
    model.shapes.surfaces[4] = spline(round_side(2.0, 0.0, 4.0, 1.0));
    let (m, t) = (model.measure(), model.topology());
    near_part(m.volume, 400.0 - 16.0 * PI, 1e-7);
    assert_eq!(counts(&t), [7, 14, 8]);
    // The body lies outside of the round side.
    let hole = &t.faces[face_on(&t, 4) as usize];
    assert!(hole.reversed);
    near_part(hole.area, 16.0 * PI, 1e-6);
}

#[test]
fn a_ring() {
    // Closed both ways, without any edge.
    let mut model = ring(3.0, 1.0);
    model.shapes.surfaces[0] = spline(swept(3.0, 1.0, 0.2, 0.2 + TAU));
    let model = model.at(&places()[2]);
    let (m, t) = (model.measure(), model.topology());
    near_part(m.volume, 6.0 * PI * PI, 1e-6);
    near_part(m.area, 12.0 * PI * PI, 1e-6);
    assert_eq!(counts(&t), [1, 0, 0]);
}

#[test]
fn a_ball() {
    // All lines of the surface run together in two poles, where a place has no u of its own.
    for by in places() {
        let mut model = zones(3.0, &[]);
        model.shapes.surfaces[0] = spline(swept(0.0, 3.0, -FRAC_PI_2, FRAC_PI_2));
        let model = model.at(&by);
        let (m, t) = (model.measure(), model.topology());
        near_part(m.volume, 36.0 * PI, 1e-6);
        near_part(m.area, 36.0 * PI, 1e-6);
        assert!(close(m.centre, by.origin, 1e-6), "{m:?}");
        assert_eq!(counts(&t), [1, 0, 0]);
    }
}

/// A ball pressed flat, with narrow zones beside its poles. A short way there is a long step in u, and the derivatives of
/// one place no longer tell about another one: the second of them led 300000 km away.
#[test]
fn a_flat_ball() {
    let radius = 9.0f64;
    for low in [1e-2, 1e-5] {
        for part in [0.6, 1.0 / 9.0, 0.02] {
            let mut model = zones(radius, &[low - radius, radius - low]);
            let mut side = swept(0.0, radius, -FRAC_PI_2, FRAC_PI_2);
            side.points.iter_mut().for_each(|p| p.z *= part);
            model.shapes.surfaces.fill(spline(side));
            model.body.mesh.points.iter_mut().for_each(|p| p.z *= part);
            near_part(model.measure().volume, 4.0 / 3.0 * PI * radius.powi(3) * part, 1e-6);
        }
    }
}

#[test]
fn an_arch() {
    // A parabola 8 wide and 4 high, 5 deep. y = 4 - x²/4 is a spline of degree 2 with these three points.
    let points = vec![v(4.0, 0.0, 0.0), v(0.0, 8.0, 0.0), v(-4.0, 0.0, 0.0)];
    let curve = Spline { degree: 2, knots: vec![-4.0, -4.0, -4.0, 4.0, 4.0, 4.0], points, weights: Vec::new() };
    // The facets lie (8 / count)² / 16 mm below the arch at most.
    let count = 50;
    let outline: Vec<Vec2> = (0..=count)
        .map(|i| 4.0 - 8.0 * f64::from(i) / f64::from(count))
        .map(|x| Vec2::new(x, 4.0 - x * x / 4.0))
        .collect();
    let mut mesh = prism(&outline, 0.0, 5.0);
    let base = count as u32;
    mesh.surfaces.iter_mut().for_each(|surface| *surface = (*surface + 1).saturating_sub(base));
    let surfaces = vec![
        spline(SplineSurface::extruded(&curve, Vec3::Z * 5.0)),
        plane(Vec3::ZERO, -Vec3::Y),
        plane(Vec3::ZERO, -Vec3::Z),
        plane(Vec3::Z * 5.0, Vec3::Z),
    ];
    for by in places() {
        let model = Model::new(surfaces.clone(), mesh.clone()).at(&by);
        let (m, t) = (model.measure(), model.topology());
        // Archimedes: two thirds of the rectangle around it, and its centre at two fifths of the height.
        near_part(m.volume, 2.0 / 3.0 * 8.0 * 4.0 * 5.0, 1e-7);
        assert!(close(m.centre, by.point(v(0.0, 1.6, 2.5)), 1e-6), "{m:?}");
        assert_eq!(counts(&t), [4, 6, 4]);
        // The length of y = x²/4 from -4 to 4: x sqrt(1 + x²/4) / 2 + asinh(x/2), on both sides.
        let long = 2.0 * (2.0 * 5f64.sqrt() + 2f64.asinh());
        near_part(t.faces[face_on(&t, 0) as usize].area, 5.0 * long, 1e-7);
        for end in [2, 3] {
            let [edge] = between(&t, 0, end)[..] else { panic!() };
            assert!(matches!(edge.curve.curve, Curve::Spline(_)));
            assert!((edge.length - long).abs() < 1e-6, "{} instead of {long}", edge.length);
            assert!(edge.corners.is_some());
        }
        for edge in between(&t, 0, 1) {
            assert!(matches!(edge.curve.curve, Curve::Line { .. }) && (edge.length - 5.0).abs() < 1e-9, "{edge:?}");
        }
    }
}

/// The twisted surface z = 3 + x y / 12 over the square from 0 to 6.
fn twisted() -> Surface {
    let points = vec![v(0.0, 0.0, 3.0), v(0.0, 6.0, 3.0), v(6.0, 0.0, 3.0), v(6.0, 6.0, 6.0)];
    let knots = vec![0.0, 0.0, 6.0, 6.0];
    let (knots_u, knots_v) = (knots.clone(), knots);
    spline(SplineSurface { degree_u: 1, degree_v: 1, knots_u, knots_v, points, weights: Vec::new() })
}

/// Places on `twisted`, and the triangles between them. They lie (6 / count)² / 48 mm beside it at most.
fn twisted_sheet(count: u32) -> Mesh {
    let place = |i: u32| 6.0 * f64::from(i) / f64::from(count);
    let at = |i: u32, j: u32| i * (count + 1) + j;
    let mut mesh = Mesh::default();
    for i in 0..=count {
        mesh.points.extend((0..=count).map(|j| v(place(i), place(j), 3.0 + place(i) * place(j) / 12.0)));
    }
    for (i, j) in (0..count).flat_map(|i| (0..count).map(move |j| (i, j))) {
        let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        mesh.triangles.extend([[a, b, c], [a, c, d]]);
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

/// The area of `twisted`, by Simpson's rule over the square.
fn twisted_area() -> f64 {
    let count = 200;
    let part = |i: i32| if i == 0 || i == count { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
    let place = |i: i32| 6.0 * f64::from(i) / f64::from(count);
    let rows = (0..=count).flat_map(|i| (0..=count).map(move |j| (i, j)));
    let high = |(i, j): (i32, i32)| (1.0 + (place(i).powi(2) + place(j).powi(2)) / 144.0).sqrt();
    rows.map(|(i, j)| part(i) * part(j) * high((i, j))).sum::<f64>() * (6.0 / f64::from(count) / 3.0).powi(2)
}

#[test]
fn a_block_with_a_twisted_top() {
    let count = 32;
    let mut mesh = twisted_sheet(count);
    let first = mesh.points.len() as u32;
    let ground = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)];
    mesh.points.extend(ground.map(|(x, y)| v(x, y, 0.0)));
    let at = |i: u32, j: u32| i * (count + 1) + j;
    let tops = [
        (0..=count).map(|i| at(i, 0)).collect::<Vec<u32>>(),
        (0..=count).map(|j| at(count, j)).collect(),
        (0..=count).rev().map(|i| at(i, count)).collect(),
        (0..=count).rev().map(|j| at(0, j)).collect(),
    ];
    for (side, top) in tops.iter().enumerate() {
        let (from, to) = (first + side as u32, first + (side as u32 + 1) % 4);
        mesh.triangles.push([from, to, top[top.len() - 1]]);
        mesh.triangles.extend(top.windows(2).map(|pair| [from, pair[1], pair[0]]));
        mesh.surfaces.extend(vec![1 + side as u32; top.len()]);
    }
    mesh.triangles.extend([[first, first + 2, first + 1], [first, first + 3, first + 2]]);
    mesh.surfaces.extend([5, 5]);
    let far = v(6.0, 6.0, 0.0);
    let mut surfaces = vec![twisted()];
    surfaces.extend(
        [(Vec3::ZERO, -Vec3::Y), (far, Vec3::X), (far, Vec3::Y), (Vec3::ZERO, -Vec3::X)].map(|(p, n)| plane(p, n)),
    );
    surfaces.push(plane(Vec3::ZERO, -Vec3::Z));
    for by in places() {
        let model = Model::new(surfaces.clone(), mesh.clone()).at(&by);
        let (m, t) = (model.measure(), model.topology());
        // 3 · 36, and the integral of x y / 12.
        near_part(m.volume, 108.0 + 18.0 * 18.0 / 12.0, 1e-7);
        assert_eq!(counts(&t), [6, 12, 8]);
        near_part(t.faces[face_on(&t, 0) as usize].area, twisted_area(), 1e-7);
        // The four sides of the top are straight: two level, two that rise by 3.
        let mut lengths: Vec<f64> = (1..5).map(|side| between(&t, 0, side)[0].length).collect();
        lengths.sort_by(f64::total_cmp);
        for (length, wanted) in lengths.iter().zip([6.0, 6.0, 45f64.sqrt(), 45f64.sqrt()]) {
            assert!((length - wanted).abs() < 1e-8, "{lengths:?}");
        }
        assert!(t.edges.iter().all(|edge| matches!(edge.curve.curve, Curve::Line { .. })), "{:?}", t.edges);
    }
}

#[test]
fn a_twisted_sheet() {
    for by in places() {
        let model = Model::new(vec![twisted()], twisted_sheet(32)).open().at(&by);
        let (m, t) = (model.measure(), model.topology());
        assert_eq!((m.volume, counts(&t)), (0.0, [1, 4, 4]));
        near_part(m.area, twisted_area(), 1e-7);
        assert!(t.edges.iter().all(|edge| edge.faces == [0] && matches!(edge.curve.curve, Curve::Line { .. })));
    }
}

#[test]
fn a_mesh_that_does_not_lie_on_its_spline_is_refused() {
    // A bar of 5 mm radius on a surface of 5.02 mm.
    let mut model = round_bar(5.0, 0.0, 8.0);
    model.shapes.surfaces[0] = spline(round_side(5.02, 0.0, 8.0, 0.0));
    let Model { shapes, body } = &model;
    for error in [body::measure(shapes, body).unwrap_err(), body::topology(shapes, body).unwrap_err()] {
        assert!(error.fault == Fault::Broken && error.text.contains("mm away from the surface"), "{error:?}");
    }
}

/// Facets on a twisted surface can reach over its whole width: here the surface z = x y turns by 84 degrees under each
/// of them, and they still lie within 0.002 mm. Six places on a facet are not enough there. (Where a facet stands more
/// than 90 degrees away from its surface it is folded over, which is no sound mesh.)
#[test]
fn a_surface_that_turns_far_under_its_facets() {
    let (wide, long, count) = (0.9, 0.4, 200_u32);
    let points = [-wide, wide].into_iter().flat_map(|x| [0.0, long].map(|y| v(x, y, x * y))).collect();
    let knots = vec![0.0, 0.0, 1.0, 1.0];
    let (knots_u, knots_v) = (knots.clone(), knots);
    let surface = SplineSurface { degree_u: 1, degree_v: 1, knots_u, knots_v, points, weights: Vec::new() };
    let mut mesh = Mesh::default();
    for i in 0..=count {
        let y = long * f64::from(i) / f64::from(count);
        mesh.points.extend([-wide, wide].map(|x| v(x, y, x * y)));
    }
    mesh.triangles = (0..count).map(|i| 2 * i).flat_map(|i| [[i, i + 1, i + 3], [i, i + 3, i + 2]]).collect();
    mesh.surfaces = vec![0; mesh.triangles.len()];
    let model = Model::new(vec![spline(surface)], mesh).open();
    // Along y the integral of √(c² + y²) has a closed form, c² = 1 + x²; across it Simpson's rule.
    let across = |x: f64| {
        let square = 1.0 + x * x;
        (long * (square + long * long).sqrt() + square * (long / square.sqrt()).asinh()) / 2.0
    };
    let steps = 400;
    let part = |i: i32| if i == 0 || i == steps { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
    let step = 2.0 * wide / f64::from(steps);
    let area = (0..=steps).map(|i| part(i) * across(f64::from(i) * step - wide)).sum::<f64>() * step / 3.0;
    near_part(model.measure().area, area, 1e-6);
}
