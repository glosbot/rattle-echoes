// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The solver on a drawing: what moves, what stays, and what an error says.

use std::f64::consts::PI;

use geom::{Curve as Exact, Frame, Segment};
use num::{Fault, Vec3};
use sketch::solver::formula::Formulas;
use sketch::solver::{Along, Constraint, Dimension, Entity, Links, Size, Sketch, solve, solve_by};
use sketch::{Curve, CurveKind, Drawing};

fn drawing(points: &[(f64, f64)], kinds: Vec<CurveKind>) -> Drawing {
    Drawing {
        points: points.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect(),
        curves: kinds.into_iter().map(|kind| Curve { kind, construction: false, reference: false }).collect(),
        ..Drawing::default()
    }
}

fn line(start: u32, end: u32) -> CurveKind {
    CurveKind::Line { start, end }
}

fn holds(size: Size, value: f64) -> Dimension {
    Dimension { size, value, driving: true }
}

fn apart(from: usize, to: usize) -> Size {
    Size::Distance { from, to, along: Along::Aligned }
}

fn near(point: Vec3, x: f64, y: f64) {
    assert!((point - Vec3::new(x, y, point.z)).length() < 1e-9, "{point:?} instead of {x}, {y}");
}

fn fault(drawing: &Drawing, links: &Links) -> (Fault, String) {
    let mut moved = drawing.clone();
    let error = solve(&mut moved, links).expect_err("this has no solution");
    assert_eq!(&moved, drawing, "it moved in spite of the error");
    (error.fault, error.text)
}

/// A rectangle with a corner in the origin; its sides share their corners.
fn rectangle() -> (Drawing, Links) {
    let corners = [(0.0, 0.0), (9.0, 0.5), (10.5, 6.0), (-0.5, 5.0)];
    let links = Links {
        fixed: vec![Entity::Point(0)],
        constraints: vec![
            Constraint::Horizontal(0),
            Constraint::Vertical(1),
            Constraint::Horizontal(2),
            Constraint::Vertical(3),
        ],
        dimensions: vec![holds(apart(0, 1), 10.0), holds(apart(1, 2), 5.0)],
    };
    (drawing(&corners, vec![line(0, 1), line(1, 2), line(2, 3), line(3, 0)]), links)
}

#[test]
fn a_rectangle_takes_its_size() {
    let (mut drawing, links) = rectangle();
    let state = solve(&mut drawing, &links).unwrap();
    assert!(state.is_fully_defined() && !state.is_over_constrained());
    for (point, (x, y)) in drawing.points.iter().zip([(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)]) {
        near(*point, x, y);
    }
    let solved = drawing.clone();
    solve(&mut drawing, &links).unwrap();
    assert_eq!(drawing, solved, "what is right already must not move");
}

#[test]
fn a_contradiction_is_named_and_moves_nothing() {
    let (drawing, mut links) = rectangle();
    links.dimensions.push(holds(apart(3, 2), 12.0));
    let (fault, text) = fault(&drawing, &links);
    assert_eq!(fault, Fault::Refused);
    assert!(text.contains("dimension 0") && text.contains("dimension 2"), "{text}");
    assert!(!text.contains("dimension 1"), "{text}");
}

#[test]
fn a_reference_does_not_move() {
    let kinds = vec![line(0, 1), CurveKind::Circle { centre: 2, radius: 3.0 }];
    let mut drawing = drawing(&[(0.0, 0.0), (10.0, 0.0), (5.0, 4.0)], kinds);
    drawing.curves[0].reference = true;
    let links = Links { constraints: vec![Constraint::Tangent(0, 1)], ..Links::default() };
    solve(&mut drawing, &links).unwrap();
    near(drawing.points[0], 0.0, 0.0);
    near(drawing.points[1], 10.0, 0.0);
    // The centre and the radius share the way.
    near(drawing.points[2], 5.0, 3.5);
    let CurveKind::Circle { radius, .. } = drawing.curves[1].kind else { unreachable!() };
    assert!((radius - 3.5).abs() < 1e-9, "{radius}");

    drawing.curves[1].reference = true;
    let apart = Links { dimensions: vec![holds(Size::Radius(1), 9.0)], ..Links::default() };
    assert_eq!(fault(&drawing, &apart).0, Fault::Refused);
}

