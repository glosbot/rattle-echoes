// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Openings beside roundings, slopes and other parts of the solid.

use crate::parts::{Part, close, polygon, rectangle, rounded, v};
use crate::{face, hollow, refused};
use body::Shapes;
use feature::{Axis, Revolve, revolve};
use geom::Frame;
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// The area of a rectangle with rounded corners.
fn flat(x: f64, y: f64, r: f64) -> f64 {
    x * y - (4.0 - PI) * r * r
}

/// The volume of a box all of whose edges are rounded.
fn smooth_box(x: f64, y: f64, z: f64, r: f64) -> f64 {
    let [x, y, z] = [x, y, z].map(|size| size - 2.0 * r);
    x * y * z + 2.0 * r * (x * y + y * z + z * x) + PI * r * r * (x + y + z) + 4.0 / 3.0 * PI * r * r * r
}

/// 40 x 30 x 20 mm with all edges rounded, standing on z = 0.
fn soft(radius: f64) -> Part {
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let all = block.edges(|_| true);
    block.round(all, radius)
}

#[test]
fn a_box_with_upright_roundings() {
    let block = Part::prism(&[rounded(40.0, 30.0, 5.0)], 0.0, 20.0);
    let top = face(&block, 0.0, 0.0, 20.0);
    let inwards = hollow(&block, &[top], 2.0, 0.0);
    close(inwards.volume(), flat(40.0, 30.0, 5.0) * 20.0 - flat(36.0, 26.0, 3.0) * 18.0);
    assert_eq!(inwards.faces(), [11, 8, 0]);
    let outwards = hollow(&block, &[top], 0.0, 2.0);
    close(outwards.volume(), flat(44.0, 34.0, 7.0) * 22.0 - flat(40.0, 30.0, 5.0) * 20.0);
}

#[test]
fn a_box_with_all_edges_rounded() {
    let block = soft(5.0);
    let whole = smooth_box(40.0, 30.0, 20.0, 5.0);
    close(block.volume(), whole);
    let closed = hollow(&block, &[], 2.0, 0.0);
    close(closed.volume(), whole - smooth_box(36.0, 26.0, 16.0, 3.0));
    assert_eq!(closed.round_faces(), [12, 24, 16, 0]);

    // The opening goes on into the roundings, so it cuts them upright
    let top = face(&block, 0.0, 0.0, 20.0);
    let open = hollow(&block, &[top], 2.0, 0.0);
    close(open.volume(), whole - smooth_box(36.0, 26.0, 16.0, 3.0) - 30.0 * 20.0 * 2.0);
    assert_eq!(open.round_faces(), [5 + 5 + 4, 24, 16, 0]);

    let wider = hollow(&block, &[top], 0.5, 1.0);
    let skins = smooth_box(42.0, 32.0, 22.0, 6.0) - smooth_box(39.0, 29.0, 19.0, 4.5);
    close(wider.volume(), skins - 30.0 * 20.0 * 1.5);
}

#[test]
fn an_opening_with_a_rounding_on_two_of_its_sides() {
    let mut block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let long = block.edges(|p| p.z == 20.0 && p.y.abs() == 15.0);
    let block = block.round(long, 5.0);
    let corner = 1.0 - PI / 4.0;
    let whole = (30.0 * 20.0 - 2.0 * corner * 25.0) * 40.0;
    close(block.volume(), whole);
    let top = face(&block, 0.0, 0.0, 20.0);
    let shell = hollow(&block, &[top], 2.0, 0.0);
    let inner = 26.0 * 16.0 - 2.0 * corner * 9.0 + 20.0 * 2.0;
    close(shell.volume(), whole - inner * 36.0);
}

