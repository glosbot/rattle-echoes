// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes, cylinders, cones, balls and rings.

use crate::parts::{Part, circle, close, line, outline, polygon, rectangle, v};
use crate::{face, hollow, try_shell};
use body::Shapes;
use feature::{Axis, End, OwnWall, Revolve, Shell, cone, revolve, sphere, torus};
use geom::Frame;
use num::Vec3;
use std::f64::consts::{PI, TAU};

fn part(make: impl Fn(&mut Shapes) -> num::Result<body::Body>) -> Part {
    let mut shapes = Shapes::default();
    let body = make(&mut shapes).expect("a body");
    Part::new(shapes, body)
}

/// 40 x 30 x 20 mm, standing on z = 0.
fn block() -> Part {
    Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0)
}

#[test]
fn a_box_open_at_the_top() {
    let block = block();
    let top = face(&block, 0.0, 0.0, 20.0);
    let inwards = hollow(&block, &[top], 2.0, 0.0);
    close(inwards.volume(), 40.0 * 30.0 * 20.0 - 36.0 * 26.0 * 18.0);
    // Five outer faces, five inner ones and the rim
    assert_eq!(inwards.faces(), [11, 0, 0]);

    let outwards = hollow(&block, &[top], 0.0, 2.0);
    close(outwards.volume(), 44.0 * 34.0 * 22.0 - 40.0 * 30.0 * 20.0);
    assert_eq!(outwards.faces(), [11, 0, 0]);

    let both = hollow(&block, &[top], 1.0, 1.5);
    close(both.volume(), 43.0 * 33.0 * 21.5 - 38.0 * 28.0 * 19.0);
    let size = body::measure(&both.shapes, &both.body).expect("a size");
    assert!((size.low - v(-21.5, -16.5, -1.5)).length() < 1e-6 && (size.high - v(21.5, 16.5, 20.0)).length() < 1e-6);
}

#[test]
fn a_box_with_no_opening_and_with_two() {
    let block = block();
    let closed = hollow(&block, &[], 2.0, 0.0);
    close(closed.volume(), 40.0 * 30.0 * 20.0 - 36.0 * 26.0 * 16.0);
    assert_eq!(closed.faces(), [12, 0, 0]);

    let [top, bottom, side] =
        [(0.0, 0.0, 20.0), (0.0, 0.0, 0.0), (20.0, 0.0, 10.0)].map(|(x, y, z)| face(&block, x, y, z));
    let tube = hollow(&block, &[top, bottom], 2.0, 0.0);
    close(tube.volume(), (40.0 * 30.0 - 36.0 * 26.0) * 20.0);
    assert_eq!(tube.faces(), [10, 0, 0]);

    let corner = hollow(&block, &[top, side], 2.0, 0.0);
    close(corner.volume(), 40.0 * 30.0 * 20.0 - 38.0 * 26.0 * 18.0);
    assert_eq!(corner.faces(), [4 + 2 + 4, 0, 0]);
}

#[test]
fn a_box_with_a_thicker_floor_and_a_wall_outwards() {
    let block = block();
    let [top, bottom, side] =
        [(0.0, 0.0, 20.0), (0.0, 0.0, 0.0), (20.0, 0.0, 10.0)].map(|(x, y, z)| face(&block, x, y, z));
    let others =
        [OwnWall { face: bottom, inside: 5.0, outside: 0.0 }, OwnWall { face: side, inside: 0.5, outside: 3.0 }];
    let step = Shell { open: &[top], inside: 2.0, others: &others, ..Shell::default() };
    let shell = try_shell(&block, &step).expect("a shell");
    close(shell.volume(), 43.0 * 30.0 * 20.0 - 37.5 * 26.0 * 15.0);
}

#[test]
fn a_cylinder_open_at_the_top_and_around() {
    let rod = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0);
    let [top, side] = [face(&rod, 0.0, 0.0, 20.0), face(&rod, 10.0, 0.0, 10.0)];
    let cup = hollow(&rod, &[top], 1.5, 0.0);
    close(cup.volume(), PI * (100.0 * 20.0 - 8.5 * 8.5 * 18.5));
    // The floor on both skins and the rim
    assert_eq!(cup.faces(), [3, 2, 0]);

    let wider = hollow(&rod, &[top], 0.0, 1.5);
    close(wider.volume(), PI * (11.5 * 11.5 * 21.5 - 100.0 * 20.0));

    // Only the two ends stay
    let ends = hollow(&rod, &[side], 1.5, 0.0);
    close(ends.volume(), PI * 100.0 * 3.0);
    assert_eq!(ends.faces(), [4, 2, 0]);
}

#[test]
fn a_pipe_keeps_its_hole() {
    let pipe = Part::prism(&[circle(0.0, 0.0, 10.0), crate::parts::hole(circle(0.0, 0.0, 4.0))], 0.0, 20.0);
    let top = face(&pipe, 7.0, 0.0, 20.0);
    let shell = hollow(&pipe, &[top], 1.0, 0.0);
    close(shell.volume(), PI * ((100.0 - 16.0) * 20.0 - (81.0 - 25.0) * 19.0));
    // The floor on both skins and the rims of both walls
    assert_eq!(shell.faces(), [4, 4, 0]);
}

/// The volume of a frustum.
fn frustum(a: f64, b: f64, height: f64) -> f64 {
    PI / 3.0 * height * (a * a + a * b + b * b)
}

