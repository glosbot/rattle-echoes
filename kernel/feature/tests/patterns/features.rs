// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::{circle, near, push, rectangle, v};
use body::{Body, Shapes, measure, topology};
use feature::{
    Axis, Change, End, Operation, Row, Step, circle as around, cone, copies, joined, mirrored, repeated, rows, varied,
};
use geom::Frame;
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{PI, TAU};

fn block(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Body {
    push(shapes, Frame::WORLD, &[rectangle(v(low[0], low[1]), v(high[0], high[1]))], low[2], high[2]).unwrap()
}

fn pin(shapes: &mut Shapes, x: f64, y: f64, radius: f64, low: f64, high: f64) -> Body {
    push(shapes, Frame::WORLD, &[circle(v(x, y), radius)], low, high).unwrap()
}

fn row(count: u32, spacing: f64) -> Vec<Matrix> {
    rows(&Row { direction: Vec3::X, count, spacing, symmetric: false }, None).unwrap()
}

/// Volume and number of faces.
fn size(shapes: &Shapes, body: &Body) -> (f64, usize) {
    assert_eq!(body.mesh.check(), Ok(()));
    (measure(shapes, body).unwrap().volume, topology(shapes, body).unwrap().faces.len())
}

/// Bosses with a hole through boss and plate: the hole of each copy comes after its boss.
#[test]
fn bosses_with_holes() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [100.0, 20.0, 5.0]);
    let (boss, hole) = (pin(&mut shapes, 10.0, 10.0, 5.0, 5.0, 9.0), pin(&mut shapes, 10.0, 10.0, 2.0, -1.0, 10.0));
    let steps = [Step { tool: &boss, operation: Operation::Join }, Step { tool: &hole, operation: Operation::Cut }];
    let one = body::join(&shapes, &[&plate, &boss]).unwrap();
    let one = body::cut(&shapes, &one, &[&hole]).unwrap();
    let all = repeated(&mut shapes, &one, &steps, &row(5, 20.0)).unwrap();
    let (volume, faces) = size(&shapes, &all);
    near(volume, 10000.0 + 5.0 * PI * (25.0 * 4.0 - 4.0 * 9.0), 1e-5 * volume);
    assert_eq!(faces, 6 + 5 * 3);
    // Bosses that overlap: a later boss fills a part of the hole before it, as when all is drawn one by one.
    let near_by = repeated(&mut shapes, &one, &steps, &row(2, 6.0)).unwrap();
    let mut by_hand = one.clone();
    let place = Matrix { origin: Vec3::X * 6.0, ..Matrix::IDENTITY };
    let [boss, hole] = [&boss, &hole].map(|tool| feature::moved(&mut shapes, tool, &place).unwrap());
    by_hand = body::join(&shapes, &[&by_hand, &boss]).unwrap();
    by_hand = body::cut(&shapes, &by_hand, &[&hole]).unwrap();
    near(size(&shapes, &near_by).0, size(&shapes, &by_hand).0, 1e-6 * volume);
}

#[test]
fn copies_that_do_nothing_are_named() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [100.0, 20.0, 5.0]);
    let hole = pin(&mut shapes, 10.0, 10.0, 2.0, -1.0, 6.0);
    let boss = pin(&mut shapes, 10.0, 10.0, 2.0, 5.0, 6.0);
    let mut says = |tool: &Body, operation, places: &[Matrix]| {
        repeated(&mut shapes, &plate, &[Step { tool, operation }], places).unwrap_err()
    };
    let error = says(&hole, Operation::Cut, &row(4, 45.0));
    assert!(error.fault == Fault::Refused && error.text.contains("copy 3 of step 0"), "{error}");
    let error = says(&boss, Operation::Join, &row(4, 45.0));
    assert!(error.fault == Fault::Refused && error.text.contains("copy 3 of step 0"), "{error}");
    // It only touches the face.
    let error = says(&boss, Operation::Cut, &row(2, 45.0));
    assert!(error.text.contains("copy 1 of step 0"), "{error}");
    assert_eq!(says(&hole, Operation::Cut, &row(2, 45.0)[1..]).fault, Fault::Argument);
}

