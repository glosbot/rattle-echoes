// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and points that are taken out of a drawing: what goes, what stays, and that nobody takes them for something else.

use num::{Fault, Vec3};
use sketch::solver::{Constraint, Entity, Links, Size, Sketch, solve};
use sketch::{Curve, CurveKind, Drawing, areas, chain, offset, paths};

fn add(drawing: &mut Drawing, kind: CurveKind) -> usize {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() - 1
}

/// Two squares beside each other. They share the side from (10, 0) to (10, 10), which is curve 1.
fn squares() -> Drawing {
    let mut drawing = Drawing::default();
    let corners = [[0, 0], [10, 0], [10, 10], [0, 10], [20, 0], [20, 10]];
    let points = corners.map(|[x, y]| drawing.point(Vec3::new(f64::from(x), f64::from(y), 0.0)));
    for [start, end] in [[0, 1], [1, 2], [2, 3], [3, 0], [1, 4], [4, 5], [5, 2]] {
        add(&mut drawing, CurveKind::Line { start: points[start], end: points[end] });
    }
    drawing
}

fn sizes(drawing: &Drawing) -> Vec<f64> {
    areas(drawing).unwrap().iter().map(|area| area.size.round()).collect()
}

#[test]
fn a_curve_goes_and_the_others_keep_their_numbers() {
    let mut drawing = squares();
    assert_eq!(sizes(&drawing), [100.0, 100.0]);
    assert_eq!(drawing.erase(Entity::Curve(1), &[]).unwrap(), [Entity::Curve(1)], "both ends have other lines");
    assert!(!drawing.has(Entity::Curve(1)) && drawing.has(Entity::Curve(2)) && drawing.has(Entity::Point(1)));
    assert_eq!(sizes(&drawing), [200.0]);
    let border: Vec<u32> = areas(&drawing).unwrap()[0].borders[0].iter().map(|(curve, _)| *curve).collect();
    assert_eq!(border.len(), 6);
    assert!(!border.contains(&1));
    assert_eq!(chain(&drawing, 0, false).unwrap(), [0, 4, 5, 6, 2, 3], "a chain does not walk along it");

    let went = drawing.erase(Entity::Curve(5), &[]).unwrap();
    assert_eq!(went, [Entity::Curve(5)]);
    let went = drawing.erase(Entity::Curve(4), &[]).unwrap();
    assert_eq!(went, [Entity::Curve(4), Entity::Point(4)], "nothing hangs on this corner any more");
    let new = drawing.point(Vec3::ZERO);
    assert_eq!(new, 6, "a new point does not get the number of an old one");
}

#[test]
fn every_kind_of_curve_takes_its_own_points_with_it() {
    let segment = squares().segment(0).unwrap();
    for (kind, points) in [
        (CurveKind::Line { start: 0, end: 1 }, vec![0, 1]),
        (CurveKind::Circle { centre: 1, radius: 2.0 }, vec![1]),
        (CurveKind::Arc { centre: 2, start: 1, end: 0 }, vec![0, 1, 2]),
        (CurveKind::Ellipse { centre: 1, major: Vec3::X, minor: 0.5, ends: None }, vec![1]),
        (CurveKind::Ellipse { centre: 1, major: Vec3::X, minor: 0.5, ends: Some([2, 3]) }, vec![1, 2, 3]),
        (CurveKind::Fitted { points: vec![0, 1, 3, 0], closed: false, directions: [None; 2] }, vec![0, 1, 3]),
        (CurveKind::Control { points: vec![3, 2, 1], degree: 2, closed: false }, vec![1, 2, 3]),
        (CurveKind::Exact { curve: segment, start: 0, end: 1 }, vec![0, 1]),
    ] {
        let mut drawing = Drawing { points: squares().points, ..Drawing::default() };
        add(&mut drawing, kind.clone());
        let went = drawing.erase(Entity::Curve(0), &[]).unwrap();
        let points = points.into_iter().map(Entity::Point);
        assert_eq!(went, [Entity::Curve(0)].into_iter().chain(points).collect::<Vec<_>>(), "{kind:?}");
        assert!(sizes(&drawing).is_empty());
    }
}

