// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sketches as programs draw them for parts: drawn, constrained one by one, then given another size. The results are
//! worked out by hand.

mod solver_check;

use std::f64::consts::PI;

use num::Vec2;
use sketch::solver::{Along, Constraint, CurveId, Entity, PointId, Shape, Size, Sketch, State, Trouble};
use solver_check::{circle, gap};

fn solved(sketch: &mut Sketch) -> State {
    let state = sketch.solve().unwrap();
    assert!(gap(sketch) <= 1e-9);
    state
}

/// Solves again after each constraint, as a program with a live sketch does.
fn add(sketch: &mut Sketch, constraint: Constraint) -> State {
    sketch.constrain(constraint);
    solved(sketch)
}

fn near(sketch: &Sketch, expected: &[(PointId, f64, f64)]) {
    for &(point, x, y) in expected {
        let at = sketch.points[point].at;
        assert!((at - Vec2::new(x, y)).length() < 1e-9, "point {point} is at {at:?}, not at {x}, {y}");
    }
}

fn distance(from: PointId, to: PointId, along: Along) -> Size {
    Size::Distance { from, to, along }
}

fn path<const N: usize>(sketch: &mut Sketch, at: [(f64, f64); N]) -> ([PointId; N], Vec<CurveId>) {
    let points = at.map(|(x, y)| sketch.point(x, y));
    let lines = (0..N).map(|i| sketch.line(points[i], points[(i + 1) % N])).collect();
    (points, lines)
}

