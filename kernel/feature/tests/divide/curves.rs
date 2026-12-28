// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves divided by bodies and by each other.

use crate::*;
use body::partition::divide_curves;
use feature::sphere;

#[test]
fn a_line_through_a_ball_and_a_wall() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let sheet = plate(&mut shapes, Frame { origin: Vec3::X * 8.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X }, 3.0);
    let line = line(Vec3::new(-10.0, 3.0, 0.0), Vec3::new(10.0, 3.0, 0.0));
    let parts = divide_curves(&shapes, &[line.clone()], &[&ball, &sheet]).unwrap();
    // The line runs just along the edge of the sheet, which counts as meeting it
    same(&parts.iter().map(|p| p.curve.length()).collect::<Vec<_>>(), &[6.0, 8.0, 4.0, 2.0]);
    assert_eq!(parts.iter().map(|p| p.inside.len()).collect::<Vec<_>>(), [0, 1, 0, 0]);
    assert!(divide_curves(&shapes, &[Segment { end: 0.0, ..line }], &[&ball]).is_err());
}

#[test]
fn a_circle_on_a_block_and_a_line_across() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, [0.0, -10.0, -5.0], [20.0, 20.0, 5.0]);
    // Half of it lies on the top
    let circle = arc(0.0, 0.0, 4.0, 0.0, TAU);
    let across = line(Vec3::new(1.0, -9.0, 0.0), Vec3::new(1.0, 9.0, 0.0));
    let parts = divide_curves(&shapes, &[circle, across], &[&a]).unwrap();
    let short = 4.0 * 0.25f64.acos();
    let rest = 2.0 * PI - short;
    let half = 15f64.sqrt();
    same(
        &parts.iter().map(|p| p.curve.length()).collect::<Vec<_>>(),
        &[rest, 4.0 * PI, rest, 2.0 * short, 9.0 - half, 2.0 * half, 9.0 - half],
    );
    assert_eq!(parts.iter().map(|p| p.on.len()).collect::<Vec<_>>(), [1, 0, 1, 1, 1, 1, 1]);
}
