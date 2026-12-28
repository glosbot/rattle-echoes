// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A point on a face, where the rule gives a place that can be worked out by hand.

use crate::measure_spline::{spline, swept};
use crate::models::*;
use crate::shapes::*;
use body::measure::point_on_face;
use body::{Mesh, topology};
use geom::{Frame, Surface};
use num::{Error, Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// The point on each face that lies on this surface.
fn points(model: &Model, surface: u32) -> Vec<Result<Vec3, Error>> {
    let t = topology(&model.shapes, &model.body).unwrap();
    let faces = (0..t.faces.len()).filter(|&i| t.faces[i].surface == surface);
    faces.map(|face| point_on_face(&model.shapes, &model.body.mesh, &t, face)).collect()
}

fn expect(model: &Model, surface: u32, wanted: Vec3) {
    let found = points(model, surface);
    let [Ok(point)] = found[..] else { panic!("{found:?} on surface {surface}") };
    assert!(close(point, wanted, 1e-7), "{point:?} instead of {wanted:?} on surface {surface}");
}

/// A sheet in the plane z = 0, from triangles that stand counter-clockwise.
fn flat(points: &[(f64, f64)], triangles: Vec<[u32; 3]>) -> Model {
    let surfaces = vec![0; triangles.len()];
    let points = points.iter().map(|&(x, y)| v(x, y, 0.0)).collect();
    let surface = Surface::Plane { frame: Frame { origin: v(3.0, -8.0, 0.0), ..Frame::WORLD } };
    Model::new(vec![surface], Mesh { points, triangles, surfaces }).open()
}

#[test]
fn the_middle_of_a_simple_face() {
    let middles =
        [(3.0, 2.0, 7.0), (5.0, 5.5, 7.0), (3.0, 9.0, 7.0), (1.0, 5.5, 7.0), (3.0, 5.5, 3.0), (3.0, 5.5, 11.0)];
    for by in places().into_iter().chain([scale(0.002), scale(500.0)]) {
        let model = box_model(v(1.0, 2.0, 3.0), v(5.0, 9.0, 11.0)).at(&by);
        for (surface, (x, y, z)) in (0..).zip(middles) {
            expect(&model, surface, by.point(v(x, y, z)));
        }
    }
}

#[test]
fn beside_a_hole() {
    for by in places() {
        // The middle lies in the hole, and so do no crossings of the second grid, which begins at a fifth.
        let model = drilled_block(5.0, 2.0, 0.0, 4.0).at(&by);
        expect(&model, 6, by.point(v(-3.0, -3.0, 4.0)));
        expect(&model, 5, by.point(v(-3.0, -3.0, 0.0)));
        // The wall of the hole goes all the way around, from the x axis on.
        expect(&model, 4, by.point(v(-2.0, 0.0, 2.0)));
    }
    // The second grid's crossings at (±3, ±3) lie 4.2426 mm from the middle: just beside the hole, then just in it.
    let diagonal = 3.0 * 2f64.sqrt();
    expect(&drilled_block(5.0, diagonal - 0.005, 0.0, 4.0), 6, v(-3.0, -3.0, 4.0));
    let eleventh = -5.0 + 10.0 / 11.0;
    expect(&drilled_block(5.0, diagonal + 0.005, 0.0, 4.0), 6, v(eleventh, eleventh, 4.0));
    expect(&drilled_block(5.0, diagonal + 0.1, 0.0, 4.0), 6, v(eleventh, eleventh, 4.0));
}

#[test]
fn a_tooth_that_ends_at_the_middle() {
    // A frame that is open on the right, with a tooth from the left; its tip lies at (`tip`, 5).
    let sheet = |tip: f64| {
        let outline = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 2.0),
            (2.0, 2.0),
            (2.0, 4.0),
            (tip, 5.0),
            (2.0, 6.0),
            (2.0, 8.0),
            (10.0, 8.0),
            (10.0, 10.0),
            (0.0, 10.0),
        ];
        let triangles =
            vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 6], [4, 5, 6], [0, 6, 10], [6, 7, 10], [7, 8, 10], [8, 9, 10]];
        flat(&outline, triangles)
    };
    expect(&sheet(5.005), 0, v(5.0, 5.0, 0.0));
    // A point on the border will not do. All crossings of the second grid lie on it or beside the face, too, so this is
    // the first one of the third grid.
    let eleventh = v(10.0 / 11.0, 10.0 / 11.0, 0.0);
    expect(&sheet(5.0), 0, eleventh);
    // Now the tip is the nearest place of the border, and the face lies behind it.
    expect(&sheet(4.995), 0, eleventh);
    expect(&sheet(4.0), 0, eleventh);
    // The same sheet seen from below.
    let mut below = sheet(4.995);
    below.body.mesh.triangles.iter_mut().for_each(|t| t.swap(0, 1));
    expect(&below, 0, eleventh);
}

