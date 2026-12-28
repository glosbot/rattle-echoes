// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::models::*;
use crate::shapes::*;
use body::{Body, Mesh, Shapes, Topology};
use geom::Curve;
use num::{Error, Matrix, Vec3};
use std::f64::consts::PI;

#[test]
fn a_box_has_six_faces_twelve_edges_and_eight_corners() {
    for (min, max) in [
        (v(0.0, 0.0, 0.0), v(2.0, 3.0, 4.0)),
        (v(0.0, 0.0, 0.0), v(2e-3, 3e-3, 4e-3)),
        (v(-1e4, -2e4, -3e4), v(1e4, 1e4, 1e4)),
    ] {
        for by in places() {
            let size = max - min;
            let t = box_model(min, max).at(&by).topology();
            let same = 1e-12 * (by.origin.length() + size.length());
            assert_eq!(counts(&t), [6, 12, 8]);
            let areas = [size.x * size.z, size.y * size.z, size.x * size.z, size.y * size.z, size.x * size.y];
            for (i, face) in t.faces.iter().enumerate() {
                assert_eq!((face.surface, face.reversed, face.triangles.len()), (i as u32, false, 2));
                assert_eq!((face.loops.len(), face.loops[0].edges.len()), (1, 4));
                assert!((face.area - areas[i.min(4)]).abs() < same * size.length());
            }
            let middle = (min + max) * 0.5;
            assert!(close(t.faces[5].centre, by.point(v(middle.x, middle.y, max.z)), same));
            // The front meets the right side in an upright edge. The front lies on the left of the way up.
            let [edge] = between(&t, 0, 1)[..] else { panic!() };
            assert_eq!(edge.faces, [0, 1]);
            assert!((edge.length - size.z).abs() < same);
            let ends = edge.corners.unwrap().map(|corner| t.corners[corner as usize]);
            let up = if t.faces[0].loops[0].edges.iter().any(|&(e, back)| t.edges[e as usize] == *edge && !back) {
                0
            } else {
                1
            };
            assert!(close(ends[up], by.point(v(max.x, min.y, min.z)), same), "{ends:?}");
            assert!(close(ends[1 - up], by.point(max - Vec3::Y * size.y), same));
            let Curve::Line { direction, .. } = edge.curve.curve else { panic!("{edge:?}") };
            assert!(close(direction, by.z, 1e-9));
            let lengths: f64 = t.edges.iter().map(|edge| edge.length).sum();
            assert!((lengths - 4.0 * (size.x + size.y + size.z)).abs() < 10.0 * same);
        }
    }
}

#[test]
fn a_block_with_a_round_hole() {
    for by in places() {
        let t = drilled_block(5.0, 2.0, 0.0, 4.0).at(&by).topology();
        assert_eq!(counts(&t), [7, 14, 8]);
        for (surface, height) in [(5, 0.0), (6, 4.0)] {
            let face = &t.faces[face_on(&t, surface) as usize];
            // All planes point up, so the bottom of the body lies against its plane.
            assert_eq!(face.reversed, surface == 5);
            let loops: Vec<(bool, usize)> = face.loops.iter().map(|own| (own.outer, own.edges.len())).collect();
            assert_eq!(loops, [(true, 4), (false, 1)]);
            about(face.area, 100.0 - 4.0 * PI);
            assert!(close(face.centre, by.point(v(0.0, 0.0, height)), 1e-9));
            let [rim] = between(&t, 4, surface)[..] else { panic!() };
            let (centre, axis, radius) = circle_of(rim);
            assert!(close(centre, by.point(v(0.0, 0.0, height)), 1e-9) && (radius - 2.0).abs() < 1e-9);
            assert!((axis.dot(by.z).abs() - 1.0).abs() < 1e-12);
            assert!((rim.length - 4.0 * PI).abs() < 1e-9 && rim.corners.is_none());
        }
        // The body lies outside of the cylinder. Its two rims have no inside.
        let hole = &t.faces[face_on(&t, 4) as usize];
        assert!(hole.reversed);
        assert_eq!(hole.loops.iter().map(|own| own.outer).collect::<Vec<bool>>(), [true, true]);
        about(hole.area, 16.0 * PI);
        assert!(close(hole.centre, by.point(v(0.0, 0.0, 2.0)), 1e-9));
    }
}