#[test]
fn a_cone_open_at_either_end() {
    let cone = part(|shapes| {
        cone(shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: v(0.0, 0.0, 12.0), radius: 6.0 })
    });
    // Level, a wall of 1 mm is wider than 1 mm because the side leans: by 4 on 12
    let level = (1.0f64 + 16.0 / 144.0).sqrt();
    let radius = |z: f64, out: f64| 10.0 - z / 3.0 + out * level;
    let [top, bottom] = [face(&cone, 0.0, 0.0, 12.0), face(&cone, 0.0, 0.0, 0.0)];
    let whole = frustum(10.0, 6.0, 12.0);
    let up = hollow(&cone, &[top], 1.0, 0.0);
    close(up.volume(), whole - frustum(radius(1.0, -1.0), radius(12.0, -1.0), 11.0));
    assert_eq!(up.faces(), [3, 0, 2]);
    let down = hollow(&cone, &[bottom], 1.0, 0.0);
    close(down.volume(), whole - frustum(radius(0.0, -1.0), radius(11.0, -1.0), 11.0));
    let outwards = hollow(&cone, &[top], 0.0, 1.0);
    close(outwards.volume(), frustum(radius(-1.0, 1.0), radius(12.0, 1.0), 13.0) - whole);
}

#[test]
fn a_cone_with_its_tip() {
    let cone = part(|shapes| {
        cone(shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: v(0.0, 0.0, 24.0), radius: 0.0 })
    });
    let bottom = face(&cone, 0.0, 0.0, 0.0);
    // 24 up and 10 wide make a side of 26, so 1 mm across it is 2.6 mm along the axis
    let inner = 10.0 * (24.0 - 2.6) / 24.0;
    let hat = hollow(&cone, &[bottom], 1.0, 0.0);
    close(hat.volume(), PI / 3.0 * (100.0 * 24.0 - inner * inner * (24.0 - 2.6)));
    assert_eq!(hat.faces(), [1, 0, 2]);
    let outer = 10.0 * (24.0 + 2.6) / 24.0;
    let wider = hollow(&cone, &[bottom], 0.0, 1.0);
    close(wider.volume(), PI / 3.0 * (outer * outer * (24.0 + 2.6) - 100.0 * 24.0));
}

#[test]
fn a_ball_and_a_ring_without_an_opening() {
    let ball = part(|shapes| sphere(shapes, v(1.0, 2.0, 3.0), 10.0));
    let shell = hollow(&ball, &[], 2.0, 0.0);
    close(shell.volume(), 4.0 / 3.0 * PI * (1000.0 - 512.0));
    let around = hollow(&ball, &[], 1.0, 1.0);
    close(around.volume(), 4.0 / 3.0 * PI * (1331.0 - 729.0));

    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let ring = part(|shapes| torus(shapes, &axis, 20.0, 5.0));
    let shell = hollow(&ring, &[], 1.0, 0.0);
    close(shell.volume(), TAU * PI * 20.0 * (25.0 - 16.0));
}

#[test]
fn a_bowl_and_a_ball_that_closes_above_its_opening() {
    // Part of a disc, left of the axis cut away, turned around z: the ball below the plane z = `height`
    let cap = |height: f64| {
        let wide = (100.0 - height * height).sqrt();
        let arc = crate::parts::arc(0.0, 0.0, 10.0, -TAU / 4.0, height.atan2(wide));
        let border = outline(vec![
            arc,
            line(v(wide, height, 0.0), v(0.0, height, 0.0)),
            line(v(0.0, height, 0.0), v(0.0, -10.0, 0.0)),
        ]);
        let upright = Frame { x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0), ..Frame::WORLD };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        let step = Revolve { place: upright, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
        part(|shapes| revolve(shapes, &step))
    };
    // The ball of radius r below z
    let below = |r: f64, z: f64| PI * (r * r * z - z * z * z / 3.0) + 2.0 / 3.0 * PI * r * r * r;
    for height in [0.0, -4.0, 6.0] {
        let bowl = cap(height);
        close(bowl.volume(), below(10.0, height));
        let open = face(&bowl, 0.0, 0.0, height);
        let shell = hollow(&bowl, &[open], 1.0, 0.0);
        close(shell.volume(), below(10.0, height) - below(9.0, height));
        let shell = hollow(&bowl, &[open], 0.0, 1.0);
        close(shell.volume(), below(11.0, height) - below(10.0, height));
        assert_eq!(shell.round_faces(), [1, 0, 2, 0]);
    }
}

#[test]
fn half_a_ring_open_at_both_ends() {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let border = circle(20.0, 0.0, 5.0);
    let step = Revolve { place: Frame::WORLD, borders: &[border], axis, start: 0.0, end: PI, solid: true };
    let bend = part(|shapes| revolve(shapes, &step));
    let ends = [face(&bend, 20.0, 0.0, 0.0), face(&bend, -20.0, 0.0, 0.0)];
    let pipe = hollow(&bend, &ends, 1.0, 0.0);
    close(pipe.volume(), PI * 20.0 * PI * (25.0 - 16.0));
    assert_eq!(pipe.round_faces(), [2, 0, 0, 2]);
}

#[test]
fn a_box_beside_a_slope() {
    // A wedge: the walls meet at angles that are not square
    let wedge = Part::prism(&[polygon(&[(0.0, 0.0), (30.0, 0.0), (0.0, 40.0)])], 0.0, 10.0);
    let top = face(&wedge, 5.0, 5.0, 10.0);
    let shell = hollow(&wedge, &[top], 2.0, 0.0);
    // The circle inside a triangle with the sides 30, 40 and 50 has the radius 10; 2 mm further in it is 8
    let inner = 600.0 * 0.8 * 0.8;
    close(shell.volume(), 600.0 * 10.0 - inner * 8.0);
}