#[test]
fn a_notch_that_ends_at_the_middle() {
    // A square with a narrow notch from the left that ends at (`tip`, 5).
    let sheet = |tip: f64| {
        let outline = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 6.0), (tip, 5.0), (0.0, 4.0)];
        flat(&outline, vec![[0, 1, 5], [1, 2, 5], [2, 3, 5], [3, 4, 5], [0, 5, 6]])
    };
    // The end of the notch is the nearest place of the border, and the face lies all around it.
    expect(&sheet(4.995), 0, v(5.0, 5.0, 0.0));
    expect(&sheet(5.005), 0, v(2.0, 2.0, 0.0));
}

#[test]
fn a_face_too_thin_for_every_grid() {
    // An angle with arms of 10 and 9 mm and 0.05 mm wide along two sides of the box. The finest grid begins at 0.19 mm.
    let outline = [(0.0, 0.0), (10.0, 0.0), (10.0, 0.05), (0.05, 0.05), (0.05, 9.0), (0.0, 9.0)];
    let angle = flat(&outline, vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]]);
    expect(&angle, 0, v(20.0 / 3.0, 0.05 / 3.0, 0.0));
}

/// A wedge of a cone that stands on z = 0, from one angle to another, with its tip on the axis. Surface 0 is the cone, 1
/// the bottom, 2 and 3 are flat sides through the axis.
fn wedge(radius: f64, height: f64, from: f64, to: f64) -> Model {
    let count = sides(radius) as u32;
    let mut points = vec![Vec3::ZERO, v(0.0, 0.0, height)];
    points.extend((0..=count).map(|i| {
        let (sin, cos) = (from + (to - from) * f64::from(i) / f64::from(count)).sin_cos();
        v(radius * cos, radius * sin, 0.0)
    }));
    let (mut triangles, mut surfaces) = (vec![[0, 2, 1], [0, 1, count + 2]], vec![2, 3]);
    for i in 2..count + 2 {
        triangles.extend([[i, i + 1, 1], [0, i + 1, i]]);
        surfaces.extend([0, 1]);
    }
    let across = |angle: f64| v(angle.sin(), -angle.cos(), 0.0);
    let cone = Surface::Cone { frame: Frame::WORLD, radius, half_angle: -(radius / height).atan() };
    let planes = [plane(Vec3::ZERO, -Vec3::Z), plane(Vec3::ZERO, across(from)), plane(Vec3::ZERO, -across(to))];
    Model::new([vec![cone], planes.to_vec()].concat(), Mesh { points, triangles, surfaces })
}

#[test]
fn round_faces() {
    // All the way around: opposite of the x axis, at half the height.
    for by in places() {
        expect(&round_bar(3.0, 1.0, 9.0).at(&by), 0, by.point(v(-3.0, 0.0, 5.0)));
        expect(&cone(3.0, 1.0, 4.0).at(&by), 0, by.point(v(-2.0, 0.0, 2.0)));
        // The face ends in a tip, which is no edge.
        expect(&cone(3.0, 0.0, 6.0).at(&by), 0, by.point(v(-1.5, 0.0, 3.0)));
    }
    // The side ends above in a curve in space that is highest at y axis, where the large cylinder is.
    let post = post(1.0, 4.0);
    expect(&post, 0, v(-1.0, 0.0, 2.0));
    expect(&post, 2, v(0.0, 0.0, 4.0));
    // Four faces that each go half around, on two cylinders.
    let crossing = crossing(2.0);
    for (surface, axis) in [(0, Vec3::Y), (1, Vec3::X)] {
        let found: Vec<Vec3> = points(&crossing, surface).into_iter().map(|point| point.unwrap()).collect();
        assert_eq!(found.len(), 2);
        for wanted in [axis * 2.0, axis * -2.0] {
            assert!(found.iter().any(|point| close(*point, wanted, 1e-6)), "{found:?}");
        }
    }
}