#[test]
fn round_bars_of_all_sizes() {
    for (radius, height, far) in
        [(5.0, 10.0, 0.0), (0.4, 3.0, 1e4), (1e-3, 1e-2, 0.0), (900.0, 5.0, 0.0), (0.5, 2e3, 0.0)]
    {
        let by = Matrix { origin: v(far, far, -far), ..turn(v(1.0, -2.0, 0.7), 0.8) };
        let t = round_bar(radius, 0.0, height).at(&by).topology();
        assert_eq!(counts(&t), [3, 2, 0]);
        let same = 1e-11 * (radius + height + far);
        // What is left out of an area goes with the fourth power of the step. The smallest bar has 16 sides only.
        let left = 0.01 * (2.0 * PI / sides(radius) as f64).powi(4);
        for (surface, z) in [(1, 0.0), (2, height)] {
            let [rim] = between(&t, 0, surface)[..] else { panic!() };
            let (centre, _, r) = circle_of(rim);
            assert!((r - radius).abs() < same && close(centre, by.point(v(0.0, 0.0, z)), same), "{rim:?}");
            let disc = &t.faces[face_on(&t, surface) as usize];
            let disc = disc.area / (PI * radius * radius);
            assert!((disc - 1.0).abs() < left, "{disc}");
        }
        let side = &t.faces[face_on(&t, 0) as usize];
        let part = side.area / (2.0 * PI * radius * height);
        assert!((part - 1.0).abs() < left, "{part}");
        assert!(!side.reversed);
    }
}

#[test]
fn cones_with_and_without_a_tip() {
    for by in places() {
        let t = cone(3.0, 0.0, 4.0).at(&by).topology();
        // Nothing but the cone meets at the tip, so it is no corner.
        assert_eq!(counts(&t), [2, 1, 0]);
        let side = &t.faces[face_on(&t, 0) as usize];
        // Close to the tip three places say less than elsewhere.
        assert!((side.area / (15.0 * PI) - 1.0).abs() < 1e-5, "{}", side.area);
        assert!(close(side.centre, by.point(v(0.0, 0.0, 4.0 / 3.0)), 3e-5), "{side:?}");
        assert_eq!(side.loops.len(), 1);
        let t = cone(3.0, 6.0, 4.0).at(&by).topology();
        assert_eq!(counts(&t), [3, 2, 0]);
        let side = &t.faces[face_on(&t, 0) as usize];
        about(side.area, 45.0 * PI);
        assert!(side.loops.iter().all(|own| own.outer));
        let radius = |surface: u32| circle_of(between(&t, 0, surface)[0]).2;
        assert!((radius(1) - 3.0).abs() < 1e-8 && (radius(2) - 6.0).abs() < 1e-8);
    }
}

#[test]
fn balls_and_rings_have_no_edges() {
    let t = zones(6.0, &[]).at(&places()[2]).topology();
    assert_eq!((counts(&t), t.faces[0].loops.len()), ([1, 0, 0], 0));
    about(t.faces[0].area, 144.0 * PI);
    let t = ring(5.0, 2.0).at(&places()[1]).topology();
    assert_eq!((counts(&t), t.faces[0].loops.len()), ([1, 0, 0], 0));
    about(t.faces[0].area, 40.0 * PI * PI);
}

#[test]
fn a_belt_of_a_ball_has_one_outer_loop() {
    // The zones touch each other everywhere, so the circles come from the mesh points alone.
    for (from, to) in [(-3.0, 4.0), (-4.0, 3.0)] {
        let t = zones(5.0, &[from, to]).topology();
        assert_eq!(counts(&t), [3, 2, 0]);
        // Zones have the area of the cylinder around them.
        for (zone, height) in [(0, from + 5.0), (1, to - from), (2, 5.0 - to)] {
            let area = t.faces[face_on(&t, zone) as usize].area;
            about(area, 10.0 * PI * height);
        }
        // The longer circle is the outer one, whether it is the upper or the lower.
        let belt = &t.faces[face_on(&t, 1) as usize];
        let length = |i: usize| t.edges[belt.loops[i].edges[0].0 as usize].length;
        assert!((length(0) - 8.0 * PI).abs() < 1e-8 && (length(1) - 6.0 * PI).abs() < 1e-8);
        assert_eq!([belt.loops[0].outer, belt.loops[1].outer], [true, false]);
    }
}

