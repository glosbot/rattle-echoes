// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners with many faces, thin places and walls that meet.

use crate::parts::{Part, arc, close, polygon, rectangle, sum, v};
use crate::{face, hollow, refused, try_shell};
use body::{Body, Border, Mesh, Shapes, cut, intersect};
use feature::{Axis, Extrude, OwnWall, Revolve, Shell, extrude, revolve};
use geom::{Curve, Frame, Segment, Surface};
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

/// The room in the pyramid behind walls of 1 mm and one of `own` mm: over the floor each level is a rectangle.
fn room(own: f64) -> f64 {
    let down = |wall: f64| wall * 325f64.sqrt() / 15.0;
    let half = |z: f64| 10.0 * (1.0 - z / 15.0);
    let long = |z: f64| 2.0 * (half(z) - down(1.0));
    let wide = |z: f64| 2.0 * half(z) - down(1.0) - down(own);
    // The thicker wall is at one of the long sides of the ridge; up to there the levels are a square function of z
    let top = 15.0 * (1.0 - (down(1.0) + down(own)) / 20.0);
    top / 6.0 * (long(0.0) * wide(0.0) + 4.0 * long(top / 2.0) * wide(top / 2.0) + long(top) * wide(top))
}

#[test]
fn a_tip_that_falls_apart_becomes_a_ridge() {
    let tent = pyramid();
    let [bottom, side] = [face(&tent, 0.0, 0.0, 0.0), face(&tent, 0.0, -5.0, 7.5)];
    for own in [1.001, 1.5, 4.0] {
        let others = [OwnWall { face: side, inside: own, outside: 0.0 }];
        let step = Shell { open: &[bottom], inside: 1.0, others: &others, ..Shell::default() };
        close(try_shell(&tent, &step).expect("a ridge").volume(), 2000.0 - room(own));
    }
}

#[test]
fn a_tip_at_the_limit() {
    // The four moved faces may miss each other by 1e-7 mm. One of them moves by a hair less than that, and by more: a
    // ridge that is shorter than what counts as one place is refused
    let tent = pyramid();
    let [bottom, side] = [face(&tent, 0.0, 0.0, 0.0), face(&tent, 0.0, -5.0, 7.5)];
    for (more, fits) in [(0.0, true), (0.9e-7, true), (1.1e-7, false), (2e-7, false), (1e-5, true), (1e-3, true)] {
        let others = [OwnWall { face: side, inside: 1.0 + more, outside: 0.0 }];
        let step = Shell { open: &[bottom], inside: 1.0, others: &others, ..Shell::default() };
        match try_shell(&tent, &step) {
            Ok(shell) if fits => close(shell.volume(), 2000.0 - room(1.0 + more)),
            Err(error) if !fits => assert!(error.text.contains("vanishes") && error.text.contains("face 1"), "{error}"),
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

/// Half the width of a pointed arch at a height: an arc with the centre `beside` the middle on the other side, moved
/// inwards by a wall.
fn half(radius: f64, beside: f64, wall: f64, z: f64) -> f64 {
    ((radius - wall).powi(2) - z * z).sqrt() - beside
}

/// The arches of the two pairs of sides of a vault, radius and centre: both are 15 mm high.
const ARCHES: [(f64, f64); 2] = [(17.0, 8.0), (25.0, 20.0)];

/// Four round sides that meet in a tip. Its edges are splines, since the two pairs have different radii.
fn vault() -> Part {
    let mut shapes = Shapes::default();
    let arch = |(radius, beside): (f64, f64)| {
        let tip = (15.0f64).atan2(beside);
        let right = arc(-beside, 0.0, radius, 0.0, tip);
        let left = arc(beside, 0.0, radius, PI - tip, PI);
        let foot = radius - beside;
        let floor = Segment {
            curve: Curve::Line { origin: v(-foot, 0.0, 0.0), direction: Vec3::X },
            start: 0.0,
            end: 2.0 * foot,
        };
        vec![(0, right), (1, left), (2, floor)]
    };
    let places = [
        Frame { origin: v(0.0, 40.0, 0.0), x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) },
        Frame { origin: v(-40.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X },
    ];
    let [one, two] = [0, 1].map(|i| {
        let (place, borders) = (places[i], &[arch(ARCHES[i])]);
        extrude(&mut shapes, &Extrude { place, borders, start: 0.0, end: 80.0, taper: [0.0; 2], solid: true }).unwrap()
    });
    let body = intersect(&shapes, &one, &two).unwrap();
    Part::new(shapes, body)
}

/// The room behind walls on the four sides of the vault: each level is a rectangle.
fn under_the_vault(walls: [[f64; 2]; 2]) -> f64 {
    let wide = |i: usize, z: f64| walls[i].map(|wall| half(ARCHES[i].0, ARCHES[i].1, wall, z)).iter().sum::<f64>();
    let least = |z: f64| wide(0, z).min(wide(1, z));
    let (mut low, mut top) = (0.0, 15.0 + 1e-9);
    for _ in 0..80 {
        let middle = (low + top) / 2.0;
        if least(middle) > 0.0 { low = middle } else { top = middle }
    }
    sum(0.0, low, |z| wide(0, z) * wide(1, z))
}

/// The vault again, with its slanted edges stored as curves that run from the tip down.
fn vault_from_the_tip() -> Part {
    let vault = vault();
    let mut shapes = vault.shapes.clone();
    for edge in &vault.topology.edges {
        let Segment { curve: Curve::Spline(spline), start, end } = &edge.curve else { continue };
        let [one, two] = [0, 1].map(|i| vault.topology.faces[edge.faces[i] as usize].surface);
        let curve = Segment { curve: Curve::Spline(spline.reversed().into()), start: *start, end: *end };
        shapes.borders.push(Border { surfaces: [one.min(two), one.max(two)], curve });
    }
    Part::new(shapes, vault.body)
}

#[test]
fn a_tip_of_round_sides_falls_apart_whatever_way_its_edges_run() {
    let against = |part: &Part| part.topology.edges.iter().filter(|edge| edge.curve.end < edge.curve.start).count();
    let [vault, turned] = [vault(), vault_from_the_tip()];
    assert_eq!([against(&vault), against(&turned)], [0, 4], "edges that run against their curves");
    let whole = under_the_vault([[0.0; 2]; 2]);
    // One of the two walls across x, and one of those across y, is thicker than the others
    let height = |i: usize| (ARCHES[i].0.powi(2) - (3.0 + ARCHES[i].1).powi(2)).sqrt();
    for (i, x, y) in [(0, 3.0, 0.0), (0, -3.0, 0.0), (1, 0.0, 3.0), (1, 0.0, -3.0)] {
        let mut walls = [[1.0; 2]; 2];
        walls[i][0] = 1.5;
        for vault in [&vault, &turned] {
            close(vault.volume(), whole);
            let others = [OwnWall { face: face(vault, x, y, height(i)), inside: 1.5, outside: 0.0 }];
            let step = Shell { open: &[face(vault, 0.0, 0.0, 0.0)], inside: 1.0, others: &others, ..Shell::default() };
            close(try_shell(vault, &step).expect("a ridge").volume(), whole - under_the_vault(walls));
        }
    }
}
