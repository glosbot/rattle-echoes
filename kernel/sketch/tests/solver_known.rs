// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sketches on which an earlier solver was tested, one of another method, with its results.

mod solver_check;

use num::Vec2;
use sketch::solver::{Along, Constraint, CurveId, Entity, Link, PointId, Shape, Size, Sketch, State};
use solver_check::{circle, conflict, gap};

fn aligned(from: PointId, to: PointId) -> Size {
    Size::Distance { from, to, along: Along::Aligned }
}

/// A dimension that also says to which side: `to` is `value` right of or above `from`.
fn signed(sketch: &mut Sketch, from: PointId, to: PointId, along: Along, value: f64) {
    let way = sketch.points[to].at - sketch.points[from].at;
    let now = if along == Along::Horizontal { way.x } else { way.y };
    assert!(now * value >= 0.0, "the sketch starts on the side that is wanted");
    sketch.dimension(Size::Distance { from, to, along }, value.abs());
}

/// Four lines from the lower left corner, counter-clockwise: constraint 0 to 3 keep bottom and top horizontal, right
/// and left vertical.
fn rectangle(sketch: &mut Sketch, x: f64, y: f64, w: f64, h: f64) -> ([PointId; 4], [CurveId; 4]) {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|(x, y)| sketch.point(x, y));
    let l = [0, 1, 2, 3].map(|i| sketch.line(p[i], p[(i + 1) % 4]));
    for (line, horizontal) in [(l[0], true), (l[2], true), (l[1], false), (l[3], false)] {
        sketch.constrain(if horizontal { Constraint::Horizontal(line) } else { Constraint::Vertical(line) });
    }
    (p, l)
}

fn fix(sketch: &mut Sketch, point: PointId) {
    let at = sketch.points[point].at;
    sketch.constrain(Constraint::Place(point, at));
}

fn near(sketch: &Sketch, point: PointId, x: f64, y: f64) {
    let at = sketch.points[point].at;
    assert!((at - Vec2::new(x, y)).length() < 1e-9, "point {point} is at {at:?}, not at {x}, {y}");
}

fn solved(sketch: &mut Sketch) -> State {
    let state = sketch.solve().unwrap();
    assert!(gap(sketch) <= 1e-9);
    state
}

fn defined(state: &State) -> bool {
    state.is_fully_defined() && !state.is_over_constrained() && state.loose.is_empty()
}

#[test]
fn rectangle_follows_its_dimensions() {
    let mut s = Sketch::default();
    let (p, _) = rectangle(&mut s, 0.0, 0.0, 70.0, 30.0);
    fix(&mut s, p[0]);
    let (w, h) = (s.dimension(aligned(p[0], p[1]), 80.0), s.dimension(aligned(p[1], p[2]), 40.0));
    assert!(defined(&solved(&mut s)));
    near(&s, p[2], 80.0, 40.0);
    (s.dimensions[w].value, s.dimensions[h].value) = (120.0, 25.0);
    assert!(defined(&solved(&mut s)));
    for (point, x, y) in [(p[0], 0.0, 0.0), (p[1], 120.0, 0.0), (p[2], 120.0, 25.0), (p[3], 0.0, 25.0)] {
        near(&s, point, x, y);
    }
}

#[test]
fn rectangle_free_repeated_and_contradictory() {
    let mut s = Sketch::default();
    let (p, l) = rectangle(&mut s, 0.0, 0.0, 10.0, 10.0);
    let state = solved(&mut s);
    assert_eq!((state.free, state.repeated.len()), (4, 0));
    assert_eq!(state.loose.len(), 8);
    fix(&mut s, p[0]);
    s.dimension(aligned(p[0], p[1]), 10.0);
    s.dimension(aligned(p[1], p[2]), 10.0);
    let equal = s.constrain(Constraint::Equal(l[0], l[1]));
    let state = solved(&mut s);
    assert!(state.is_fully_defined() && state.is_over_constrained());
    assert!(state.involved.contains(&Link::Constraint(equal)));

    let mut s = Sketch::default();
    let (p, _) = rectangle(&mut s, 0.0, 0.0, 10.0, 10.0);
    fix(&mut s, p[0]);
    s.dimension(aligned(p[0], p[1]), 10.0);
    s.dimension(aligned(p[2], p[3]), 20.0);
    s.dimension(aligned(p[1], p[2]), 10.0);
    let links = conflict(&mut s);
    assert_eq!(links, [Link::Constraint(2), Link::Constraint(3), Link::Dimension(0), Link::Dimension(1)]);
}