#[test]
fn a_rounded_rim_touches_its_neighbours() {
    for by in places() {
        let t = rounded_bar(5.0, 8.0, 1.0, 0.0).at(&by).topology();
        assert_eq!(counts(&t), [4, 3, 0]);
        for (surface, radius, height) in [(0, 5.0, 7.0), (2, 4.0, 8.0)] {
            let [edge] = between(&t, 3, surface)[..] else { panic!() };
            let (centre, _, r) = circle_of(edge);
            assert!((r - radius).abs() < 1e-8 && close(centre, by.point(v(0.0, 0.0, height)), 1e-8), "{edge:?}");
        }
        // A quarter of a tube: 2π times the way of its centre of gravity.
        let area = 2.0 * PI * (4.0 * PI / 2.0 + 1.0);
        let rounding = t.faces[face_on(&t, 3) as usize].area;
        about(rounding, area);
    }
}

#[test]
fn a_stored_border_counts_more_than_the_mesh() {
    // The mesh points lie 0.0015 mm beside the border between the rounding and the top, all to the outside.
    let topology = |model: &Model| body::topology(&model.shapes, &model.body).unwrap();
    let radius = |model: Model| circle_of(between(&topology(&model), 2, 3)[0]).2;
    let bar = || rounded_bar(5.0, 8.0, 1.0, 0.0015);
    assert!((radius(bar()) - 4.0015).abs() < 1e-6);
    let border = |radius: f64, height: f64| {
        let frame = geom::Frame { origin: v(0.0, 0.0, height), ..geom::Frame::WORLD };
        Curve::Circle { frame, radius }
    };
    let stored = bar().with_border([2, 3], border(3.0, 8.0)).with_border([2, 3], border(4.0, 8.0));
    assert_eq!(radius(stored), 4.0);
    // One that belongs to other surfaces does not count.
    assert!((radius(bar().with_border([0, 3], border(4.0, 8.0))) - 4.0015).abs() < 1e-6);
}

#[test]
fn a_slanted_cut_is_an_ellipse() {
    for by in places() {
        for slope in [0.75, -0.2] {
            let t = slanted_bar(2.0, 5.0, slope).at(&by).topology();
            assert_eq!(counts(&t), [3, 2, 0]);
            let [edge] = between(&t, 0, 2)[..] else { panic!() };
            let Curve::Ellipse { frame, major, minor } = &edge.curve.curve else { panic!("{edge:?}") };
            let long = 2.0 * (1.0 + slope * slope).sqrt();
            assert!((major - long).abs() < 1e-9 && (minor - 2.0).abs() < 1e-9, "{edge:?}");
            assert!(close(frame.origin, by.point(v(0.0, 0.0, 5.0)), 1e-9));
            let length = around(|t| (long * t.sin()).hypot(2.0 * t.cos()));
            assert!((edge.length - length).abs() < 1e-6, "{} instead of {length}", edge.length);
            let top = &t.faces[face_on(&t, 2) as usize];
            about(top.area, 2.0 * PI * long);
        }
    }
}

#[test]
fn equal_bars_that_cross_meet_in_ellipses() {
    for by in places() {
        for radius in [2.0, 40.0] {
            // The mesh points lie a little beside the edges, except where all four meet.
            let mut model = crossing(radius);
            for (i, p) in model.body.mesh.points.iter_mut().enumerate().filter(|(_, p)| p.z.abs() < radius) {
                p.x += if i % 3 == 0 { 0.0008 } else { -0.0004 };
            }
            let t = model.at(&by).topology();
            assert_eq!(counts(&t), [4, 4, 2]);
            let long = 2f64.sqrt();
            let half = radius * around(|t| (long * t.sin()).hypot(t.cos())) / 2.0;
            for edge in &t.edges {
                let Curve::Ellipse { major, minor, .. } = &edge.curve.curve else { panic!("{edge:?}") };
                assert!((major - long * radius).abs() < 1e-8 && (minor - radius).abs() < 1e-8, "{edge:?}");
                assert!((edge.length - half).abs() < 1e-6 * radius, "{} instead of {half}", edge.length);
            }
            for face in &t.faces {
                about(face.area, 4.0 * radius * radius);
            }
        }
    }
}