#[test]
fn an_intersection_is_repeated() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, [-10.0; 3], [10.0; 3]);
    // Everything on one side of a slanted plane: around an axis they leave a pyramid's sides.
    let slab = block(&mut shapes, [-50.0, -50.0, -50.0], [6.0, 50.0, 50.0]);
    let one = body::intersect(&shapes, &cube, &slab).unwrap();
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let places = around(&axis, 4, TAU, false).unwrap();
    let step = Step { tool: &slab, operation: Operation::Intersect };
    let all = repeated(&mut shapes, &one, &[step], &places).unwrap();
    let (volume, faces) = size(&shapes, &all);
    near(volume, 12.0 * 12.0 * 20.0, 1e-9 * volume);
    assert_eq!(faces, 6);
}

#[test]
fn mirrored_and_joined() {
    let mut shapes = Shapes::default();
    // Half a cylinder and a block that both end in the plane x = 0.
    let half = push(&mut shapes, Frame::WORLD, &[rectangle(v(0.0, -5.0), v(20.0, 5.0))], 0.0, 4.0).unwrap();
    let pin = pin(&mut shapes, 0.0, 0.0, 3.0, 4.0, 10.0);
    let right = block(&mut shapes, [0.0, -9.0, 0.0], [30.0, 9.0, 30.0]);
    let pin = body::intersect(&shapes, &pin, &right).unwrap();
    let half = body::join(&shapes, &[&half, &pin]).unwrap();
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let whole = mirrored(&mut shapes, &half, &plane).unwrap();
    let (volume, faces) = size(&shapes, &whole);
    near(volume, 40.0 * 10.0 * 4.0 + 9.0 * PI * 6.0, 1e-5 * volume);
    assert_eq!(faces, 6 + 2);
    // Beside the plane they stay apart.
    let beside = mirrored(&mut shapes, &half, &Frame { origin: Vec3::X * -1.0, ..plane }).unwrap();
    assert_eq!(body::pieces(&beside).unwrap().len(), 2);
}

/// Round copies that grow get finer facets.
#[test]
fn copies_that_grow() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let places =
        varied(&row(4, 100.0), &Change { centre: Vec3::ZERO, growth: 1.0, axis: Vec3::Z, angle: 0.0 }).unwrap();
    for body in [
        cone(&mut shapes, end(0.0, 5.0), end(8.0, 5.0)).unwrap(),
        cone(&mut shapes, end(0.0, 5.0), end(8.0, 0.0)).unwrap(),
        feature::sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap(),
        feature::torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 5.0, 2.0).unwrap(),
    ] {
        let one = size(&shapes, &body);
        let all = copies(&mut shapes, &body, &places).unwrap();
        for (k, copy) in all.iter().enumerate() {
            let (volume, faces) = size(&shapes, copy);
            let exact = one.0 * ((k + 1) as f64).powi(3);
            near(volume, exact, 2e-6 * exact);
            assert_eq!(faces, one.1);
        }
    }
}

/// 20 x 25 holes in one plate, and as many pins as one body.
#[test]
fn hundreds_of_copies() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [250.0, 200.0, 5.0]);
    let hole = pin(&mut shapes, 5.0, 5.0, 3.0, -1.0, 6.0);
    let one = body::cut(&shapes, &plate, &[&hole]).unwrap();
    let line = |direction, count| Row { direction, count, spacing: 10.0, symmetric: false };
    let places = rows(&line(Vec3::X, 25), Some(&line(Vec3::Y, 20))).unwrap();
    let begin = std::time::Instant::now();
    let all = repeated(&mut shapes, &one, &[Step { tool: &hole, operation: Operation::Cut }], &places).unwrap();
    println!("500 holes: {:.2} s", begin.elapsed().as_secs_f64());
    let begin = std::time::Instant::now();
    let pins = joined(&mut shapes, &[&hole], &places).unwrap();
    println!("500 pins: {:.2} s", begin.elapsed().as_secs_f64());
    let (volume, faces) = size(&shapes, &all);
    near(volume, 250_000.0 - 500.0 * PI * 9.0 * 5.0, 1e-5 * volume);
    assert_eq!(faces, 506);
    assert_eq!(body::pieces(&pins).unwrap().len(), 500);
}