#[test]
fn an_ellipse_turns_and_keeps_its_longer_axis() {
    let ellipse = CurveKind::Ellipse { centre: 0, major: Vec3::new(4.0, 3.0, 0.0), minor: 2.0, ends: None };
    let mut drawing = drawing(&[(1.0, 1.0)], vec![ellipse]);
    let untouched = drawing.clone();
    solve(&mut drawing, &Links::default()).unwrap();
    assert_eq!(drawing, untouched);

    let sized = |major: f64| Links {
        fixed: vec![Entity::Point(0)],
        dimensions: vec![holds(Size::FirstRadius(0), major)],
        ..Links::default()
    };
    solve(&mut drawing, &sized(10.0)).unwrap();
    let CurveKind::Ellipse { major, minor, .. } = drawing.curves[0].kind else { unreachable!() };
    assert!((major - Vec3::new(8.0, 6.0, 0.0)).length() < 1e-9 && minor == 2.0, "{major:?} {minor}");
    let (fault, text) = fault(&drawing, &sized(1.0));
    assert_eq!(fault, Fault::Limit);
    assert!(text.contains("longer axis"), "{text}");

    // Only the shorter axis changes: the longer one keeps its bits.
    let before = drawing.curves[0].kind.clone();
    let shorter = Links { dimensions: vec![holds(Size::SecondRadius(0), 3.0)], ..Links::default() };
    solve(&mut drawing, &shorter).unwrap();
    let (CurveKind::Ellipse { major: old, .. }, CurveKind::Ellipse { major, minor, .. }) =
        (before, &drawing.curves[0].kind)
    else {
        unreachable!()
    };
    assert_eq!(*major, old);
    assert!((minor - 3.0).abs() < 1e-9);

    // It leans out of the plane.
    drawing.curves[0].kind = CurveKind::Ellipse { centre: 0, major: Vec3::new(4.0, 0.0, 3.0), minor: 2.0, ends: None };
    assert_eq!(self::fault(&drawing, &shorter).0, Fault::Missing);
}

#[test]
fn a_spline_starts_along_a_line() {
    let spline = CurveKind::Fitted { points: vec![1, 2, 3], closed: false, directions: [None, None] };
    let points = [(0.0, 0.0), (10.0, 0.0), (15.0, 4.0), (22.0, 5.0)];
    let mut drawing = drawing(&points, vec![line(0, 1), spline]);
    drawing.curves[0].reference = true;
    let links = Links { constraints: vec![Constraint::Tangent(0, 1)], ..Links::default() };
    solve(&mut drawing, &links).unwrap();
    let CurveKind::Fitted { directions: [start, end], .. } = drawing.curves[1].kind else { unreachable!() };
    assert!((start.unwrap() - Vec3::X).length() < 1e-9, "{start:?}");
    assert_eq!(end, None);
    for (point, (x, y)) in drawing.points.iter().zip(points) {
        near(*point, x, y);
    }
}

