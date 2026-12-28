// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings that vanish behind the wall: the faces beside them cross there, and the skin gets a sharp edge.

use crate::parts::{Part, circle, close, polygon, rectangle};
use crate::{face, hollow};
use std::f64::consts::PI;

/// The area of a rectangle with rounded corners.
fn flat(x: f64, y: f64, r: f64) -> f64 {
    x * y - (4.0 - PI) * r * r
}

/// 40 x 30 x 20 mm, standing on z = 0.
fn block() -> Part {
    Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0)
}

#[test]
fn upright_roundings_of_every_size() {
    let mut block = block();
    let upright = block.edges(|p| p.x.abs() == 20.0 && p.y.abs() == 15.0);
    let block = block.round(upright, 2.0);
    let top = face(&block, 0.0, 0.0, 20.0);
    let whole = flat(40.0, 30.0, 2.0) * 20.0;
    // Equal to the wall and a hair beside it, smaller and larger. Less than 1e-5 mm of a rounding is a sharp edge
    for wall in [1.0, 2.0 - 1e-3, 2.0 - 1e-4, 2.0 - 2e-5, 2.0 - 5e-6, 2.0 - 1e-7, 2.0, 2.0 + 1e-7, 2.0 + 1e-4, 3.0, 7.0]
    {
        let shell = hollow(&block, &[top], wall, 0.0);
        let (x, y, r) = (40.0 - 2.0 * wall, 30.0 - 2.0 * wall, (2.0f64 - wall).max(0.0));
        close(shell.volume(), whole - flat(x, y, r) * (20.0 - wall));
        let round = if wall < 2.0 - 1e-5 { 8 } else { 4 };
        assert_eq!(shell.round_faces(), [11, round, 0, 0], "{wall}");
    }
}

#[test]
fn all_edges_with_balls_in_the_corners() {
    let mut block = block();
    let all = block.edges(|_| true);
    let block = block.round(all, 2.0);
    let whole = block.volume();
    let top = face(&block, 0.0, 0.0, 20.0);
    for wall in [2.0, 3.0] {
        let [x, y, z] = [40.0, 30.0, 20.0].map(|size| size - 2.0 * wall);
        let closed = hollow(&block, &[], wall, 0.0);
        close(closed.volume(), whole - x * y * z);
        assert_eq!(closed.round_faces(), [12, 12, 8, 0]);
        // The opening keeps the size of the flat top
        let open = hollow(&block, &[top], wall, 0.0);
        close(open.volume(), whole - x * y * z - 36.0 * 26.0 * wall);
    }
}

#[test]
fn small_roundings_beside_large_ones() {
    let mut block = block();
    let upright = block.edges(|p| p.x.abs() == 20.0 && p.y.abs() == 15.0);
    let mut block = block.round(upright, 5.0);
    let around = block.edges(|p| p.z == 0.0);
    let block = block.round(around, 1.0);
    let whole = block.volume();
    let top = face(&block, 0.0, 0.0, 20.0);
    for wall in [1.0, 2.0] {
        // The rings at the bottom vanish, the large roundings stay
        let shell = hollow(&block, &[top], wall, 0.0);
        let inner = flat(40.0 - 2.0 * wall, 30.0 - 2.0 * wall, 5.0 - wall);
        close(shell.volume(), whole - inner * (20.0 - wall));
        assert_eq!(shell.round_faces(), [11, 4 + 4 + 4, 0, 4]);
    }
}

#[test]
fn a_ring_around_a_rod() {
    let mut rod = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0);
    let rim = rod.edges(|p| p.z == 20.0);
    let rod = rod.round(rim, 1.0);
    let whole = rod.volume();
    let bottom = face(&rod, 0.0, 0.0, 0.0);
    for wall in [1.0, 1.0 + 1e-7, 2.5] {
        let cap = hollow(&rod, &[bottom], wall, 0.0);
        close(cap.volume(), whole - PI * (10.0 - wall) * (10.0 - wall) * (20.0 - wall));
        assert_eq!(cap.round_faces(), [3, 2, 0, 1]);
    }
}

#[test]
fn an_inward_corner_behind_a_wall_outwards() {
    let bend = [(0.0, 0.0), (30.0, 0.0), (30.0, 15.0), (15.0, 15.0), (15.0, 30.0), (0.0, 30.0)];
    let mut part = Part::prism(&[polygon(&bend)], 0.0, 20.0);
    let corner = part.edges(|p| p.x == 15.0 && p.y == 15.0);
    let part = part.round(corner, 2.0);
    let inner = 675.0 + (4.0 - PI);
    close(part.volume(), inner * 20.0);
    let top = face(&part, 5.0, 5.0, 20.0);
    for wall in [2.0, 3.0] {
        let shell = hollow(&part, &[top], 0.0, wall);
        let outer = (30.0 + 2.0 * wall) * (30.0 + 2.0 * wall) - 225.0;
        close(shell.volume(), outer * (20.0 + wall) - inner * 20.0);
    }
}