#[test]
fn slot_with_tangent_arcs() {
    let mut s = Sketch::default();
    let [a, b, c, d, right, left] =
        [(0.0, -5.0), (30.0, -5.0), (30.0, 5.0), (0.0, 5.0), (30.0, 0.0), (0.0, 0.0)].map(|(x, y)| s.point(x, y));
    let (bottom, top) = (s.line(a, b), s.line(c, d));
    let (end, start) = (s.arc(right, b, c), s.arc(left, d, a));
    fix(&mut s, left);
    s.constrain(Constraint::Horizontal(bottom));
    for (line, arc) in [(bottom, end), (top, end), (bottom, start), (top, start)] {
        s.constrain(Constraint::Tangent(line, arc));
    }
    s.dimension(Size::Radius(end), 6.0);
    signed(&mut s, left, right, Along::Horizontal, 40.0);
    s.constrain(Constraint::Equal(start, end));
    assert!(defined(&solved(&mut s)));
    for (point, x, y) in [(a, 0.0, -6.0), (b, 40.0, -6.0), (c, 40.0, 6.0), (d, 0.0, 6.0), (right, 40.0, 0.0)] {
        near(&s, point, x, y);
    }
}

#[test]
fn plate_with_a_hole() {
    let mut s = Sketch::default();
    let (p, _) = rectangle(&mut s, 0.0, 0.0, 100.0, 60.0);
    fix(&mut s, p[0]);
    s.dimension(aligned(p[0], p[1]), 100.0);
    s.dimension(aligned(p[1], p[2]), 60.0);
    let centre = s.point(50.0, 30.0);
    let hole = s.circle(centre, 10.0);
    let state = solved(&mut s);
    assert_eq!(state.free, 3);
    assert_eq!(state.loose, [Entity::Point(centre), Entity::Curve(hole)]);
    fix(&mut s, centre);
    s.dimension(Size::Diameter(hole), 20.0);
    assert!(defined(&solved(&mut s)));
}

/// A plate that is 60 x 30 by its dimensions and drawn as 55 x 25, its top as long as `top`.
fn plate(top: f64) -> (Sketch, [Link; 5]) {
    let mut s = Sketch::default();
    let (p, _) = rectangle(&mut s, 0.0, 0.0, 55.0, 25.0);
    fix(&mut s, p[0]);
    let width = s.dimension(aligned(p[0], p[1]), 60.0);
    let height = s.dimension(aligned(p[1], p[2]), 30.0);
    let top = s.dimension(aligned(p[2], p[3]), top);
    let centre = s.point(20.0, 12.0);
    let hole = s.circle(centre, 5.0);
    s.dimension(Size::Diameter(hole), 8.0);
    let [width, height, top] = [width, height, top].map(Link::Dimension);
    (s, [Link::Constraint(2), Link::Constraint(3), width, height, top])
}

#[test]
fn what_contradicts_or_repeats_is_named() {
    let (mut s, [right, left, width, _, top]) = plate(60.0);
    let state = solved(&mut s);
    assert_eq!(state.repeated, [top]);
    assert_eq!(state.involved, [right, left, width, top]);
    for more in [0.001, 1.0, 40.0] {
        let (mut s, [right, left, width, _, top]) = plate(60.0 + more);
        assert_eq!(conflict(&mut s), [right, left, width, top], "the top is {more} longer");
    }
    // So much that even the height suffers from the best compromise.
    let (mut s, all) = plate(260.0);
    assert_eq!(conflict(&mut s), all);
}

#[test]
fn without_any_one_of_them_there_is_no_contradiction() {
    for left_out in 0..4 {
        let (mut s, [right, left, width, _, top]) = plate(61.0);
        match [right, left, width, top][left_out] {
            Link::Constraint(i) => drop(s.constraints.remove(i)),
            Link::Dimension(i) => drop(s.dimensions.remove(i)),
        }
        solved(&mut s);
    }
}

#[test]
fn a_radius_said_twice() {
    let mut s = Sketch::default();
    let [o, a, b] = [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)].map(|(x, y)| s.point(x, y));
    let arc = s.arc(o, a, b);
    let r = Link::Dimension(s.dimension(Size::Radius(arc), 10.0));
    let d = Link::Dimension(s.dimension(aligned(o, b), 10.0));
    let state = solved(&mut s);
    assert_eq!((state.repeated, state.involved), (vec![d], vec![r, d]));
    assert_eq!(circle(&s, arc).1, 10.0);
}

#[test]
fn a_line_without_length_is_not_perpendicular() {
    let mut s = Sketch::default();
    let [a, b, c, d] = [(0.0, 0.0), (10.0, 0.0), (5.0, 5.0), (5.0, 5.0)].map(|(x, y)| s.fixed_point(x, y));
    let (one, two) = (s.line(a, b), s.line(c, d));
    s.constrain(Constraint::Perpendicular(one, two));
    let before = s.clone();
    assert!(s.solve().is_err());
    assert_eq!(s, before);
}