#[test]
fn a_cone_with_a_hole_in_its_side() {
    // Only the side, from the tip down over three rings of points. One quarter around, a facet is left out.
    let count = sides(3.0) as u32;
    let mut points = vec![v(0.0, 0.0, 6.0)];
    for (radius, height) in [(1.0, 4.0), (2.0, 2.0), (3.0, 0.0)] {
        let angle = |i: u32| 2.0 * PI * f64::from(i) / f64::from(count);
        points.extend((0..count).map(|i| v(radius * angle(i).cos(), radius * angle(i).sin(), height)));
    }
    let at = |ring: u32, i: u32| 1 + ring * count + i % count;
    let mut triangles: Vec<[u32; 3]> = (0..count).map(|i| [0, at(0, i), at(0, i + 1)]).collect();
    for (ring, i) in (0..2).flat_map(|ring| (0..count).map(move |i| (ring, i))) {
        if (ring, i) != (0, count / 4) {
            triangles.extend([
                [at(ring, i), at(ring + 1, i), at(ring + 1, i + 1)],
                [at(ring, i), at(ring + 1, i + 1), at(ring, i + 1)],
            ]);
        }
    }
    let surfaces = vec![0; triangles.len()];
    let side = Surface::Cone { frame: Frame::WORLD, radius: 3.0, half_angle: -0.5f64.atan() };
    let model = Model::new(vec![side], Mesh { points, triangles, surfaces }).open();
    let t = model.topology();
    assert_eq!(t.faces[0].loops.iter().map(|own| own.outer).collect::<Vec<_>>(), [true, false]);
    // The hole says nothing about how far the face reaches: up to its tip.
    expect(&model, 0, v(-1.5, 0.0, 3.0));
}

#[test]
fn a_wedge_of_a_cone() {
    // Three quarters, once across the place where angles jump from half a turn to minus half a turn, once across 0.
    for from in [0.0, 100f64.to_radians(), -50f64.to_radians()] {
        for by in places() {
            let model = wedge(2.0, 6.0, from, from + 1.5 * PI).at(&by);
            let (sin, cos) = (from + 0.75 * PI).sin_cos();
            expect(&model, 0, by.point(v(cos, sin, 3.0)));
        }
    }
    // The bottom reaches as far as the circle on all sides, so its middle is the corner on the axis, which will not do.
    // The first crossing of the second grid counts from the left and, as the bottom looks down, from the back.
    expect(&wedge(2.0, 6.0, 0.0, 1.5 * PI), 1, v(-1.2, 1.2, 0.0));
    // Here it reaches 2 sin 100° up: 0.015 mm beside that corner, which points into the face.
    let up = 2.0 * 100f64.to_radians().sin();
    expect(&wedge(2.0, 6.0, 100f64.to_radians(), 370f64.to_radians()), 1, v(0.0, 0.5 * (up - 2.0), 0.0));
}