#[test]
fn unequal_bars_meet_in_a_spline() {
    let (r, large) = (2.0, 5.0);
    let top = |angle: f64| (large * large - (r * angle.cos()).powi(2)).sqrt();
    for by in places() {
        let model = post(r, large).at(&by);
        let t = model.topology();
        assert_eq!(counts(&t), [3, 2, 0]);
        let [edge] = between(&t, 0, 2)[..] else { panic!() };
        let length = around(|a| r.hypot(r * r * a.cos() * a.sin() / top(a)));
        assert!((edge.length - length).abs() < 1e-6, "{} instead of {length}", edge.length);
        about(t.faces[face_on(&t, 0) as usize].area, around(|a| r * top(a)));
        // Its nodes lie on both cylinders, and it closes.
        let Curve::Spline(spline) = &edge.curve.curve else { panic!("{edge:?}") };
        let count = spline.points.len();
        assert_eq!((spline.degree, spline.knots.len(), edge.curve.start), (3, count + 4, 0.0));
        assert_eq!(edge.curve.end, spline.knots[count]);
        assert!(close(spline.points[0], spline.points[count - 1], 1e-9));
        for node in spline.points.iter().step_by(3) {
            for surface in [0, 2] {
                assert!(model.shapes.surfaces[surface].nearest(*node).distance.abs() < 1e-9);
            }
        }
        // Between the nodes, the pieces are Bézier curves; their middles are as good as on both cylinders.
        for p in spline.points.windows(4).step_by(3) {
            let middle = (p[0] + (p[1] + p[2]) * 3.0 + p[3]) * 0.125;
            for surface in [0, 2] {
                assert!(model.shapes.surfaces[surface].nearest(middle).distance.abs() < 1e-6);
            }
        }
    }
}

#[test]
fn half_a_side_is_a_face_of_its_own() {
    // Two surfaces with different numbers on the same cylinder: their borders are straight, their rims half circles.
    let mut model = round_bar(3.0, 0.0, 5.0);
    let half = sides(3.0) as u32 / 2;
    let own: Vec<usize> = (0..model.body.mesh.triangles.len()).filter(|&t| model.body.mesh.surfaces[t] == 0).collect();
    own[..half as usize * 2].iter().for_each(|&t| model.body.mesh.surfaces[t] = 3);
    model.shapes.surfaces.push(cylinder(v(0.0, 0.0, 7.0), -Vec3::Z, 3.0));
    let t = model.at(&places()[2]).topology();
    assert_eq!(counts(&t), [4, 6, 4]);
    let straight = between(&t, 0, 3);
    assert!(straight.len() == 2 && straight.iter().all(|edge| (edge.length - 5.0).abs() < 1e-9));
    for (side, end) in [(0, 1), (0, 2), (3, 1), (3, 2)] {
        let [rim] = between(&t, side, end)[..] else { panic!() };
        assert!((circle_of(rim).2 - 3.0).abs() < 1e-9 && (rim.length - 3.0 * PI).abs() < 1e-9, "{rim:?}");
    }
    for side in [0, 3] {
        let face = &t.faces[face_on(&t, side) as usize];
        assert_eq!((face.loops.len(), face.loops[0].edges.len()), (1, 4));
        about(face.area, 15.0 * PI);
    }
}

