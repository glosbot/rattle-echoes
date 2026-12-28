// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A solid split along a surface body. The exact cases of `cases` have more of them, with planes too.

use crate::shapes::{planes, prism, v, volume};
use body::{Body, Mesh, cut, pieces, split};
use geom::{Frame, Surface};
use std::f64::consts::{PI, TAU};

fn tilted() -> Frame {
    Frame::new(v(3.0, -7.0, 11.0), v(0.3, -0.5, 0.8), v(1.0, 0.2, 0.1)).unwrap()
}

/// Upright faces along an open line. They look to the right of its direction.
fn curtain(line: &[(f64, f64)], low: f64, high: f64, first: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for &(x, y) in line {
        mesh.points.extend([v(x, y, low), v(x, y, high)]);
    }
    for i in 0..line.len() as u32 - 1 {
        let [a, b, c, d] = [2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1];
        mesh.triangles.extend([[a, b, c], [a, c, d]]);
        mesh.surfaces.extend([first + i; 2]);
    }
    mesh
}

fn placed(mut mesh: Mesh, frame: &Frame, solid: bool) -> Body {
    for p in &mut mesh.points {
        *p = frame.point(*p);
    }
    Body { mesh, solid }
}

fn near(mesh: &Mesh, exact: f64) {
    assert!((volume(mesh) - exact).abs() < 1e-3, "{} and {exact}", volume(mesh));
}

#[test]
fn a_stepped_seam_as_high_as_the_ring() {
    // The seam ends exactly in the top and the bottom of the ring, and crosses its wall twice.
    for frame in [Frame::WORLD, tilted()] {
        let block = placed(prism(&[(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)], 2.0, 7.0, 0), &frame, true);
        let hole = placed(prism(&[(5.0, 5.0), (35.0, 5.0), (35.0, 25.0), (5.0, 25.0)], 0.0, 9.0, 10), &frame, true);
        let ring = cut(&planes(&[&block.mesh, &hole.mesh]), &block, &[&hole]).unwrap();
        for ends in [0.0, 1.0] {
            let line = [(18.0, 30.0 + ends), (18.0, 27.0), (24.0, 27.0), (24.0, 3.0), (20.0, 3.0), (20.0, -ends)];
            let seam = placed(curtain(&line, 2.0, 7.0, 20), &frame, false);
            let shapes = planes(&[&block.mesh, &hole.mesh, &seam.mesh]);
            let [behind, front] = split(&shapes, &ring, &seam).unwrap();
            assert_eq!([&behind, &front].map(|side| pieces(side).unwrap().len()), [1, 1]);
            // Left of the seam: the wall without its corner cuts, 18 x 5 + 6 x 2 above and 20 x 5 + 4 x 2 below.
            let left = 5.0 * (5.0 * 20.0 + 90.0 + 12.0 + 100.0 + 8.0);
            near(&front.mesh, left);
            near(&behind.mesh, 5.0 * 600.0 - left);
            for side in [&behind, &front] {
                side.mesh.check().unwrap();
                assert!(side.mesh.surfaces.iter().all(|&surface| surface < 25), "the marks are gone");
            }
        }
    }
}

#[test]
fn a_surface_with_a_bump_inside() {
    // A plane with a square hole at z = 5, closed by the walls and the roof of a block that lies inside as a whole.
    for frame in [Frame::WORLD, tilted()] {
        let block = placed(prism(&[(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)], 0.0, 20.0, 0), &frame, true);
        let (inner, outer) = ([(10.0, 8.0), (30.0, 8.0), (30.0, 22.0), (10.0, 22.0)], [-9.0, 51.0, -8.0, 37.0]);
        let [left, right, near_side, far] = outer;
        let mut mesh = Mesh::default();
        mesh.points.extend(inner.map(|(x, y)| v(x, y, 5.0)));
        mesh.points.extend(inner.map(|(x, y)| v(x, y, 12.0)));
        mesh.points
            .extend([(left, near_side), (right, near_side), (right, far), (left, far)].map(|(x, y)| v(x, y, 5.0)));
        for i in 0..4 {
            let next = (i + 1) % 4;
            mesh.triangles.extend([[i, next, next + 4], [i, next + 4, i + 4]]);
            mesh.triangles.extend([[i + 8, next + 8, next], [i + 8, next, i]]);
            mesh.surfaces.extend([20 + i, 20 + i, 24, 24]);
        }
        mesh.triangles.extend([[4, 5, 6], [4, 6, 7]]);
        mesh.surfaces.extend([25; 2]);
        let dent = placed(mesh, &frame, false);
        let [behind, front] = split(&planes(&[&block.mesh, &dent.mesh]), &block, &dent).unwrap();
        near(&behind.mesh, 5.0 * 1200.0 + 7.0 * 280.0);
        near(&front.mesh, 15.0 * 1200.0 - 7.0 * 280.0);
        assert_eq!([&behind, &front].map(|side| pieces(side).unwrap().len()), [1, 1]);
    }
}

