// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving a part of a drawing.

use geom::{Curve as Shape, Segment};
use num::{Fault, Matrix, Vec3};
use sketch::solver::Entity;
use sketch::{Curve, CurveKind, Drawing};

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn add(drawing: &mut Drawing, kind: CurveKind) -> Entity {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    Entity::Curve(drawing.curves.len() - 1)
}

/// A quarter turn to the left around the origin, then 5 to the right.
fn turn() -> Matrix {
    Matrix { x: v(0.0, 1.0), y: v(-1.0, 0.0), z: Vec3::Z, origin: v(5.0, 0.0) }
}

/// Two lines in a row, an arc at the end of the second one, and a circle for itself.
fn drawing() -> Drawing {
    let mut own = Drawing::default();
    let points: Vec<u32> = [v(1.0, 0.0), v(2.0, 0.0), v(4.0, 0.0), v(4.0, 1.0), v(5.0, 1.0), v(9.0, 9.0)]
        .into_iter()
        .map(|p| own.point(p))
        .collect();
    add(&mut own, CurveKind::Line { start: points[0], end: points[1] });
    add(&mut own, CurveKind::Line { start: points[1], end: points[2] });
    add(&mut own, CurveKind::Arc { centre: points[3], start: points[2], end: points[4] });
    add(&mut own, CurveKind::Circle { centre: points[5], radius: 1.5 });
    own
}

#[test]
fn what_is_moved_takes_the_end_of_its_neighbour_along() {
    let mut own = drawing();
    let moved = own.shift(&[Entity::Curve(0), Entity::Curve(3)], &turn()).unwrap();
    assert_eq!(moved, [0, 1, 5].map(Entity::Point));
    assert_eq!(own.points, [v(5.0, 1.0), v(5.0, 2.0), v(4.0, 0.0), v(4.0, 1.0), v(5.0, 1.0), v(-4.0, 9.0)]);
    assert_eq!(own.curves, drawing().curves);
    // A point that is named beside its curve moves once.
    let mut own = drawing();
    own.shift(&[Entity::Point(1), Entity::Curve(0), Entity::Curve(0)], &turn()).unwrap();
    assert_eq!(own.points[1], v(5.0, 2.0));
}

#[test]
fn directions_turn_with_their_curves() {
    let mut own = Drawing::default();
    let [a, b, c] = [v(1.0, 0.0), v(3.0, 0.0), v(3.0, 2.0)].map(|p| own.point(p));
    let line = Segment { curve: Shape::Line { origin: v(1.0, 0.0), direction: v(1.0, 0.0) }, start: 0.0, end: 2.0 };
    let all = [
        CurveKind::Ellipse { centre: a, major: v(4.0, 0.0), minor: 1.0, ends: None },
        CurveKind::Fitted { points: vec![a, b, c], closed: false, directions: [Some(v(1.0, 0.0)), None] },
        CurveKind::Exact { curve: line, start: a, end: b },
    ]
    .map(|kind| add(&mut own, kind));
    let before = own.clone();
    assert_eq!(own.shift(&all[..2], &turn()).unwrap_err().fault, Fault::Missing);
    assert_eq!(own, before);
    own.shift(&all, &turn()).unwrap();
    assert_eq!(own.points, [v(5.0, 1.0), v(5.0, 3.0), v(3.0, 3.0)]);
    let kinds: Vec<&CurveKind> = own.curves.iter().map(|curve| &curve.kind).collect();
    assert!(matches!(kinds[0], CurveKind::Ellipse { major, .. } if *major == v(0.0, 4.0)));
    assert!(matches!(kinds[1], CurveKind::Fitted { directions: [Some(way), None], .. } if *way == v(0.0, 1.0)));
    let CurveKind::Exact { curve, .. } = kinds[2] else { panic!("{:?}", kinds[2]) };
    assert_eq!([curve.start_point(), curve.end_point()], [v(5.0, 1.0), v(5.0, 3.0)]);
}

#[test]
fn what_cannot_be_moved_leaves_the_drawing_as_it_was() {
    let mut own = drawing();
    own.curves[3].reference = true;
    let before = own.clone();
    let mirror = Matrix { y: v(0.0, -1.0), ..Matrix::IDENTITY };
    let larger = Matrix { x: v(2.0, 0.0), y: v(0.0, 2.0), ..Matrix::IDENTITY };
    let tipped = Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: v(0.0, 0.0) };
    let mut fault = |what: Entity, by: &Matrix| own.shift(&[what], by).unwrap_err().fault;
    for by in [mirror, larger, tipped] {
        assert_eq!(fault(Entity::Curve(0), &by), Fault::Missing);
    }
    assert_eq!(fault(Entity::Curve(1), &turn()), Fault::Missing, "the arc would keep its other end");
    assert_eq!(fault(Entity::Curve(3), &turn()), Fault::Refused, "it is a reference");
    assert_eq!(fault(Entity::Curve(4), &turn()), Fault::Refused, "it is not there");
    assert_eq!(fault(Entity::Point(6), &turn()), Fault::Refused, "it is not there");
    assert_eq!(own, before);
}