#[test]
fn a_window_in_a_round_side_is_a_hole() {
    // Rings at the heights 0, 1, 3, 4; a quarter of the middle one is a face of its own.
    let count = sides(2.0);
    let profile = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (2.0, 3.0), (2.0, 4.0), (0.0, 4.0)];
    let mesh = turned(&profile, &circle(1.0, count, 0.0), |k, i| match k {
        0 => 1,
        4 => 2,
        2 if i < count / 4 => 3,
        _ => 0,
    });
    let mut surfaces = round_bar(2.0, 0.0, 4.0).shapes.surfaces;
    surfaces.push(cylinder(Vec3::ZERO, Vec3::Z, 2.0));
    let t = Model::new(surfaces, mesh).at(&places()[1]).topology();
    let side = &t.faces[face_on(&t, 0) as usize];
    let loops: Vec<(bool, usize)> = side.loops.iter().map(|own| (own.outer, own.edges.len())).collect();
    assert_eq!(loops, [(true, 1), (true, 1), (false, 4)]);
    about(side.area, (16.0 - 2.0) * PI);
    let window = &t.faces[face_on(&t, 3) as usize];
    assert!(window.loops.len() == 1 && window.loops[0].outer);
    about(window.area, 2.0 * PI);
}

#[test]
fn one_surface_with_two_faces() {
    // The tops of both blocks lie on one plane, and so do their bottoms, fronts and backs.
    let (one, two) = (v(1.0, 1.0, 1.0), v(3.0, 0.0, 0.0));
    let mut right = block(two, v(5.0, 1.0, 1.0));
    right.surfaces.iter_mut().filter(|surface| **surface % 2 == 1 && **surface < 4).for_each(|surface| *surface += 5);
    let mut surfaces = planes(Vec3::ZERO, one);
    surfaces.extend([
        plane(one, Vec3::X),
        plane(one, Vec3::X),
        plane(two * (5.0 / 3.0), Vec3::X),
        plane(two, -Vec3::X),
        plane(two, -Vec3::X),
    ]);
    surfaces.swap(7, 8);
    surfaces[6] = plane(v(5.0, 0.0, 0.0), Vec3::X);
    surfaces[8] = plane(two, -Vec3::X);
    let t = Model::new(surfaces, together(&[block(Vec3::ZERO, one), right])).topology();
    assert_eq!(counts(&t), [12, 24, 16]);
    let tops: Vec<f64> = t.faces.iter().filter(|face| face.surface == 5).map(|face| face.area).collect();
    assert!(tops.len() == 2 && (tops[0] - 1.0).abs() < 1e-12 && (tops[1] - 2.0).abs() < 1e-12, "{tops:?}");
}

#[test]
fn a_hollow_has_faces_of_its_own() {
    let (low, high) = (v(1.0, 1.0, 1.0), v(3.0, 3.0, 4.0));
    let mut hollow = inside_out(block(low, high));
    hollow.surfaces.iter_mut().for_each(|surface| *surface += 6);
    let mut surfaces = planes(Vec3::ZERO, v(10.0, 10.0, 10.0));
    surfaces.extend(planes(low, high));
    let mesh = together(&[block(Vec3::ZERO, v(10.0, 10.0, 10.0)), hollow]);
    let t = Model::new(surfaces, mesh).topology();
    assert_eq!(counts(&t), [12, 24, 16]);
    // Inside, the planes point out of the hollow, which is into the body.
    assert!(t.faces.iter().all(|face| face.reversed == (face.surface >= 6)));
}