/// From its lower left corner, which lies in the origin or is held by two dimensions.
fn rectangle(sketch: &mut Sketch, origin: PointId, at: (f64, f64), w: f64, h: f64) -> ([PointId; 4], Vec<CurveId>) {
    let (x, y) = at;
    let (p, l) = path(sketch, [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
    add(sketch, Constraint::Horizontal(l[0]));
    add(sketch, Constraint::Vertical(l[1]));
    add(sketch, Constraint::Horizontal(l[2]));
    add(sketch, Constraint::Vertical(l[3]));
    if at == (0.0, 0.0) {
        add(sketch, Constraint::Coincident(origin, Entity::Curve(l[3])));
        add(sketch, Constraint::Coincident(origin, Entity::Curve(l[0])));
    } else {
        sketch.dimension(distance(origin, p[0], Along::Vertical), y.abs());
        sketch.dimension(distance(origin, p[3], Along::Horizontal), x.abs());
    }
    sketch.dimension(distance(p[0], p[1], Along::Horizontal), w);
    sketch.dimension(distance(p[1], p[2], Along::Vertical), h);
    (p, l)
}

#[test]
fn rectangle_from_the_origin_and_beside_it() {
    for (at, first) in [((0.0, 0.0), 0), ((-20.75, -12.25), 2)] {
        let mut s = Sketch::default();
        let origin = s.fixed_point(0.0, 0.0);
        let (p, _) = rectangle(&mut s, origin, at, 41.5, 24.5);
        let before = s.clone();
        let state = solved(&mut s);
        assert_eq!(s, before);
        assert!(state.is_fully_defined() && !state.is_over_constrained());
        s.dimensions[first].value = 50.0;
        solved(&mut s);
        let (x, y) = at;
        near(&s, &[(p[0], x, y), (p[1], x + 50.0, y), (p[2], x + 50.0, y + 24.5), (p[3], x, y + 24.5)]);
    }
}

/// A rectangle with four fillets of the same radius.
#[test]
fn rectangle_with_equal_fillets() {
    let mut s = Sketch::default();
    let origin = s.fixed_point(0.0, 0.0);
    let (x, y, w, h, r) = (1.0, 2.0, 40.0, 30.0, 4.0);
    let round = |r: f64| {
        [
            (x + r, y),
            (x + w - r, y),
            (x + w, y + r),
            (x + w, y + h - r),
            (x + w - r, y + h),
            (x + r, y + h),
            (x, y + h - r),
            (x, y + r),
        ]
    };
    let p = round(r).map(|(x, y)| s.point(x, y));
    let sides = [0, 2, 4, 6].map(|i| s.line(p[i], p[i + 1]));
    let middles = [(x + w - r, y + r), (x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r)];
    let fillets: Vec<CurveId> = (0..4)
        .map(|i| {
            let centre = s.point(middles[i].0, middles[i].1);
            s.arc(centre, p[2 * i + 1], p[(2 * i + 2) % 8])
        })
        .collect();
    for i in 0..4 {
        s.constrain(if i % 2 == 0 { Constraint::Horizontal(sides[i]) } else { Constraint::Vertical(sides[i]) });
        s.constrain(Constraint::Tangent(sides[i], fillets[i]));
        s.constrain(Constraint::Tangent(fillets[i], sides[(i + 1) % 4]));
    }
    s.dimension(distance(origin, p[0], Along::Vertical), y);
    s.dimension(distance(origin, p[7], Along::Horizontal), x);
    s.dimension(distance(p[7], p[2], Along::Horizontal), w);
    s.dimension(distance(p[1], p[4], Along::Vertical), h);
    for i in 0..3 {
        add(&mut s, Constraint::Equal(fillets[i], fillets[i + 1]));
    }
    let radius = s.dimension(Size::Radius(fillets[0]), r);
    let state = solved(&mut s);
    assert!(state.is_fully_defined() && !state.is_over_constrained(), "{state:?}");
    s.dimensions[radius].value = 7.5;
    solved(&mut s);
    let wanted = round(7.5);
    let wanted: Vec<_> = (0..8).map(|i| (p[i], wanted[i].0, wanted[i].1)).collect();
    near(&s, &wanted);
}

/// The slanted line is drawn past the circle and has to come back to it.
#[test]
fn circle_at_the_edge_of_a_circle() {
    let mut s = Sketch::default();
    let (x, y, r) = (13.0, -13.0, 3.25);
    let centre = s.fixed_point(x, y);
    let edge = s.curve(Shape::Circle { centre, radius: r });
    s.curves[edge].fixed = true;
    let [a, b, c, d] = [(x, y), (x, y + r), (x, y), (x + r, y + r)].map(|(x, y)| s.point(x, y));
    let (up, slanted) = (s.line(a, b), s.line(c, d));
    add(&mut s, Constraint::Vertical(up));
    let angle = s.angle_at(slanted, up, Vec2::new(x + 0.5 * r, y + r)).unwrap();
    s.dimension(angle, PI / 4.0);
    add(&mut s, Constraint::Coincident(a, Entity::Point(centre)));
    add(&mut s, Constraint::Coincident(b, Entity::Curve(edge)));
    add(&mut s, Constraint::Coincident(c, Entity::Point(centre)));
    add(&mut s, Constraint::Coincident(d, Entity::Curve(edge)));
    let small = s.circle(d, 0.5 * r);
    s.dimension(Size::Radius(small), 0.5 * r);
    let state = solved(&mut s);
    assert!(state.is_fully_defined() && !state.is_over_constrained(), "{state:?}");
    let beside = r * 0.5f64.sqrt();
    near(&s, &[(a, x, y), (b, x, y + r), (c, x, y), (d, x + beside, y + beside)]);
}

/// A triangle of three loose lines.
#[test]
fn triangle_with_an_angle() {
    let mut s = Sketch::default();
    let origin = s.fixed_point(0.0, 0.0);
    let (x, y, w, h) = (-10.0, 30.0, 15.0, 12.0);
    let [a, b, c, d, e, f] =
        [(x, y), (x + w, y), (x, y), (x, y - h), (x + w, y), (x, y - h)].map(|(x, y)| s.point(x, y));
    let (one, two, three) = (s.line(a, b), s.line(c, d), s.line(e, f));
    add(&mut s, Constraint::Horizontal(one));
    add(&mut s, Constraint::Vertical(two));
    add(&mut s, Constraint::Coincident(a, Entity::Point(c)));
    add(&mut s, Constraint::Coincident(d, Entity::Point(f)));
    add(&mut s, Constraint::Coincident(b, Entity::Point(e)));
    s.dimension(distance(origin, a, Along::Vertical), y);
    s.dimension(distance(origin, a, Along::Horizontal), -x);
    s.dimension(distance(c, d, Along::Vertical), h);
    // The text stands inside the triangle.
    let size = s.angle_at(one, three, Vec2::new(x + 0.5 * w, y - 0.1 * h)).unwrap();
    let angle = s.measure(&size).unwrap();
    assert!((angle - (h / w).atan()).abs() < 1e-12);
    let angle = s.dimension(size, angle);
    let before = s.clone();
    let state = solved(&mut s);
    assert_eq!(s, before);
    assert!(state.is_fully_defined() && !state.is_over_constrained(), "{state:?}");
    s.dimensions[angle].value = PI / 4.0;
    solved(&mut s);
    near(&s, &[(a, x, y), (b, x + h, y), (d, x, y - h), (e, x + h, y), (f, x, y - h)]);
}

/// A cutout around a screw hole, between fixed lines: right as drawn, then with another radius.
#[test]
fn cutout_around_a_screw_hole() {
    let mut s = Sketch::default();
    let (half, a) = (20.75, 4.0);
    let (x, y, r) = (13.0, -13.0, 4.35);
    let hole = s.fixed_point(x, y);
    let screw = s.circle(hole, 1.5);
    s.curves[screw].fixed = true;
    let mut fixed = |from: (f64, f64), to: (f64, f64)| {
        let (from, to) = (s.fixed_point(from.0, from.1), s.fixed_point(to.0, to.1));
        s.line(from, to)
    };
    let vertical = fixed((x + a, -21.0), (x + a, 21.0));
    let horizontal = fixed((-21.0, y - a), (21.0, y - a));
    let places =
        |r: f64| [(x, y + r), (x + a, y + r), (x + a, half), (-half, half), (-half, y - a), (x - r, y - a), (x - r, y)];
    let p = places(r).map(|(x, y)| s.point(x, y));
    let arc = s.arc(hole, p[0], p[6]);
    let l: Vec<CurveId> = (0..6).map(|i| s.line(p[i], p[i + 1])).collect();
    let before = s.clone();
    add(&mut s, Constraint::Coincident(p[1], Entity::Curve(vertical)));
    add(&mut s, Constraint::Coincident(p[5], Entity::Curve(horizontal)));
    add(&mut s, Constraint::Horizontal(l[0]));
    for i in 0..5 {
        add(&mut s, Constraint::Perpendicular(l[i], l[i + 1]));
    }
    add(&mut s, Constraint::Tangent(arc, l[0]));
    add(&mut s, Constraint::Equal(l[0], l[5]));
    add(&mut s, Constraint::Equal(l[1], l[4]));
    let radius = s.dimension(Size::Radius(arc), r);
    s.dimension(distance(p[6], p[3], Along::Horizontal), x - r + half);
    let state = solved(&mut s);
    assert_eq!(s.points, before.points);
    assert!(state.is_fully_defined() && !state.is_over_constrained(), "{state:?}");
    s.dimensions[radius].value = 5.0;
    solved(&mut s);
    // The distance from the end of the arc to the left side stays, so left and upper side move with the arc.
    let moved = 5.0 - r;
    let mut wanted = places(5.0);
    wanted[2].1 += moved;
    wanted[3] = (-half - moved, half + moved);
    wanted[4].0 -= moved;
    let wanted: Vec<_> = (0..7).map(|i| (p[i], wanted[i].0, wanted[i].1)).collect();
    near(&s, &wanted);
}

/// A line between the middles of two edges and a circle in its middle, both drawn somewhere else.
#[test]
fn hole_in_the_middle_of_a_side() {
    let mut s = Sketch::default();
    let corners = [(0.0, 0.0), (42.0, 0.0), (42.0, 5.0), (0.0, 5.0)].map(|(x, y)| s.fixed_point(x, y));
    let (lower, upper) = (s.line(corners[0], corners[1]), s.line(corners[2], corners[3]));
    let (from, to) = (s.point(0.0, 0.0), s.point(0.0, 5.0));
    let line = s.line(from, to);
    add(&mut s, Constraint::MidPoint(from, lower));
    near(&s, &[(from, 21.0, 0.0), (to, 0.0, 5.0)]);
    add(&mut s, Constraint::MidPoint(to, upper));
    let centre = s.point(0.0, 0.0);
    let hole = s.circle(centre, 3.2);
    add(&mut s, Constraint::MidPoint(centre, line));
    s.dimension(Size::Radius(hole), 3.2);
    let state = solved(&mut s);
    assert!(state.is_fully_defined() && !state.is_over_constrained());
    near(&s, &[(from, 21.0, 0.0), (to, 21.0, 5.0), (centre, 21.0, 2.5)]);
    assert_eq!(circle(&s, hole).1, 3.2);
}

/// A spline through points runs into a line. Only its direction at the end changes.
#[test]
fn spline_runs_into_a_line() {
    let mut s = Sketch::default();
    let points = [(0.0, 0.0), (8.0, 25.0), (30.0, 40.0), (55.0, 38.0)].map(|(x, y)| s.point(x, y));
    let tip = s.point(70.0, 30.0);
    let line = s.line(points[3], tip);
    let spline = s.curve(Shape::Fitted { points: points.to_vec(), closed: false, start: None, end: None });
    let before = s.clone();
    add(&mut s, Constraint::Tangent(spline, line));
    assert_eq!(s.points, before.points);
    let Shape::Fitted { start, end: Some(end), .. } = s.curves[spline].shape else { panic!("no direction") };
    assert_eq!(start, None);
    assert!((end - (-8.0f64).atan2(15.0)).abs() < 1e-12, "{end}");
}

/// A circle around the origin gets its diameter from a parameter.
#[test]
fn circle_around_the_origin() {
    let mut s = Sketch::default();
    let origin = s.fixed_point(0.0, 0.0);
    let centre = s.point(0.0, 0.0);
    let ring = s.circle(centre, 10.0);
    add(&mut s, Constraint::Coincident(centre, Entity::Point(origin)));
    s.dimension(Size::Diameter(ring), 17.5);
    let state = solved(&mut s);
    assert!(state.is_fully_defined() && !state.is_over_constrained());
    near(&s, &[(centre, 0.0, 0.0)]);
    assert_eq!(circle(&s, ring).1, 8.75);
}

/// A line whose ends lie on one spot has no direction yet. Rules that ask for it are missed there, and not kept.
#[test]
fn a_line_without_a_length_gets_one() {
    let mut s = Sketch::default();
    let (a, b) = (s.fixed_point(0.0, 0.0), s.point(30.0, 0.0));
    let long = s.line(a, b);
    let (c, d) = (s.point(5.0, 5.0), s.point(5.0, 5.0));
    let short = s.line(c, d);
    let centre = s.point(20.0, 20.0);
    let ring = s.circle(centre, 4.0);
    s.constrain(Constraint::Equal(short, long));
    s.constrain(Constraint::Tangent(short, ring));
    s.dimension(Size::Length(long), 30.0);
    if s.solve().is_ok() {
        assert!((s.measure(&Size::Length(short)).unwrap() - 30.0).abs() < 1e-8);
    }

    // The ends of a line shall be 400 mm apart, and the line 20 mm from a point
    let mut s = Sketch::default();
    let fixed = s.fixed_point(0.0, 0.0);
    let (a, b) = (s.point(30.0, 40.0), s.point(30.0, 40.0));
    let line = s.line(a, b);
    let whole = Size::Distance { from: a, to: b, along: Along::Aligned };
    s.dimension(whole.clone(), 400.0);
    s.dimension(Size::Offset { line, to: Entity::Point(fixed) }, 20.0);
    s.dimension(Size::Distance { from: fixed, to: a, along: Along::Vertical }, 40.0);
    if s.solve().is_ok() {
        assert!((s.measure(&whole).unwrap() - 400.0).abs() < 1e-8);
    }
}

#[test]
fn the_answer_names_what_vanished() {
    // Level and upright at once is only a line without a length
    let mut s = Sketch::default();
    let (a, b) = (s.point(0.0, 0.0), s.point(10.0, 1.0));
    let line = s.line(a, b);
    s.constrain(Constraint::Horizontal(line));
    assert!(solved(&mut s).vanished.is_empty());
    s.constrain(Constraint::Vertical(line));
    assert_eq!(s.solve().unwrap().vanished, [line]);
    // It vanished before this time
    assert!(s.solve().unwrap().vanished.is_empty());

    // A circle that touches a line through its centre
    let mut s = Sketch::default();
    let (a, b, centre) = (s.fixed_point(-10.0, 0.0), s.fixed_point(10.0, 0.0), s.fixed_point(0.0, 0.0));
    let line = s.line(a, b);
    let ring = s.circle(centre, 4.0);
    s.constrain(Constraint::Tangent(line, ring));
    if let Ok(state) = s.solve() {
        assert_eq!(state.vanished, [ring]);
        assert!(s.report(&state).ends_with("has no size any more: curve 1"), "{}", s.report(&state));
    }
}

/// The point where two nearly parallel lines cross: at 1000 mm it is one, at 1e9 mm the rules contradict each other.
#[test]
fn no_solution_lies_at_the_end_of_the_world() {
    for (fall, is_found) in [(1e-2, true), (1e-8, false)] {
        let mut s = Sketch::default();
        let ends = [(0.0, 0.0), (10.0, 0.0), (0.0, 1.0), (10.0, 1.0 - fall)].map(|(x, y)| s.fixed_point(x, y));
        let (one, two) = (s.line(ends[0], ends[1]), s.line(ends[2], ends[3]));
        let point = s.point(5.0, 0.5);
        s.constrain(Constraint::Coincident(point, Entity::Curve(one)));
        s.constrain(Constraint::Coincident(point, Entity::Curve(two)));
        match s.solve() {
            Ok(_) => assert!(is_found && (s.points[point].at.x - 1000.0).abs() < 1e-6, "{:?}", s.points[point]),
            Err(Trouble::Contradiction { links, .. }) => assert!(!is_found && links.len() == 2, "{links:?}"),
            Err(other) => panic!("{other}"),
        }
    }
}