#[test]
fn a_hump_beside_the_opening() {
    let hump = [(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (12.0, 10.0), (12.0, 25.0), (0.0, 25.0)];
    let part = Part::prism(&[polygon(&hump)], 0.0, 20.0);
    let step = face(&part, 20.0, 10.0, 10.0);
    let shell = hollow(&part, &[step], 2.0, 0.0);
    let whole = 30.0 * 10.0 + 12.0 * 15.0;
    // The wall above the step ends in its plane, and the room goes on behind it
    close(shell.volume(), whole * 20.0 - (26.0 * 8.0 + 8.0 * 13.0) * 16.0);

    // The top of the hump stays closed when it is the wall beside an opening that leans towards it
    let leaning = [(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (12.0, 10.0), (20.0, 25.0), (0.0, 25.0)];
    let part = Part::prism(&[polygon(&leaning)], 0.0, 20.0);
    let step = face(&part, 28.0, 10.0, 10.0);
    let shell = hollow(&part, &[step], 1.0, 0.0);
    // 15 up and 8 to the side make a side of 17: level the leaning wall is 17/15 mm thick
    let wide = 17.0 / 15.0;
    let at = |z: f64| 12.0 + (z - 10.0) * 8.0 / 15.0 - wide;
    let inner = 28.0 * 9.0 + ((at(10.0) - 1.0) + (at(24.0) - 1.0)) / 2.0 * 14.0;
    let whole = 30.0 * 10.0 + (12.0 + 20.0) / 2.0 * 15.0;
    close(shell.volume(), whole * 20.0 - inner * 18.0);
}

#[test]
fn a_rounding_beside_a_leaning_wall_is_named() {
    let trapezoid = [(-15.0, 0.0), (15.0, 0.0), (12.0, 20.0), (-12.0, 20.0)];
    let mut part = Part::prism(&[polygon(&trapezoid)], 0.0, 40.0);
    let ends = part.edges(|p| p.y == 20.0 && p.x.abs() < 1.0);
    let part = part.round(ends, 3.0);
    let top = face(&part, 0.0, 20.0, 20.0);
    let text = refused(&part, &[top], 1.0, 0.0);
    assert!(text.contains("face ") && text.contains("slant"), "{text}");
}

/// An outline of distances from the z axis and heights, turned around it.
fn turned(corners: &[(f64, f64)]) -> Part {
    let mut shapes = Shapes::default();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &[polygon(corners)], axis, start: 0.0, end: TAU, solid: true };
    let body = revolve(&mut shapes, &step).unwrap();
    Part::new(shapes, body)
}

#[test]
fn a_round_opening_that_stands_on_a_wall_is_named() {
    // The side of a pin: around its foot the cavity would cut 0.01 mm off the wall
    let pin = turned(&[(0.0, 0.0), (20.0, 0.0), (20.0, 5.0), (8.0, 5.0), (8.0, 15.0), (0.0, 15.0)]);
    let side = face(&pin, 8.0, 0.0, 10.0);
    let text = refused(&pin, &[side], 1.0, 0.0);
    assert!(text.contains("a cylinder with the radius 8 mm") && text.contains("inward edge"), "{text}");
    // With the ground open as well there is no wall that could be cut: the rim of the plate, its bottom and the lid
    let ground = face(&pin, 15.0, 0.0, 5.0);
    let open = hollow(&pin, &[side, ground], 1.0, 0.0);
    close(open.volume(), PI * (400.0 * 5.0 - 361.0 * 4.0) + PI * 64.0);
}

#[test]
fn a_round_opening_close_to_another_part() {
    // A disc on a stem in a cup. The cavity goes 0.01 mm out through the open rim of the disc
    let cup = |gap: f64| {
        let wall = 8.0 + gap;
        let stem = [(4.0, 2.0), (4.0, 5.0), (8.0, 5.0), (8.0, 7.0), (0.0, 7.0)];
        turned(&[&[(0.0, 0.0), (12.0, 0.0), (12.0, 10.0), (wall, 10.0), (wall, 2.0)], &stem[..]].concat())
    };
    let close_by = cup(0.008);
    let rim = face(&close_by, 8.0, 0.0, 6.0);
    let text = refused(&close_by, &[rim], 0.5, 0.0);
    assert!(text.contains("a cylinder with the radius 8 mm") && text.contains("beside face"), "{text}");
    let apart = cup(0.02);
    let shell = hollow(&apart, &[face(&apart, 8.0, 0.0, 6.0)], 0.5, 0.0);
    // The whole minus the room: in the bottom, in the wall of the cup, in the stem, and in the disc up to its rim
    let ring = |a: f64, b: f64| PI * (b * b - a * a);
    let whole = ring(0.0, 12.0) * 2.0 + ring(8.02, 12.0) * 8.0 + ring(0.0, 4.0) * 3.0 + ring(0.0, 8.0) * 2.0;
    let room = ring(0.0, 11.5) * 1.0 + ring(8.52, 11.5) * 8.0 + ring(0.0, 3.5) * 4.0 + ring(0.0, 8.0) * 1.0;
    close(shell.volume(), whole - room);
}