#[test]
fn exact_curves_stay_and_can_be_used_when_they_are_simple() {
    let around = |z: Vec3| Frame::new(Vec3::new(5.0, 0.0, 0.0), z, Vec3::X).unwrap();
    let exact = |frame: Frame| CurveKind::Exact {
        curve: Segment { curve: Exact::Circle { frame, radius: 2.0 }, start: 0.0, end: PI },
        start: 0,
        end: 1,
    };
    // From above the same half circle, once walked to the left and once to the right.
    for (z, side) in [(Vec3::Z, 1.0), (-Vec3::Z, -1.0)] {
        let mut drawing = drawing(&[(7.0, 0.0), (3.0, 0.0), (5.1, side * 2.3)], vec![exact(around(z))]);
        let before = drawing.clone();
        let links = Links {
            constraints: vec![Constraint::Coincident(2, Entity::Curve(0)), Constraint::MidPoint(2, 0)],
            ..Links::default()
        };
        solve(&mut drawing, &links).unwrap();
        near(drawing.points[2], 5.0, side * 2.0);
        assert_eq!((&drawing.points[..2], &drawing.curves), (&before.points[..2], &before.curves));
    }
    // The same half circle upright on the plane.
    let drawing = drawing(&[(7.0, 0.0), (3.0, 0.0), (5.1, 2.3)], vec![exact(around(Vec3::Y))]);
    let on = Links { constraints: vec![Constraint::Coincident(2, Entity::Curve(0))], ..Links::default() };
    assert_eq!(fault(&drawing, &on).0, Fault::Missing);
    solve(&mut drawing.clone(), &Links::default()).unwrap();
}

#[test]
fn points_off_the_plane_stay_and_cannot_be_used() {
    let mut drawing = drawing(&[(0.0, 0.0), (10.0, 1.0), (20.0, 0.0)], vec![line(0, 1), line(1, 2)]);
    drawing.points[2].z = 7.0;
    let level = |curve| Links { constraints: vec![Constraint::Horizontal(curve)], ..Links::default() };
    let (fault, text) = fault(&drawing, &level(1));
    assert_eq!(fault, Fault::Missing, "{text}");
    solve(&mut drawing, &level(0)).unwrap();
    near(drawing.points[0], 0.0, 0.5);
    near(drawing.points[1], 10.0, 0.5);
    assert_eq!(drawing.points[2], Vec3::new(20.0, 0.0, 7.0));
}

#[test]
fn what_does_not_exist_is_broken() {
    let (mut drawing, _) = rectangle();
    let broken = |links: Links| assert_eq!(fault(&drawing, &links).0, Fault::Broken);
    broken(Links { constraints: vec![Constraint::Horizontal(9)], ..Links::default() });
    broken(Links { constraints: vec![Constraint::HorizontalPoints(0, 9)], ..Links::default() });
    broken(Links { fixed: vec![Entity::Point(4)], ..Links::default() });
    drawing.curves.push(Curve { kind: line(0, 4), construction: true, reference: false });
    assert_eq!(fault(&drawing, &Links::default()).0, Fault::Broken);
}

#[test]
fn a_drawing_can_be_measured() {
    let (drawing, links) = rectangle();
    let sketch = Sketch::of(&drawing, &links).unwrap();
    assert_eq!(sketch.state().unwrap().free, 0);
    let side = sketch.measure(&apart(0, 1)).unwrap();
    assert!((side - 9.0f64.hypot(0.5)).abs() < 1e-12, "{side}");
}

#[test]
fn formulas_drive_a_drawing() {
    let (mut drawing, mut links) = rectangle();
    let names = [("width".to_string(), 0), ("height".to_string(), 1)];
    let mut formulas = Formulas::default();
    formulas.set("width", "3 * height + 1 cm").unwrap();
    let (state, _) = solve_by(&mut drawing, &mut links, &names, &formulas).unwrap();
    // 3 * 5 + 10 = 25
    near(drawing.points[2], 25.0, 5.0);
    assert_eq!(links.dimensions[0].value, 25.0);
    assert!(state.is_fully_defined());
    // An error changes neither the drawing nor its dimensions.
    let before = (drawing.clone(), links.clone());
    formulas.set("width", "height - 10").unwrap();
    assert_eq!(solve_by(&mut drawing, &mut links, &names, &formulas).unwrap_err().fault, Fault::Refused);
    assert_eq!((drawing, links), before);
}