#[test]
fn an_outline_on_a_cylinder() {
    // On a cylinder of 20 mm: an arc that leans out to the right, closed by a slanted chord on the left. Its box ends
    // on the right and above where the arc turns back, on the left at its upper end and below at its lower one.
    let (count, rings) = (200u32, 10u32);
    let arc = |i: u32| (-PI / 3.0 + (PI / 3.0 + FRAC_PI_2) * f64::from(i) / f64::from(count)).sin_cos();
    let mut outline: Vec<(f64, f64)> = (0..=count).map(arc).map(|(sin, cos)| (0.2 * cos, 3.0 * sin)).collect();
    let ((u, v0), (u1, v1)) = (outline[count as usize], outline[0]);
    let chord = |i: u32| (u + (u1 - u) * f64::from(i) / 40.0, v0 + (v1 - v0) * f64::from(i) / 40.0);
    outline.extend((1..40).map(chord));
    let around = outline.len() as u32;
    let (middle_u, middle_v) = (0.1, 0.0);
    for turned in [0.0, 3.1] {
        let place = |u: f64, height: f64| v(20.0 * (u + turned).cos(), 20.0 * (u + turned).sin(), height);
        let mut points = vec![place(middle_u, middle_v)];
        for ring in 1..=rings {
            let part = f64::from(ring) / f64::from(rings);
            let at = |&(u, v): &(f64, f64)| place(middle_u + (u - middle_u) * part, middle_v + (v - middle_v) * part);
            points.extend(outline.iter().map(at));
        }
        let mut triangles: Vec<[u32; 3]> = (0..around).map(|i| [0, 1 + i, 1 + (i + 1) % around]).collect();
        for ring in 1..rings {
            let (inner, outer) = (1 + (ring - 1) * around, 1 + ring * around);
            for i in 0..around {
                let j = (i + 1) % around;
                triangles.extend([[inner + i, outer + i, outer + j], [inner + i, outer + j, inner + j]]);
            }
        }
        let surfaces = vec![0; triangles.len()];
        let mesh = Mesh { points, triangles, surfaces };
        let model = Model::new(vec![cylinder(Vec3::ZERO, Vec3::Z, 20.0)], mesh).open();
        let found = points_of_one(&model);
        let wanted = place(0.1, 1.5 * (1.0 - 0.75f64.sqrt()));
        assert!(close(found, wanted, 1e-5), "{found:?} instead of {wanted:?}");
    }
}

fn points_of_one(model: &Model) -> Vec3 {
    points(model, 0).remove(0).unwrap()
}

#[test]
fn faces_on_splines() {
    // A ball without edges, whose seam lies at the angle 0.3: opposite of it, on the equator.
    let ball = spline(swept(0.0, 3.0, -FRAC_PI_2, FRAC_PI_2));
    let (sin, cos) = (0.3 + PI).sin_cos();
    let mut whole = zones(3.0, &[]);
    whole.shapes.surfaces[0] = ball.clone();
    // Cut at the equator, each half has one border and a pole.
    let mut halves = zones(3.0, &[0.0]);
    halves.shapes.surfaces = vec![ball.clone(), ball];
    let half = 0.5f64.sqrt() * 3.0;
    for by in places() {
        expect(&whole.at_place(&by), 0, by.point(v(3.0 * cos, 3.0 * sin, 0.0)));
        expect(&halves.at_place(&by), 0, by.point(v(half * cos, half * sin, -half)));
        expect(&halves.at_place(&by), 1, by.point(v(half * cos, half * sin, half)));
    }
}

#[test]
fn balls_and_rings() {
    for by in places() {
        // Opposite of the x axis: on the equator of a ball, and on the inside of a ring, half a turn around both ways.
        expect(&zones(3.0, &[]).at(&by), 0, by.point(v(-3.0, 0.0, 0.0)));
        expect(&ring(3.0, 1.0).at(&by), 0, by.point(v(-2.0, 0.0, 0.0)));
        // Half a right angle around the rounding of a rim.
        let out = 4.0 + 0.5f64.sqrt();
        expect(&rounded_bar(5.0, 4.0, 1.0, 0.0).at(&by), 3, by.point(v(-out, 0.0, 3.0 + 0.5f64.sqrt())));
    }
}

#[test]
fn a_foreign_face_is_refused() {
    let model = box_model(Vec3::ZERO, v(1.0, 1.0, 1.0));
    let t = model.topology();
    let foreign = point_on_face(&model.shapes, &model.body.mesh, &t, 6).unwrap_err();
    assert_eq!(foreign.fault, Fault::Broken);
}
