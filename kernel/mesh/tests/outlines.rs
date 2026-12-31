// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts of meshes as outlines, against sizes worked out by hand.

use body::Mesh;
use common::{ball, cuboid, heap};
use geom::{Curve, Frame};
use mesh::outlines::{Outline, Skin, curves, outlines, regions, slices};
use num::Vec3;
use std::f64::consts::{PI, TAU};

mod common;

fn at(z: f64) -> Frame {
    Frame { origin: Vec3::Z * z, ..Frame::WORLD }
}

/// A straight body over an outline in the plane z = 0, which runs counter-clockwise around its first point.
fn prism(outline: &[(f64, f64)], height: f64) -> Mesh {
    let count = outline.len() as u32;
    let mut mesh = Mesh::default();
    for z in [0.0, height] {
        mesh.points.extend(outline.iter().map(|&(x, y)| Vec3::new(x, y, z)));
    }
    for i in 0..count {
        let next = (i + 1) % count;
        mesh.triangles.extend([[i, next, next + count], [i, next + count, i + count]]);
        if i > 0 && next > 0 {
            mesh.triangles.extend([[0, next, i], [count, count + i, count + next]]);
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

fn circle(steps: u32, radius: f64) -> Vec<(f64, f64)> {
    let turn = |i: u32| TAU * f64::from(i) / f64::from(steps);
    (0..steps).map(|i| (radius * turn(i).cos(), radius * turn(i).sin())).collect()
}

fn sizes(lines: &[Outline]) -> Vec<f64> {
    lines.iter().map(|line| line.area(Vec3::Z)).collect()
}

#[test]
fn a_block_shows_a_rectangle() {
    let block = cuboid([0.0, 0.0, 0.0], [4.0, 3.0, 2.0]);
    let lines = outlines(&block, &at(1.0), Skin::Below).unwrap();
    assert_eq!(sizes(&lines), [12.0]);
    assert!(lines[0].closed && lines[0].points.len() == 4 && lines[0].length() == 14.0);
}

#[test]
fn faces_in_the_plane_belong_to_one_side() {
    let block = cuboid([0.0, 0.0, 0.0], [4.0, 3.0, 2.0]);
    let seen = |z, skin| sizes(&outlines(&block, &at(z), skin).unwrap());
    assert_eq!(seen(2.0, Skin::Below), [12.0]);
    assert!(seen(2.0, Skin::Above).is_empty());
    assert_eq!(seen(0.0, Skin::Above), [12.0]);
    assert!(seen(0.0, Skin::Below).is_empty());
    assert!(seen(2.1, Skin::Below).is_empty());
}

#[test]
fn a_hollow_runs_the_other_way_and_becomes_a_hole() {
    let inner = mesh::repair::reversed(&cuboid([1.0, 1.0, 0.5], [2.0, 2.0, 1.5]));
    let all = heap(&[cuboid([0.0, 0.0, 0.0], [4.0, 3.0, 2.0]), inner, cuboid([9.0, 0.0, 0.0], [10.0, 1.0, 2.0])]);
    let lines = outlines(&all, &at(1.0), Skin::Below).unwrap();
    assert_eq!(sizes(&lines), [12.0, -1.0, 1.0]);
    let areas = regions(&lines, &at(1.0)).unwrap();
    assert_eq!(areas.iter().map(|area| area.area(Vec3::Z)).collect::<Vec<_>>(), [11.0, 1.0]);
    // Inside out there is a hole without anything around it
    let lines = outlines(&mesh::repair::reversed(&all), &at(1.0), Skin::Below).unwrap();
    assert!(!regions(&lines[..1], &at(1.0)).unwrap_err().fault.lacks_answer());
}

#[test]
fn an_open_mesh_gives_an_open_line_as_long_as_it_is() {
    let mut open = cuboid([0.0, 0.0, 0.0], [4.0, 3.0, 2.0]);
    open.triangles.drain(8..10);
    open.surfaces.drain(8..10);
    let lines = outlines(&open, &at(1.0), Skin::Below).unwrap();
    assert!(lines.len() == 1 && !lines[0].closed && lines[0].points.len() == 4);
    assert_eq!(lines[0].length(), 11.0);
    assert!(regions(&lines, &at(1.0)).is_err());
}

#[test]
fn slices_of_a_ball_add_up_to_its_volume() {
    let ball = ball(Vec3::new(1.0, 2.0, 3.0), 10.0, 60);
    let heights: Vec<f64> = (0..200).map(|i| -10.0 + 0.05 + 0.1 * f64::from(i)).collect();
    let all = slices(&ball, &at(3.0), &heights, Skin::Below).unwrap();
    let volume: f64 = all.iter().flatten().map(|line| line.area(Vec3::Z) * 0.1).sum();
    let formula = common::volume(&ball);
    assert!((volume / formula - 1.0).abs() < 2e-4, "{volume} {formula}");
    for (line, height) in all.iter().zip(&heights).filter(|(line, _)| !line.is_empty()) {
        assert!(line.len() == 1 && line[0].closed);
        assert!(line[0].points.iter().all(|p| (p.z - 3.0 - height).abs() < 1e-12));
    }
}

#[test]
fn a_cut_through_corners_and_along_sides_closes() {
    // Two tips on one another: the plane goes through the common point and the corners of the middle ring
    let ring = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y];
    let mut points = vec![Vec3::Z, -Vec3::Z];
    points.extend(ring);
    let mut triangles = Vec::new();
    for i in 0..4 {
        let (a, b) = (2 + i, 2 + (i + 1) % 4);
        triangles.extend([[0, a, b], [1, b, a]]);
    }
    let gem = Mesh { points, surfaces: vec![0; triangles.len()], triangles };
    for skin in [Skin::Below, Skin::Above] {
        assert_eq!(sizes(&outlines(&gem, &at(0.0), skin).unwrap()), [2.0]);
        assert!(outlines(&gem, &at(1.0), skin).unwrap().is_empty());
        let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let lines = outlines(&gem, &upright, skin).unwrap();
        assert!(lines.len() == 1 && (lines[0].area(-Vec3::Y) - 2.0).abs() < 1e-15);
    }
}

#[test]
fn wrong_input_is_refused() {
    let block = cuboid([0.0; 3], [1.0; 3]);
    let slanted = Frame { x: Vec3::new(2.0, 0.0, 0.0), ..Frame::WORLD };
    assert!(outlines(&block, &slanted, Skin::Below).is_err());
    assert!(slices(&block, &Frame::WORLD, &[f64::NAN], Skin::Below).is_err());
    let mut broken = block.clone();
    broken.triangles[0][0] = 99;
    assert!(outlines(&broken, &Frame::WORLD, Skin::Below).is_err());
    assert!(outlines(&Mesh::default(), &Frame::WORLD, Skin::Below).unwrap().is_empty());
    let line = Outline { points: vec![Vec3::X, Vec3::Y], closed: false };
    assert!(curves(&line, &Frame::WORLD, 0.0, 0.5).is_err());
    assert!(curves(&line, &Frame::WORLD, f64::NAN, 0.5).is_err());
    assert!(curves(&Outline { points: vec![], closed: true }, &Frame::WORLD, 0.1, 0.5).is_err());
}

fn kinds(line: &Outline, plane: &Frame, within: f64) -> String {
    let made = curves(line, plane, within, 0.5).unwrap();
    for (i, piece) in made.iter().enumerate() {
        let next = &made[(i + 1) % made.len()];
        assert!((piece.end_point() - next.start_point()).length() < 1e-9 || !line.closed);
    }
    for p in &line.points {
        let away = made.iter().map(|piece| (piece.curve.point(piece.nearest(*p)) - *p).length());
        assert!(away.fold(f64::INFINITY, f64::min) <= 1.001 * within + 1e-12);
    }
    let letter = |curve: &Curve| match curve {
        Curve::Line { .. } => 'l',
        Curve::Circle { .. } => 'c',
        _ => 's',
    };
    made.iter().map(|piece| letter(&piece.curve)).collect()
}

#[test]
fn a_round_bar_gives_its_circle_back() {
    let bar = prism(&circle(48, 7.5), 10.0);
    let line = &outlines(&bar, &at(10.0), Skin::Below).unwrap()[0];
    let made = curves(line, &at(10.0), 1e-6, 0.5).unwrap();
    let [piece] = &made[..] else { panic!("{made:?}") };
    let Curve::Circle { frame, radius } = &piece.curve else { panic!("{piece:?}") };
    assert!((radius - 7.5).abs() < 1e-12 && (frame.origin - Vec3::Z * 10.0).length() < 1e-12);
    assert!((piece.end - piece.start - TAU).abs() < 1e-12);
}

#[test]
fn a_slot_is_two_lines_and_two_arcs() {
    let mut outline: Vec<(f64, f64)> = Vec::new();
    for (x, from) in [(10.0, -0.5), (-10.0, 0.5)] {
        outline.extend((0..=16).map(|i| PI * (from + f64::from(i) / 16.0)).map(|a| (x + 4.0 * a.cos(), 4.0 * a.sin())));
    }
    let line = &outlines(&prism(&outline, 3.0), &at(1.5), Skin::Below).unwrap()[0];
    let mut found: Vec<char> = kinds(line, &at(1.5), 0.05).chars().collect();
    found.sort_unstable();
    assert_eq!(found, ['c', 'c', 'l', 'l']);
}

#[test]
fn a_free_shape_becomes_one_spline_and_corners_stay() {
    let wave = |i: u32| {
        let a = TAU * f64::from(i) / 120.0;
        let r = 20.0 + 3.0 * (3.0 * a).cos();
        (r * a.cos(), r * a.sin())
    };
    let outline: Vec<(f64, f64)> = (0..120).map(wave).collect();
    let line = Outline { points: outline.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect(), closed: true };
    assert_eq!(kinds(&line, &Frame::WORLD, 1e-3), "s");
    // Half of an ellipse, closed by a straight side
    let half: Vec<Vec3> =
        (0..=40).map(|i| PI * f64::from(i) / 40.0).map(|a| Vec3::new(20.0 * a.cos(), 8.0 * a.sin(), 0.0)).collect();
    let mut found: Vec<char> = kinds(&Outline { points: half, closed: true }, &Frame::WORLD, 1e-3).chars().collect();
    found.sort_unstable();
    assert_eq!(found, ['l', 's']);
}

#[test]
fn loose_curves_through_the_frames_of_a_boat() {
    // Of an arc that fits, a shorter part may not: its middle is nearer to the ends
    for deep in (0..20).map(|i| 6.0 + f64::from(i)) {
        for half in [7.0, 13.0, 21.0, 30.0] {
            let mut points: Vec<Vec3> = (0..=28)
                .map(|i| (PI * (1.0 + f64::from(i) / 28.0), i == 0 || i == 28))
                .map(|(a, is_end)| (half * a.cos(), if is_end { 0.0 } else { -deep * a.sin().abs().powf(0.8) }))
                .map(|(x, y)| Vec3::new(x, y, 0.0))
                .collect();
            points.extend((1..12).map(|i| Vec3::new(half * (1.0 - f64::from(i) / 6.0), 0.0, 0.0)));
            let line = Outline { points, closed: true };
            for within in [0.01, 0.02, 0.05, 0.1, 0.2, 0.5] {
                assert!(kinds(&line, &Frame::WORLD, within).contains('l'));
            }
        }
    }
}
