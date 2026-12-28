// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners with many faces, thin places and walls that meet.

use crate::parts::{Part, close, polygon, rectangle, v};
use crate::{face, hollow, refused, try_shell};
use body::{Body, Mesh, Shapes, cut};
use feature::{Axis, Extrude, OwnWall, Revolve, Shell, extrude, revolve};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// Four sides over a square from -10 to 10, 15 mm high.
fn pyramid() -> Part {
    let corners = [v(-10.0, -10.0, 0.0), v(10.0, -10.0, 0.0), v(10.0, 10.0, 0.0), v(-10.0, 10.0, 0.0)];
    let points = [corners.as_slice(), &[v(0.0, 0.0, 15.0)]].concat();
    let triangles = vec![[0, 2, 1], [0, 3, 2], [0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
    let mut shapes = Shapes::default();
    let mut surface = |[a, b, c]: [u32; 3]| {
        let [a, b, c] = [a, b, c].map(|i| points[i as usize]);
        let frame = Frame::new(a, (b - a).cross(c - a), b - a).expect("a plane");
        shapes.number(Surface::Plane { frame })
    };
    let surfaces = triangles.iter().map(|triangle| surface(*triangle)).collect();
    Part::new(shapes, Body { mesh: Mesh { points, triangles, surfaces }, solid: true })
}

#[test]
fn four_faces_at_a_tip() {
    let tent = pyramid();
    let bottom = face(&tent, 0.0, 0.0, 0.0);
    let shell = hollow(&tent, &[bottom], 1.0, 0.0);
    // The tip moves down by 1 mm over the cosine of the slope, and all sizes with it
    let down = (15.0f64 * 15.0 + 10.0 * 10.0).sqrt() / 10.0;
    let share = (15.0 - down) / 15.0;
    close(shell.volume(), 20.0 * 20.0 * 15.0 / 3.0 * (1.0 - share.powi(3)));
}

#[test]
fn a_tip_that_falls_apart_is_named() {
    let tent = pyramid();
    let [bottom, side] = [face(&tent, 0.0, 0.0, 0.0), face(&tent, 0.0, -5.0, 7.5)];
    let others = [OwnWall { face: side, inside: 1.5, outside: 0.0 }];
    let step = Shell { open: &[bottom], inside: 1.0, others: &others, ..Shell::default() };
    let text = try_shell(&tent, &step).err().expect("four faces without a common place").text;
    assert!(
        text.contains("corner that falls apart") && text.contains("4 faces") && text.contains("(0, 0, 15)"),
        "{text}"
    );
}

#[test]
fn a_tip_at_the_limit() {
    // The four moved faces may miss each other by 1e-7 mm. One of them moves by a hair less than that, and by more
    let tent = pyramid();
    let [bottom, side] = [face(&tent, 0.0, 0.0, 0.0), face(&tent, 0.0, -5.0, 7.5)];
    let share = (15.0 - 325f64.sqrt() / 10.0) / 15.0;
    for (more, fits) in [(0.0, true), (0.9e-7, true), (1.1e-7, false), (2e-7, false), (1e-6, false), (1e-5, false)] {
        let others = [OwnWall { face: side, inside: 1.0 + more, outside: 0.0 }];
        let step = Shell { open: &[bottom], inside: 1.0, others: &others, ..Shell::default() };
        match try_shell(&tent, &step) {
            Ok(shell) if fits => close(shell.volume(), 20.0 * 20.0 * 15.0 / 3.0 * (1.0 - share.powi(3))),
            Err(error) if !fits => assert!(error.text.contains("corner that falls apart"), "{more}: {error}"),
            Ok(_) => panic!("{more} mm more made a body"),
            Err(error) => panic!("{more}: {error}"),
        }
    }
}

#[test]
fn a_pocket_whose_tip_comes_close_to_the_floor() {
    // A drum with the radius 20 and the height 20. A pocket in its top is a cone of 90 degrees with its tip at `tip`
    let drum = |tip: f64| {
        let mut shapes = Shapes::default();
        let border = polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (20.0 - tip, 20.0), (0.0, tip)]);
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        let step = Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
        let body = revolve(&mut shapes, &step).unwrap();
        Part::new(shapes, body)
    };
    // Behind a wall of 2 mm the tip lies 2 √2 mm lower, and the floor 2 mm higher
    let least = 2.0 + 8f64.sqrt();
    let volume = |tip: f64| {
        let cone = |high: f64| PI / 3.0 * high.powi(3);
        let whole = PI * 400.0 * 20.0 - cone(20.0 - tip);
        whole - (PI * 324.0 * 16.0 - cone(18.0 - tip + 8f64.sqrt()))
    };
    close(hollow(&drum(5.0), &[], 2.0, 0.0).volume(), volume(5.0));
    close(hollow(&drum(least + 1e-3), &[], 2.0, 0.0).volume(), volume(least + 1e-3));
    for tip in [least + 1e-7, least, least - 1e-7] {
        right_or_named(&drum(tip), &[], 2.0, 0.0, volume(tip));
    }
    for tip in [least - 1e-3, 4.8, 4.0] {
        let text = refused(&drum(tip), &[], 2.0, 0.0);
        assert!(text.contains("a cone") && text.contains("mm"), "{tip}: {text}");
    }
}