#[test]
fn spline_through_fixed_points() {
    let mut s = Sketch::default();
    let points = [(8.0, 0.0), (6.0, 7.0), (-5.0, 6.0), (-9.0, -1.0), (-2.0, -8.0), (6.0, -6.0)];
    let points: Vec<PointId> = points.iter().map(|&(x, y)| s.point(x, y)).collect();
    for &point in &points {
        fix(&mut s, point);
    }
    s.curve(Shape::Control { points, degree: 3, closed: true });
    assert!(defined(&solved(&mut s)));
}

#[test]
fn spline_tangent_to_a_line_and_an_arc() {
    let mut s = Sketch::default();
    let start = s.fixed_point(-5.0, 0.0);
    let points = [(0.0, 0.0), (1.0, 1.0), (3.0, 2.0), (5.0, 0.0)].map(|(x, y)| s.point(x, y));
    let [b, c1, c2, e] = points;
    s.points[b].fixed = true;
    let line = s.line(start, b);
    let spline = s.curve(Shape::Control { points: points.to_vec(), degree: 3, closed: false });
    let (o, f) = (s.fixed_point(5.0, -3.0), s.fixed_point(8.0, -3.0));
    let arc = s.arc(o, f, e);
    s.constrain(Constraint::Tangent(spline, line));
    s.constrain(Constraint::Tangent(spline, arc));
    solved(&mut s);
    let at = |p: PointId| s.points[p].at;
    assert!((at(c1) - at(b)).y.abs() < 1e-9);
    assert!((at(c2) - at(e)).dot(at(e) - at(o)).abs() < 1e-9);
}

#[test]
fn every_free_spline_point_can_move_in_two_directions() {
    for (count, held, free) in [(4, 0, 8), (5, 0, 10), (5, 2, 6), (6, 6, 0)] {
        let mut s = Sketch::default();
        let points: Vec<PointId> = (0..count).map(|i| s.point(10.0 * f64::from(i), 5.0 * f64::from(i % 2))).collect();
        for &point in &points[..held] {
            fix(&mut s, point);
        }
        s.curve(Shape::Control { points, degree: 3, closed: false });
        assert_eq!(solved(&mut s).free, free);
    }
}

#[test]
fn cap_of_a_spline() {
    let mut s = Sketch::default();
    let [a, b, c1, c2] = [(0.0, 0.0), (40.0, 0.0), (40.0, 15.0), (0.0, 15.0)].map(|(x, y)| s.point(x, y));
    let base = s.line(a, b);
    s.curve(Shape::Control { points: vec![b, c1, c2, a], degree: 3, closed: false });
    fix(&mut s, a);
    signed(&mut s, a, b, Along::Horizontal, 40.0);
    s.constrain(Constraint::Horizontal(base));
    signed(&mut s, b, c1, Along::Vertical, 15.0);
    signed(&mut s, a, c2, Along::Vertical, 15.0);
    signed(&mut s, b, c1, Along::Horizontal, 0.0);
    signed(&mut s, a, c2, Along::Horizontal, 0.0);
    assert!(defined(&solved(&mut s)));
}

#[test]
fn arch_on_a_line() {
    for span in [30.0, 42.0] {
        let mut s = Sketch::default();
        let [a, b, c1, c2, c3] =
            [(0.0, 0.0), (30.0, 0.0), (38.0, 0.0), (30.0, 20.0), (0.0, 20.0)].map(|(x, y)| s.point(x, y));
        let base = s.line(a, b);
        let curve = s.curve(Shape::Control { points: vec![b, c1, c2, c3, a], degree: 3, closed: false });
        fix(&mut s, a);
        s.constrain(Constraint::Horizontal(base));
        signed(&mut s, a, b, Along::Horizontal, span);
        s.constrain(Constraint::Tangent(curve, base));
        signed(&mut s, b, c1, Along::Horizontal, 8.0);
        fix(&mut s, c2);
        fix(&mut s, c3);
        assert!(defined(&solved(&mut s)));
        near(&s, c1, span + 8.0, 0.0);
    }
}

#[test]
fn rail_with_a_tangent_bend() {
    for (length, radius, centre) in [(30.0, 20.0, (30.0, 20.0)), (20.0, 10.0, (20.0, 10.0)), (20.0, 7.0, (20.0, 7.0))] {
        let mut s = Sketch::default();
        let places = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (50.0, 20.0), (50.0, 50.0)];
        let [a, b, o, c, d] = places.map(|(x, y)| s.point(x, y));
        let (first, bend, second) = (s.line(a, b), s.arc(o, b, c), s.line(c, d));
        fix(&mut s, a);
        s.constrain(Constraint::Horizontal(first));
        s.dimension(aligned(a, b), length);
        s.constrain(Constraint::Vertical(second));
        s.dimension(aligned(c, d), length);
        s.constrain(Constraint::Tangent(first, bend));
        s.constrain(Constraint::Tangent(second, bend));
        s.dimension(Size::Radius(bend), radius);
        assert!(defined(&solved(&mut s)));
        near(&s, o, centre.0, centre.1);
        near(&s, d, length + radius, radius + length);
    }
}