#[test]
fn a_point_goes_alone_when_nothing_hangs_on_it() {
    let mut drawing = squares();
    let alone = drawing.point(Vec3::X) as usize;
    let before = drawing.clone();
    for (what, stay) in [
        (Entity::Point(0), vec![]),
        (Entity::Point(alone), vec![alone as u32]),
        (Entity::Point(99), vec![]),
        (Entity::Curve(99), vec![]),
    ] {
        assert_eq!(drawing.erase(what, &stay).unwrap_err().fault, Fault::Refused, "{what:?}");
        assert_eq!(drawing, before);
    }
    assert_eq!(drawing.erase(Entity::Point(alone), &[]).unwrap(), [Entity::Point(alone)]);
    assert!(drawing.erase(Entity::Point(alone), &[]).is_err(), "it is not there twice");

    let went = drawing.erase(Entity::Curve(0), &[]).unwrap();
    assert_eq!(went, [Entity::Curve(0)]);
    let went = drawing.erase(Entity::Curve(3), &[0]).unwrap();
    assert_eq!(went, [Entity::Curve(3)], "point 0 has nothing left, but it was asked to stay");
    assert!(drawing.has(Entity::Point(0)));
}

#[test]
fn what_was_erased_is_not_found_again() {
    let mut drawing = squares();
    drawing.erase(Entity::Curve(5), &[]).unwrap();
    drawing.erase(Entity::Curve(4), &[]).unwrap();
    assert_eq!(drawing.segment(4).unwrap_err().fault, Fault::Refused);
    assert!(paths(&drawing, &[0, 4]).is_err());
    assert!(chain(&drawing, 4, false).is_err());
    assert!(offset(&mut drawing, &[4], Vec3::ZERO, 1.0).is_err());
    add(&mut drawing, CurveKind::Line { start: 0, end: 4 });
    assert!(drawing.segment(7).is_err(), "its end was erased");
}

#[test]
fn the_solver_leaves_out_what_was_erased() {
    let mut drawing = Drawing::default();
    let points = [[0.0, 0.0], [10.0, 1.0], [3.0, 7.0], [5.0, 9.0]].map(|[x, y]| drawing.point(Vec3::new(x, y, 0.0)));
    add(&mut drawing, CurveKind::Line { start: points[0], end: points[1] });
    add(&mut drawing, CurveKind::Line { start: points[2], end: points[3] });
    let mut links = Links { fixed: vec![Entity::Point(0), Entity::Point(1)], ..Links::default() };
    assert!(!Sketch::of(&drawing, &links).unwrap().solve().unwrap().is_fully_defined());
    drawing.erase(Entity::Curve(1), &[]).unwrap();
    assert!(solve(&mut drawing, &links).unwrap().is_fully_defined(), "only the free line was loose");

    let before = drawing.clone();
    for constraint in [Constraint::Horizontal(1), Constraint::HorizontalPoints(0, 2)] {
        links.constraints = vec![constraint];
        assert_eq!(solve(&mut drawing, &links).unwrap_err().fault, Fault::Refused);
        assert_eq!(drawing, before);
    }
}

#[test]
fn a_rule_names_everything_that_it_needs() {
    let (point, curve) = (Entity::Point, Entity::Curve);
    for (constraint, needs) in [
        (Constraint::Coincident(1, curve(2)), vec![point(1), curve(2)]),
        (Constraint::MidPoint(1, 2), vec![point(1), curve(2)]),
        (Constraint::Symmetric(point(4), point(5), 6), vec![point(4), point(5), curve(6)]),
        (Constraint::Polygon { centre: 7, corners: vec![1, 2, 3] }, vec![point(7), point(1), point(2), point(3)]),
        (Constraint::Offset(vec![(1, 2), (3, 4)]), vec![curve(1), curve(2), curve(3), curve(4)]),
        (Constraint::Turned { centre: 9, angle: 1.0, copies: vec![(1, 2)] }, vec![point(9), point(1), point(2)]),
    ] {
        assert_eq!(constraint.entities(), needs);
    }
    let reach = Size::Reach { from: point(3), from_far: false, to: 5, far: true };
    assert_eq!(reach.entities(), [point(3), curve(5)]);
    assert_eq!(Size::OffsetOf(3).entities(), []);
}