/// 40 x 40 x 20 mm with a groove of 90 degrees along x in its top, 6 mm beside the middle and `deep` mm deep, and one
/// along y in its bottom, 7 mm beside the middle.
fn crossed_grooves(deep: f64) -> Part {
    let mut block = Part::prism(&[rectangle(40.0, 40.0)], 0.0, 20.0);
    let shapes = &mut block.shapes;
    let mut groove = |place: Frame| {
        let border = polygon(&[(-deep - 1.0, 1.0), (0.0, -deep), (deep + 1.0, 1.0)]);
        let step = Extrude { place, borders: &[border], start: -30.0, end: 30.0, taper: [0.0; 2], solid: true };
        extrude(shapes, &step).unwrap()
    };
    let top = groove(Frame { origin: v(0.0, 6.0, 20.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X });
    let bottom = groove(Frame { origin: v(7.0, 0.0, 0.0), x: Vec3::X, y: -Vec3::Z, z: Vec3::Y });
    let body = cut(shapes, &block.body, &[&top, &bottom]).unwrap();
    Part::new(block.shapes, body)
}

#[test]
fn grooves_whose_walls_cross_in_the_middle() {
    // Behind a wall of 2 mm each ridge lies 2 √2 mm farther in, so 4 √2 mm have to be left between them
    let least = (20.0 - 32f64.sqrt()) / 2.0;
    let volume = |deep: f64| {
        let inner = deep - 2.0 + 8f64.sqrt();
        40.0 * 40.0 * 20.0 - 2.0 * 40.0 * deep * deep - (36.0 * 36.0 * 16.0 - 2.0 * 36.0 * inner * inner)
    };
    for deep in [5.0, least - 1e-3] {
        close(hollow(&crossed_grooves(deep), &[], 2.0, 0.0).volume(), volume(deep));
    }
    for deep in [least - 1e-7, least, least + 1e-7] {
        right_or_named(&crossed_grooves(deep), &[], 2.0, 0.0, volume(deep));
    }
    for deep in [least + 1e-3, 7.5, 7.9, 8.5, 9.5] {
        let text = refused(&crossed_grooves(deep), &[], 2.0, 0.0);
        assert!(text.contains("face ") && text.contains("mm"), "{deep}: {text}");
    }
}

/// A shell close to a limit is right or refused with the name of a face.
fn right_or_named(part: &Part, open: &[u32], inside: f64, outside: f64, volume: f64) {
    match try_shell(part, &Shell { open, inside, outside, ..Shell::default() }) {
        Ok(shell) => close(shell.volume(), volume),
        Err(error) => assert!(error.text.contains("face ") && error.text.contains("mm"), "{error}"),
    }
}

#[test]
fn a_neck_thinner_than_two_walls_is_named() {
    // Two blocks of 20 x 20 with a neck 5 mm wide between them
    let neck = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 7.5),
        (40.0, 7.5),
        (40.0, 0.0),
        (60.0, 0.0),
        (60.0, 20.0),
        (40.0, 20.0),
        (40.0, 12.5),
        (20.0, 12.5),
        (20.0, 20.0),
        (0.0, 20.0),
    ];
    let part = Part::prism(&[polygon(&neck)], 0.0, 30.0);
    let top = face(&part, 10.0, 10.0, 30.0);
    let shell = hollow(&part, &[top], 2.0, 0.0);
    close(shell.volume(), (2.0 * 400.0 + 100.0) * 30.0 - (2.0 * 256.0 + 24.0) * 28.0);
    // Between the walls only 2e-7 mm are left
    right_or_named(&part, &[top], 2.5 - 1e-7, 0.0, (2.0 * 400.0 + 100.0) * 30.0 - 2.0 * 225.0 * 27.5);
    for inside in [2.5, 2.5 + 1e-7, 3.0] {
        let text = refused(&part, &[top], inside, 0.0);
        assert!(text.contains("face ") && text.contains("mm"), "{inside}: {text}");
    }
}

#[test]
fn a_slot_that_the_walls_would_close_is_named() {
    let slot =
        [(0.0, 0.0), (23.0, 0.0), (23.0, 20.0), (13.0, 20.0), (13.0, 5.0), (10.0, 5.0), (10.0, 20.0), (0.0, 20.0)];
    let part = Part::prism(&[polygon(&slot)], 0.0, 30.0);
    let top = face(&part, 5.0, 10.0, 30.0);
    let shell = hollow(&part, &[top], 0.0, 1.0);
    close(shell.volume(), (25.0 * 22.0 - 1.0 * 15.0) * 31.0 - (23.0 * 20.0 - 3.0 * 15.0) * 30.0);
    let closed = (26.0 * 23.0) * 31.5 - (23.0 * 20.0 - 3.0 * 15.0) * 30.0;
    right_or_named(&part, &[top], 0.0, 1.5 - 1e-7, closed);
    for outside in [1.5, 1.5 + 1e-7, 2.0] {
        let text = refused(&part, &[top], 0.0, outside);
        assert!(text.contains("face ") && text.contains("mm"), "{outside}: {text}");
    }
}

#[test]
fn a_step_of_the_height_of_the_wall() {
    // The upper level moves into the plane of the lower one, and nothing is left of the face between them
    let step = [(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (20.0, 10.0), (20.0, 12.0), (0.0, 12.0)];
    let part = Part::prism(&[polygon(&step)], 0.0, 30.0);
    let lower = face(&part, 30.0, 10.0, 15.0);
    let text = refused(&part, &[lower], 2.0, 0.0);
    assert!(text.contains("vanishes") && text.contains("face "), "{text}");
}

#[test]
fn no_wall_is_left_beside_walls_that_eat_everything() {
    let block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let top = face(&block, 0.0, 0.0, 20.0);
    for inside in [15.0 - 1e-7, 15.0, 15.0 + 1e-7, 16.0, 30.0] {
        let text = refused(&block, &[top], inside, 0.0);
        assert!(text.contains("vanishes") && text.contains("face "), "{inside}: {text}");
    }
}