#[test]
fn a_surface_that_ends_inside_is_refused() {
    let block = placed(prism(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], 0.0, 5.0, 0), &Frame::WORLD, true);
    for (line, low) in [([(5.0, -1.0), (5.0, 9.0)], -1.0), ([(5.0, -1.0), (5.0, 11.0)], 1.0)] {
        let seam = placed(curtain(&line, low, 6.0, 10), &Frame::WORLD, false);
        let error = split(&planes(&[&block.mesh, &seam.mesh]), &block, &seam).unwrap_err();
        assert!(error.text.contains("ends inside"), "{}", error.text);
    }
    let error = split(&planes(&[&block.mesh]), &block, &block).unwrap_err();
    assert!(error.text.contains("not a surface body"), "{}", error.text);
}

#[test]
fn a_surface_that_only_touches_leaves_the_solid_whole() {
    let block = placed(prism(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], 0.0, 5.0, 0), &Frame::WORLD, true);
    // In a side, along an edge, and far away. The line runs upwards, so its right is where x is larger.
    for (x, in_front) in [(0.0, true), (10.0, false), (-3.0, true), (30.0, false)] {
        for (low, high) in [(-1.0, 6.0), (5.0, 9.0), (1.0, 2.0)] {
            let seam = placed(curtain(&[(x, -5.0), (x, 15.0)], low, high, 10), &Frame::WORLD, false);
            let sides = split(&planes(&[&block.mesh, &seam.mesh]), &block, &seam).unwrap();
            near(&sides[in_front as usize].mesh, 500.0);
            assert!(sides[1 - in_front as usize].mesh.triangles.is_empty());
        }
    }
}

#[test]
fn a_round_surface_with_other_facets_than_the_hole() {
    // The surface goes on upwards from the wall of a hole that ends in the middle of the block.
    for frame in [Frame::WORLD, tilted()] {
        let round = 20;
        let circle = |sides: u32, turn: f64| -> Vec<(f64, f64)> {
            let angle = |i: u32| turn - TAU * i as f64 / sides as f64;
            (0..sides).map(|i| (4.0 * angle(i).cos(), 4.0 * angle(i).sin())).collect()
        };
        let mut drill = prism(&circle(116, 0.01).into_iter().rev().collect::<Vec<_>>(), 0.0, 3.0, 10);
        drill.surfaces.iter_mut().filter(|surface| **surface > 11).for_each(|surface| *surface = round);
        let square = [(-9.0, -9.0), (9.0, -9.0), (9.0, 9.0), (-9.0, 9.0)];
        let block = placed(prism(&square, 0.0, 8.0, 0), &frame, true);
        let drill = placed(drill, &frame, true);
        let mut shapes = planes(&[&block.mesh, &drill.mesh]);
        shapes.surfaces[round as usize] = Surface::Cylinder { frame, radius: 4.0 };
        let block = cut(&shapes, &block, &[&drill]).unwrap();
        let mut line = circle(72, 0.0);
        line.push(line[0]);
        let mut tube = curtain(&line, -1.0, 9.0, 0);
        tube.surfaces.fill(round);
        // A closed ring: its last two points are its first two.
        let last = tube.points.len() as u32 - 2;
        tube.points.truncate(last as usize);
        for t in &mut tube.triangles {
            *t = t.map(|i| if i >= last { i - last } else { i });
        }
        // Clockwise, so that the right side is the middle.
        let [behind, front] = split(&shapes, &block, &placed(tube, &frame, false)).unwrap();
        assert_eq!([&behind, &front].map(|side| pieces(side).unwrap().len()), [1, 1]);
        assert!((volume(&front.mesh) - 16.0 * PI * 5.0).abs() < 0.2, "{}", volume(&front.mesh));
        assert!((volume(&behind.mesh) - 8.0 * (324.0 - 16.0 * PI)).abs() < 0.3, "{}", volume(&behind.mesh));
    }
}