#[test]
fn open_sheets_have_free_borders() {
    let by = places()[2];
    // A rectangle whose one side has a point in its middle. It turns at four of its five points.
    let points = [v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(4.0, 0.0, 0.0), v(4.0, 3.0, 0.0), v(0.0, 3.0, 0.0)];
    let mesh = Mesh { points: points.to_vec(), triangles: vec![[0, 1, 4], [1, 2, 3], [1, 3, 4]], surfaces: vec![0; 3] };
    let t = Model::new(vec![plane(Vec3::ZERO, Vec3::Z)], mesh).open().at(&by).topology();
    assert_eq!((counts(&t), t.faces[0].loops.len()), ([1, 4, 4], 1));
    let mut lengths: Vec<f64> = t.edges.iter().map(|edge| edge.length).collect();
    lengths.sort_by(f64::total_cmp);
    for (length, wanted) in lengths.iter().zip([3.0, 3.0, 4.0, 4.0]) {
        assert!((length - wanted).abs() < 1e-9, "{lengths:?}");
    }
    assert!(t.edges.iter().all(|edge| edge.faces == [0]));
    // The round side of a bar alone, half of it, and a disc.
    let part = |keep: &dyn Fn(usize) -> bool| {
        let Model { shapes, body: Body { mesh, .. } } = round_bar(2.0, 0.0, 7.0);
        let kept: Vec<usize> = (0..mesh.triangles.len()).filter(|&t| keep(t)).collect();
        let mesh = Mesh {
            triangles: kept.iter().map(|&t| mesh.triangles[t]).collect(),
            surfaces: kept.iter().map(|&t| mesh.surfaces[t]).collect(),
            ..mesh
        };
        Model { shapes, body: Body { mesh, solid: false } }.at(&by).topology()
    };
    let count = sides(2.0);
    let tube = part(&|t| (count..3 * count).contains(&t));
    assert_eq!((counts(&tube), tube.faces[0].loops.len()), ([1, 2, 0], 2));
    assert!(tube.edges.iter().all(|edge| (circle_of(edge).2 - 2.0).abs() < 1e-9));
    about(tube.faces[0].area, 28.0 * PI);
    let half = part(&|t| (count..2 * count).contains(&t));
    assert_eq!(counts(&half), [1, 4, 4]);
    let mut lengths: Vec<f64> = half.edges.iter().map(|edge| edge.length).collect();
    lengths.sort_by(f64::total_cmp);
    assert!((lengths[0] - 2.0 * PI).abs() < 1e-9 && (lengths[3] - 7.0).abs() < 1e-9, "{lengths:?}");
    let disc = part(&|t| t < count);
    assert_eq!(counts(&disc), [1, 1, 0]);
    assert!((circle_of(&disc.edges[0]).2 - 2.0).abs() < 1e-9);
    about(disc.faces[0].area, 4.0 * PI);
}

#[test]
fn a_folded_sheet() {
    // Two rectangles, 4 by 3 and 5 by 3, that meet at a slope. The mesh misses the fold by a little.
    let fold = v(0.0006, 0.0, -0.0008);
    let points =
        vec![v(-4.0, 0.0, 0.0), fold, fold + v(0.0, 3.0, 0.0), v(-4.0, 3.0, 0.0), v(4.0, 0.0, 3.0), v(4.0, 3.0, 3.0)];
    let triangles = vec![[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]];
    let surfaces = vec![plane(Vec3::ZERO, Vec3::Z), plane(Vec3::ZERO, v(-3.0, 0.0, 4.0))];
    for by in places() {
        let mesh = Mesh { points: points.clone(), triangles: triangles.clone(), surfaces: vec![0, 0, 1, 1] };
        let t = Model::new(surfaces.clone(), mesh).open().at(&by).topology();
        assert_eq!(counts(&t), [2, 7, 6]);
        let mut lengths: Vec<f64> = t.edges.iter().map(|edge| edge.length).collect();
        lengths.sort_by(f64::total_cmp);
        for (length, wanted) in lengths.iter().zip([3.0, 3.0, 3.0, 4.0, 4.0, 5.0, 5.0]) {
            assert!((length - wanted).abs() < 1e-8, "{lengths:?}");
        }
        about(t.faces[0].area, 12.0);
        about(t.faces[1].area, 15.0);
    }
}

#[test]
fn the_order_depends_on_the_body_alone() {
    let model = drilled_block(5.0, 2.0, 0.0, 4.0);
    let wanted = model.topology();
    // The same body in a design with other surfaces, where every surface has another number.
    let other = [9, 4, 7, 0, 3, 8, 1];
    let mut surfaces = vec![plane(v(77.0, 0.0, 0.0), v(1.0, 1.0, 1.0)); 10];
    for (surface, number) in model.shapes.surfaces.iter().zip(other) {
        surfaces[number as usize] = surface.clone();
    }
    let mut mesh = model.body.mesh.clone();
    mesh.surfaces.iter_mut().for_each(|surface| *surface = other[*surface as usize]);
    let mut t = Model::new(surfaces, mesh).topology();
    for face in &mut t.faces {
        face.surface = other.iter().position(|&number| number == face.surface).unwrap() as u32;
    }
    assert_eq!(t, wanted);
}

#[test]
fn an_empty_body_has_no_faces() {
    let empty = Body { mesh: Mesh::default(), solid: true };
    assert_eq!(body::topology(&Shapes::default(), &empty), Ok(Topology::default()));
}

#[test]
fn faces_that_are_not_on_their_surfaces_are_refused() {
    let mut model = round_bar(2.0, 0.0, 4.0);
    model.shapes.surfaces[0] = cylinder(Vec3::ZERO, Vec3::Z, 2.02);
    let Err(Error { text, .. }) = body::topology(&model.shapes, &model.body) else { panic!() };
    assert!(text.contains("away from the surface that it should lie on"), "{text}");
    model.shapes.surfaces.truncate(2);
    let missing = Error::broken("the body names surface 2, which the design does not have");
    assert_eq!(body::topology(&model.shapes, &model.body), Err(missing));
}

/// A bar over what lies between two circles of almost the same size through the same two points. It is 0.0005 mm wide, and
/// the long facets of the outer circle lie up to 0.003 mm inside, so beyond the short ones of the inner circle.
#[test]
fn a_strip_narrower_than_its_facets_looks_where_its_edges_say() {
    let radii = [10.1002, 10.0f64];
    let middles = radii.map(|radius| -(radius * radius - 1.0).sqrt());
    let at = |k: usize, x: f64| v(x, middles[k] + (radii[k] * radii[k] - x * x).sqrt(), 0.0);
    let row = |k: usize, steps: u32| (0..=steps).map(move |i| at(k, f64::from(2 * i) / f64::from(steps) - 1.0));
    // The points 0 to 8 on the inner circle, then those between its ends on the outer one
    let mut base: Vec<Vec3> = row(0, 8).collect();
    base.extend(row(1, 4).skip(1).take(3));
    let outer = [0, 9, 10, 11, 8];
    let count = base.len() as u32;
    let mut mesh = Mesh::default();
    mesh.points = base.iter().copied().chain(base.iter().map(|&p| p + Vec3::Z)).collect();
    let mut add = |[a, b, c]: [u32; 3], surface: u32| {
        if a != b && b != c && c != a {
            mesh.triangles.push([a, b, c]);
            mesh.surfaces.push(surface);
        }
    };
    let mut lids = Vec::new();
    for j in 0..4u32 {
        let (left, right) = (outer[j as usize], outer[j as usize + 1]);
        let [from, middle, to] = [2 * j, 2 * j + 1, 2 * j + 2];
        lids.extend([[from, middle, left], [middle, right, left], [middle, to, right]]);
        for (a, b, surface) in [(from, middle, 2), (middle, to, 2), (right, left, 3)] {
            add([a, b, b + count], surface);
            add([a, b + count, a + count], surface);
        }
    }
    for [a, b, c] in lids {
        add([c, b, a], 0);
        add([a + count, b + count, c + count], 1);
    }
    let round = |k: usize| cylinder(v(0.0, middles[k], 0.0), Vec3::Z, radii[k]);
    let surfaces = vec![plane(Vec3::ZERO, Vec3::Z), plane(Vec3::Z, Vec3::Z), round(0), round(1)];
    let model = Model::new(surfaces, mesh);
    let t = body::topology(&model.shapes, &model.body).unwrap();
    assert_eq!(counts(&t), [4, 6, 4]);
    let under = |radius: f64| radius * radius * (1.0 / radius).asin() - (radius * radius - 1.0).sqrt();
    let area = under(radii[1]) - under(radii[0]);
    for (surface, reversed) in [(0, true), (1, false), (2, true), (3, false)] {
        assert_eq!(t.faces[face_on(&t, surface) as usize].reversed, reversed, "surface {surface}");
    }
    for surface in [0, 1] {
        let face = &t.faces[face_on(&t, surface) as usize];
        assert!((face.area / area - 1.0).abs() < 1e-2, "{} instead of {area}", face.area);
    }
}
