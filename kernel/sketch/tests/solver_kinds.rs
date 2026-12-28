// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every kind of constraint and dimension: a sketch worked out by hand, starts that are nearly right or far off, and a
//! contradiction whose parts are named.

mod solver_check;

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI};

use num::Vec2;
use sketch::solver::{Along, Constraint, CurveId, Entity, Link, PointId, Shape, Size, Sketch};
use solver_check::{Dice, circle, conflict, gap, shake, size, way};

struct Case {
    name: &'static str,
    sketch: Sketch,
    /// Where the points have to go, worked out by hand.
    points: Vec<(PointId, f64, f64)>,
    /// The radii of circles and arcs, worked out by hand.
    radii: Vec<(CurveId, f64)>,
    /// What contradicts the sketch.
    against: Against,
    /// Every constraint, then every dimension that the contradiction is about. The added one is not in the list.
    involved: Vec<Link>,
}

enum Against {
    Constraint(Constraint),
    Dimension(Size, f64),
    /// The point is held at a place where it cannot be.
    Place(PointId, f64, f64),
}

use Against::{Dimension, Place};

fn c(i: usize) -> Link {
    Link::Constraint(i)
}

fn d(i: usize) -> Link {
    Link::Dimension(i)
}

fn aligned(from: PointId, to: PointId) -> Size {
    Size::Distance { from, to, along: Along::Aligned }
}

fn line(sketch: &mut Sketch, a: (f64, f64), b: (f64, f64)) -> CurveId {
    let (a, b) = (sketch.point(a.0, a.1), sketch.point(b.0, b.1));
    sketch.line(a, b)
}

fn fixed_line(sketch: &mut Sketch, a: (f64, f64), b: (f64, f64)) -> CurveId {
    let line = line(sketch, a, b);
    sketch.curves[line].fixed = true;
    line
}

fn fixed_circle(sketch: &mut Sketch, centre: (f64, f64), radius: f64) -> CurveId {
    let centre = sketch.point(centre.0, centre.1);
    let circle = sketch.circle(centre, radius);
    sketch.curves[circle].fixed = true;
    circle
}

/// In most cases the points 0 and 1 are a fixed line along x, 10 long, or point 0 is a fixed centre.
fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut add =
        |name, sketch: Sketch, points: &[(PointId, f64, f64)], radii: &[(CurveId, f64)], against, involved: &[Link]| {
            let (points, radii, involved) = (points.to_vec(), radii.to_vec(), involved.to_vec());
            cases.push(Case { name, sketch, points, radii, against, involved });
        };
    let base = || {
        let mut s = Sketch::default();
        fixed_line(&mut s, (0.0, 0.0), (10.0, 0.0));
        s
    };

    let mut s = Sketch::default();
    let (a, b) = (s.point(0.0, 0.0), s.point(4.0, 2.0));
    s.constrain(Constraint::Coincident(a, Entity::Point(b)));
    s.constrain(Constraint::VerticalPoints(a, b));
    add("point on point", s, &[(a, 2.0, 1.0), (b, 2.0, 1.0)], &[], Dimension(aligned(a, b), 5.0), &[c(0)]);

    let mut s = base();
    let p = s.point(3.0, 4.0);
    s.constrain(Constraint::Coincident(p, Entity::Curve(0)));
    add("point on line", s, &[(p, 3.0, 0.0)], &[], Place(p, 3.0, 4.0), &[c(0)]);

    let mut s = Sketch::default();
    let round = fixed_circle(&mut s, (0.0, 0.0), 5.0);
    let p = s.point(6.0, 8.0);
    s.constrain(Constraint::Coincident(p, Entity::Curve(round)));
    add("point on circle", s, &[(p, 3.0, 4.0)], &[], Place(p, 6.0, 8.0), &[c(0)]);

    let mut s = Sketch::default();
    let centre = s.point(0.0, 0.0);
    let oval = s.curve(Shape::Ellipse { centre, direction: FRAC_PI_2, first: 5.0, second: 3.0, ends: None });
    s.curves[oval].fixed = true;
    let (p, q) = (s.point(0.0, 9.0), s.point(-7.0, 0.0));
    s.constrain(Constraint::Coincident(p, Entity::Curve(oval)));
    s.constrain(Constraint::Coincident(q, Entity::Curve(oval)));
    add("point on ellipse", s, &[(p, 0.0, 5.0), (q, -3.0, 0.0)], &[], Place(p, 0.0, 9.0), &[c(0)]);

    let mut s = Sketch::default();
    let p = s.point(3.0, 4.0);
    s.constrain(Constraint::Place(p, Vec2::new(1.0, 2.0)));
    add("place", s, &[(p, 1.0, 2.0)], &[], Place(p, 3.0, 4.0), &[c(0)]);

    let mut s = Sketch::default();
    let l = line(&mut s, (0.0, 0.0), (10.0, 2.0));
    s.constrain(Constraint::Horizontal(l));
    let up = Size::Distance { from: 0, to: 1, along: Along::Vertical };
    add("horizontal", s, &[(0, 0.0, 1.0), (1, 10.0, 1.0)], &[], Dimension(up, 2.0), &[c(0)]);

    let mut s = Sketch::default();
    let l = line(&mut s, (0.0, 0.0), (2.0, 10.0));
    s.constrain(Constraint::Vertical(l));
    let across = Size::Distance { from: 0, to: 1, along: Along::Horizontal };
    add("vertical", s, &[(0, 1.0, 0.0), (1, 1.0, 10.0)], &[], Dimension(across, 2.0), &[c(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.fixed_point(0.0, 0.0), s.point(10.0, 2.0));
    s.constrain(Constraint::HorizontalPoints(a, b));
    add("horizontal points", s, &[(b, 10.0, 0.0)], &[], Place(b, 10.0, 2.0), &[c(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.fixed_point(0.0, 0.0), s.point(10.0, 2.0));
    s.constrain(Constraint::VerticalPoints(a, b));
    add("vertical points", s, &[(b, 0.0, 2.0)], &[], Place(b, 10.0, 2.0), &[c(0)]);

    let mut s = base();
    let l = line(&mut s, (0.0, 5.0), (10.0, 7.0));
    s.constrain(Constraint::Parallel(0, l));
    let angle = Size::Angle { one: 0, two: l, turned: false };
    add("parallel", s, &[(2, 0.0, 6.0), (3, 10.0, 6.0)], &[], Dimension(angle, FRAC_PI_6), &[c(0)]);

    let mut s = base();
    let l = line(&mut s, (5.0, 1.0), (7.0, 9.0));
    s.constrain(Constraint::Perpendicular(0, l));
    let against = Against::Constraint(Constraint::Parallel(0, l));
    add("perpendicular", s, &[(2, 6.0, 1.0), (3, 6.0, 9.0)], &[], against, &[c(0)]);

    let mut s = Sketch::default();
    let round = fixed_circle(&mut s, (0.0, 0.0), 3.0);
    let l = line(&mut s, (-5.0, 1.0), (5.0, 1.0));
    s.constrain(Constraint::Perpendicular(l, round));
    let beside = Size::Offset { line: l, to: Entity::Point(0) };
    add("perpendicular to circle", s, &[(1, -5.0, 0.0), (2, 5.0, 0.0)], &[], Dimension(beside, 1.0), &[c(0)]);

    let mut s = base();
    let points = [(0.0, 0.0), (1.0, 4.0), (5.0, 6.0), (9.0, 1.0)].map(|(x, y)| s.point(x, y));
    let spline = s.curve(Shape::Control { points: vec![0, points[1], points[2], points[3]], degree: 3, closed: false });
    s.constrain(Constraint::Perpendicular(0, spline));
    add("perpendicular to spline", s, &[(points[1], 0.0, 4.0)], &[], Place(points[1], 1.0, 4.0), &[c(0)]);

    let mut s = base();
    let l = line(&mut s, (12.0, 1.0), (20.0, 3.0));
    s.constrain(Constraint::Collinear(0, l));
    add("collinear", s, &[(2, 12.0, 0.0), (3, 20.0, 0.0)], &[], Place(2, 12.0, 1.0), &[c(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.point(0.0, 0.0), s.point(4.0, 0.0));
    let (one, two) = (s.circle(a, 1.0), s.circle(b, 2.0));
    s.constrain(Constraint::Concentric(one, two));
    add(
        "concentric",
        s,
        &[(a, 2.0, 0.0), (b, 2.0, 0.0)],
        &[(one, 1.0), (two, 2.0)],
        Dimension(aligned(a, b), 4.0),
        &[c(0)],
    );

    let mut s = base();
    let p = s.point(0.0, 3.0);
    s.constrain(Constraint::MidPoint(p, 0));
    add("middle of a line", s, &[(p, 5.0, 0.0)], &[], Place(p, 0.0, 3.0), &[c(0)]);

    // Three quarters of a circle: its middle is opposite to the gap.
    let mut s = Sketch::default();
    let points = [(0.0, 0.0), (5.0, 0.0), (0.0, -5.0)].map(|(x, y)| s.fixed_point(x, y));
    let arc = s.arc(points[0], points[1], points[2]);
    let p = s.point(-1.0, 6.0);
    s.constrain(Constraint::MidPoint(p, arc));
    let m = 5.0 * FRAC_PI_4.sin();
    add("middle of an arc", s, &[(p, -m, m)], &[], Place(p, -1.0, 6.0), &[c(0)]);

    let mut s = Sketch::default();
    fixed_line(&mut s, (0.0, 0.0), (3.0, 4.0));
    let l = line(&mut s, (0.0, 1.0), (8.0, 1.0));
    s.constrain(Constraint::Equal(0, l));
    add("equal lines", s, &[(2, 1.5, 1.0), (3, 6.5, 1.0)], &[], Dimension(aligned(2, 3), 8.0), &[c(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.point(0.0, 0.0), s.point(20.0, 0.0));
    let (one, two) = (s.circle(a, 2.0), s.circle(b, 6.0));
    s.constrain(Constraint::Equal(one, two));
    add(
        "equal circles",
        s,
        &[(a, 0.0, 0.0), (b, 20.0, 0.0)],
        &[(one, 4.0), (two, 4.0)],
        Dimension(Size::Gap(one, two), 1.0),
        &[c(0)],
    );

    // Center and radius share the way: 4 - 1 = 2 + 1.
    let mut s = base();
    let p = s.point(3.0, 4.0);
    let round = s.circle(p, 2.0);
    s.constrain(Constraint::Tangent(0, round));
    let reach = Size::Reach { from: Entity::Curve(0), from_far: false, to: round, far: false };
    add("line and circle tangent", s, &[(p, 3.0, 3.0)], &[(round, 3.0)], Dimension(reach, 1.0), &[c(0)]);

    // 9 = 3 + 6.
    let mut s = Sketch::default();
    let one = fixed_circle(&mut s, (0.0, 0.0), 3.0);
    let p = s.point(10.0, 0.0);
    let two = s.circle(p, 5.0);
    s.constrain(Constraint::Tangent(one, two));
    let reach = Size::Reach { from: Entity::Curve(one), from_far: false, to: two, far: false };
    add("circles tangent outside", s, &[(p, 9.0, 0.0)], &[(two, 6.0)], Dimension(reach, 2.0), &[c(0)]);

    // 6 + 4 = 10.
    let mut s = Sketch::default();
    let one = fixed_circle(&mut s, (0.0, 0.0), 10.0);
    let p = s.point(5.0, 0.0);
    let two = s.circle(p, 3.0);
    s.constrain(Constraint::Tangent(one, two));
    s.dimension(Size::Radius(two), 4.0);
    add("circles tangent inside", s, &[(p, 6.0, 0.0)], &[(two, 4.0)], Place(p, 5.0, 0.0), &[c(0), d(0)]);

    let mut s = Sketch::default();
    let centre = s.point(10.0, 0.0);
    let oval = s.curve(Shape::Ellipse { centre, direction: 0.0, first: 5.0, second: 3.0, ends: None });
    s.curves[oval].fixed = true;
    let l = line(&mut s, (8.0, 4.0), (12.0, 4.0));
    s.constrain(Constraint::Tangent(l, oval));
    let away = Size::Offset { line: l, to: Entity::Point(centre) };
    add("line and ellipse tangent", s, &[(1, 8.0, 3.0), (2, 12.0, 3.0)], &[], Dimension(away, 2.0), &[c(0)]);

    let mut s = Sketch::default();
    let points = [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)].map(|(x, y)| s.fixed_point(x, y));
    let arc = s.arc(points[0], points[1], points[2]);
    let p = s.point(-6.0, 7.0);
    let l = s.line(points[2], p);
    s.constrain(Constraint::Tangent(l, arc));
    add("line tangent where an arc ends", s, &[(p, -6.0, 5.0)], &[], Place(p, -6.0, 7.0), &[c(0)]);

    // The point where they touch lies on both by constraint. The line keeps its middle: the centre goes there.
    let mut s = Sketch::default();
    let round = fixed_circle(&mut s, (0.0, 0.0), 5.0);
    let l = line(&mut s, (-4.0, 6.0), (4.0, 6.0));
    let p = s.point(0.5, 7.0);
    s.constrain(Constraint::Coincident(p, Entity::Curve(l)));
    s.constrain(Constraint::Coincident(p, Entity::Curve(round)));
    s.constrain(Constraint::Tangent(l, round));
    s.constrain(Constraint::Horizontal(l));
    let away = Size::Offset { line: l, to: Entity::Point(0) };
    add(
        "line tangent in a point on both",
        s,
        &[(1, -4.0, 5.0), (2, 4.0, 5.0), (p, 0.0, 5.0)],
        &[],
        Dimension(away, 4.0),
        &[c(0), c(1), c(2)],
    );

    let mut s = base();
    let points = [(5.0, 6.0), (1.0, 4.0), (-4.0, 1.0)].map(|(x, y)| s.point(x, y));
    let spline = s.curve(Shape::Control { points: vec![points[0], points[1], points[2], 0], degree: 3, closed: false });
    s.constrain(Constraint::Tangent(spline, 0));
    add(
        "spline tangent to line",
        s,
        &[(points[0], 5.0, 6.0), (points[2], -4.0, 0.0)],
        &[],
        Place(points[2], -4.0, 1.0),
        &[c(0)],
    );

    // Where a spline goes on from a line without a bend, three of its points lie in the line.
    let mut s = base();
    let points = [(12.0, 1.0), (15.0, -2.0), (20.0, 5.0)].map(|(x, y)| s.point(x, y));
    let spline = s.curve(Shape::Control { points: vec![1, points[0], points[1], points[2]], degree: 3, closed: false });
    s.constrain(Constraint::Smooth(0, spline));
    add(
        "spline smooth to line",
        s,
        &[(points[0], 12.0, 0.0), (points[1], 15.0, 0.0), (points[2], 20.0, 5.0)],
        &[],
        Place(points[1], 15.0, -2.0),
        &[c(0)],
    );

    let mut s = base();
    let (a, b) = (s.point(2.0, 3.0), s.point(4.0, -7.0));
    s.constrain(Constraint::Symmetric(Entity::Point(a), Entity::Point(b), 0));
    add(
        "points symmetric",
        s,
        &[(a, 3.0, 5.0), (b, 3.0, -5.0)],
        &[],
        Dimension(Size::Distance { from: a, to: b, along: Along::Horizontal }, 3.0),
        &[c(0)],
    );

    // The second line is so long that only its height matters.
    let mut s = base();
    fixed_line(&mut s, (0.0, 2.0), (4.0, 2.0));
    let l = line(&mut s, (3.0, -4.0), (9.0, -4.0));
    s.constrain(Constraint::Symmetric(Entity::Curve(1), Entity::Curve(l), 0));
    add("lines symmetric", s, &[(4, 3.0, -2.0), (5, 9.0, -2.0)], &[], Place(4, 3.0, -4.0), &[c(0)]);

    let mut s = base();
    let (a, b) = (s.point(2.0, 3.0), s.point(4.0, -7.0));
    let (one, two) = (s.circle(a, 1.0), s.circle(b, 2.0));
    s.constrain(Constraint::Symmetric(Entity::Curve(one), Entity::Curve(two), 0));
    add(
        "circles symmetric",
        s,
        &[(a, 3.0, 5.0), (b, 3.0, -5.0)],
        &[(one, 1.5), (two, 1.5)],
        Dimension(Size::Gap(one, two), 1.0),
        &[c(0)],
    );

    let mut s = Sketch::default();
    let centre = s.fixed_point(0.0, 0.0);
    let corners: Vec<PointId> = [(4.0, 0.0), (1.0, 5.0), (-3.0, 1.0), (0.0, -6.0)].map(|(x, y)| s.point(x, y)).to_vec();
    s.points[corners[0]].fixed = true;
    let places: Vec<(PointId, f64, f64)> =
        vec![(corners[1], 0.0, 4.0), (corners[2], -4.0, 0.0), (corners[3], 0.0, -4.0)];
    let first = corners[1];
    s.constrain(Constraint::Polygon { centre, corners });
    add("polygon", s, &places, &[], Place(first, 1.0, 5.0), &[c(0)]);

    let mut s = base();
    let l = line(&mut s, (0.0, 3.0), (10.0, 5.0));
    s.constrain(Constraint::Offset(vec![(0, l)]));
    s.dimension(Size::OffsetOf(0), 6.0);
    add("offset of a line", s, &[(2, 0.0, 6.0), (3, 10.0, 6.0)], &[], Place(2, 0.0, 3.0), &[c(0), d(0)]);

    let mut s = Sketch::default();
    let one = fixed_circle(&mut s, (0.0, 0.0), 3.0);
    let p = s.point(1.0, 1.0);
    let two = s.circle(p, 5.0);
    s.constrain(Constraint::Offset(vec![(one, two)]));
    s.dimension(Size::OffsetOf(0), 4.0);
    add("offset of a circle", s, &[(p, 0.0, 0.0)], &[(two, 7.0)], Dimension(Size::Radius(two), 5.0), &[c(0), d(0)]);

    let mut s = Sketch::default();
    let (centre, a) = (s.fixed_point(1.0, 1.0), s.fixed_point(4.0, 1.0));
    let b = s.point(3.0, 3.0);
    s.constrain(Constraint::Turned { centre, angle: FRAC_PI_2, copies: vec![(a, b)] });
    add("turned copy", s, &[(b, 1.0, 4.0)], &[], Place(b, 3.0, 3.0), &[c(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.fixed_point(1.0, 1.0), s.point(3.0, 3.0));
    s.constrain(Constraint::Shifted { by: Vec2::new(5.0, -2.0), copies: vec![(a, b)] });
    add("shifted copy", s, &[(b, 6.0, -1.0)], &[], Place(b, 3.0, 3.0), &[c(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.point(0.0, 0.0), s.point(3.0, 4.0));
    s.dimension(aligned(a, b), 10.0);
    add("distance", s, &[(a, -1.5, -2.0), (b, 4.5, 6.0)], &[], Dimension(aligned(b, a), 5.0), &[d(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.fixed_point(0.0, 0.0), s.point(-3.0, 4.0));
    s.dimension(Size::Distance { from: a, to: b, along: Along::Horizontal }, 10.0);
    add("horizontal distance", s, &[(b, -10.0, 4.0)], &[], Place(b, -3.0, 4.0), &[d(0)]);

    let mut s = Sketch::default();
    let (a, b) = (s.fixed_point(0.0, 0.0), s.point(-3.0, 4.0));
    s.dimension(Size::Distance { from: b, to: a, along: Along::Vertical }, 1.0);
    add("vertical distance", s, &[(b, -3.0, 1.0)], &[], Place(b, -3.0, 4.0), &[d(0)]);

    let mut s = base();
    let p = s.point(3.0, -4.0);
    s.dimension(Size::Offset { line: 0, to: Entity::Point(p) }, 7.0);
    add("point beside a line", s, &[(p, 3.0, -7.0)], &[], Place(p, 3.0, -4.0), &[d(0)]);

    let mut s = base();
    let l = line(&mut s, (2.0, 3.0), (6.0, 3.0));
    s.constrain(Constraint::Parallel(0, l));
    s.dimension(Size::Offset { line: 0, to: Entity::Curve(l) }, 5.0);
    add("line beside a line", s, &[(2, 2.0, 5.0), (3, 6.0, 5.0)], &[], Place(2, 2.0, 3.0), &[c(0), d(0)]);

    // From the corner at 45 degrees to straight up: the end goes to the nearest point there.
    let mut s = base();
    let p = s.point(5.0, 5.0);
    let l = s.line(0, p);
    s.dimension(Size::Angle { one: 0, two: l, turned: false }, FRAC_PI_2);
    add("angle", s, &[(p, 0.0, 5.0)], &[], Place(p, 5.0, 5.0), &[d(0)]);

    // Beside the angle of 135 degrees is one of 45 degrees.
    let mut s = base();
    let p = s.point(0.0, 6.0);
    let l = s.line(0, p);
    s.dimension(Size::Angle { one: 0, two: l, turned: true }, 0.75 * PI);
    add("angle beside", s, &[(p, 3.0, 3.0)], &[], Place(p, 0.0, 6.0), &[d(0)]);

    let mut s = Sketch::default();
    let p = s.point(3.0, -4.0);
    let round = s.circle(p, 2.0);
    s.dimension(Size::Radius(round), 5.0);
    add("radius", s, &[(p, 3.0, -4.0)], &[(round, 5.0)], Dimension(Size::Diameter(round), 4.0), &[d(0)]);

    let mut s = Sketch::default();
    let points = [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)].map(|(x, y)| s.point(x, y));
    s.points[points[0]].fixed = true;
    let arc = s.arc(points[0], points[1], points[2]);
    s.dimension(Size::Diameter(arc), 14.0);
    add(
        "diameter of an arc",
        s,
        &[(points[1], 7.0, 0.0), (points[2], 0.0, 7.0)],
        &[(arc, 7.0)],
        Place(points[1], 5.0, 0.0),
        &[d(0)],
    );

    let mut s = Sketch::default();
    let centre = s.fixed_point(0.0, 0.0);
    let oval = s.curve(Shape::Ellipse { centre, direction: 0.0, first: 4.0, second: 1.0, ends: None });
    let (p, q) = (s.point(4.0, 0.0), s.point(0.0, 1.0));
    s.constrain(Constraint::Coincident(p, Entity::Curve(oval)));
    s.constrain(Constraint::Coincident(q, Entity::Curve(oval)));
    s.dimension(Size::FirstRadius(oval), 5.0);
    s.dimension(Size::SecondRadius(oval), 3.0);
    add(
        "radii of an ellipse",
        s,
        &[(p, 5.0, 0.0), (q, 0.0, 3.0)],
        &[],
        Dimension(Size::FirstRadius(oval), 4.0),
        &[d(0)],
    );

    let mut s = Sketch::default();
    let one = fixed_circle(&mut s, (0.0, 0.0), 10.0);
    let two = s.circle(0, 7.0);
    s.dimension(Size::Gap(one, two), 1.0);
    add("gap between circles", s, &[], &[(two, 9.0)], Dimension(Size::Radius(two), 7.0), &[d(0)]);

    // Near side of the circle, far side, and from a line and from another circle.
    let mut s = Sketch::default();
    let a = s.fixed_point(0.0, 0.0);
    let p = s.point(10.0, 0.0);
    let round = s.circle(p, 2.0);
    s.dimension(Size::Radius(round), 2.0);
    s.dimension(Size::Reach { from: Entity::Point(a), from_far: false, to: round, far: false }, 4.0);
    add("point to circle", s, &[(p, 6.0, 0.0)], &[(round, 2.0)], Place(p, 10.0, 0.0), &[d(0), d(1)]);

    let mut s = base();
    let p = s.point(5.0, -6.0);
    let round = s.circle(p, 2.0);
    s.dimension(Size::Radius(round), 2.0);
    s.dimension(Size::Reach { from: Entity::Curve(0), from_far: false, to: round, far: true }, 12.0);
    add("line to circle", s, &[(p, 5.0, -10.0)], &[(round, 2.0)], Place(p, 5.0, -6.0), &[d(0), d(1)]);

    let mut s = Sketch::default();
    let one = fixed_circle(&mut s, (0.0, 0.0), 3.0);
    let p = s.point(0.0, 10.0);
    let two = s.circle(p, 2.0);
    s.dimension(Size::Radius(two), 2.0);
    s.dimension(Size::Reach { from: Entity::Curve(one), from_far: true, to: two, far: false }, 5.0);
    add("circle to circle", s, &[(p, 0.0, 4.0)], &[(two, 2.0)], Place(p, 0.0, 10.0), &[d(0), d(1)]);

    let mut s = base();
    let p = s.point(3.0, 4.0);
    s.dimension(Size::AcrossAxis { axis: 0, to: Entity::Point(p) }, 5.0);
    add("diameter around an axis", s, &[(p, 3.0, 2.5)], &[], Place(p, 3.0, 4.0), &[d(0)]);

    cases
}

fn close(name: &str, sketch: &Sketch, case: &Case, tolerance: f64) {
    for &(point, x, y) in &case.points {
        let at = sketch.points[point].at;
        assert!((at - Vec2::new(x, y)).length() <= tolerance, "{name}: point {point} is at {at:?}, not at {x}, {y}");
    }
    for &(curve, radius) in &case.radii {
        let found = circle(sketch, curve).1;
        assert!((found - radius).abs() <= tolerance, "{name}: the radius of curve {curve} is {found}, not {radius}");
    }
}

#[test]
fn worked_out_by_hand() {
    for case in cases() {
        let mut sketch = case.sketch.clone();
        let state = sketch.solve().unwrap_or_else(|trouble| panic!("{}: {trouble}", case.name));
        let over = !matches!(case.name, "point on point");
        assert_eq!(state.repeated.is_empty(), over, "{}: {state:?}", case.name);
        close(case.name, &sketch, &case, 1e-7);
        assert!(gap(&sketch) <= 1e-9, "{}: a gap of {:e}", case.name, gap(&sketch));
        // What holds stays as it is, to the last bit.
        let again = sketch.clone();
        assert_eq!(sketch.solve(), Ok(state), "{}", case.name);
        assert_eq!(sketch, again, "{}", case.name);
    }
}

#[test]
fn nearly_right() {
    let mut dice = Dice(1);
    for case in cases() {
        let mut solved = case.sketch.clone();
        solved.solve().unwrap();
        for _ in 0..20 {
            let mut start = solved.clone();
            shake(&mut start, 1e-3, &mut dice);
            let mut sketch = start.clone();
            sketch.solve().unwrap_or_else(|trouble| panic!("{}: {trouble}", case.name));
            assert!(gap(&sketch) <= 1e-9, "{}: a gap of {:e}", case.name, gap(&sketch));
            let went = way(&start, &sketch);
            assert!(went <= 6e-3, "{}: went {went} from a start that was off by 0.001", case.name);
        }
    }
}

#[test]
fn far_off() {
    let mut dice = Dice(2);
    for case in cases() {
        for round in 0..300 {
            let mut sketch = case.sketch.clone();
            shake(&mut sketch, 8.0, &mut dice);
            let start = sketch.clone();
            sketch.solve().unwrap_or_else(|trouble| panic!("{} {round}: {trouble}\n{start:?}", case.name));
            assert!(gap(&sketch) <= 1e-9, "{} {round}: a gap of {:e}", case.name, gap(&sketch));
        }
    }
}

#[test]
fn contradictions_are_named() {
    for case in cases() {
        let mut sketch = case.sketch.clone();
        let added = match &case.against {
            Against::Constraint(constraint) => c(sketch.constrain(constraint.clone())),
            Against::Place(point, x, y) => c(sketch.constrain(Constraint::Place(*point, Vec2::new(*x, *y)))),
            Against::Dimension(size, value) => d(sketch.dimension(*size, *value)),
        };
        let mut involved = case.involved.clone();
        involved.push(added);
        involved.sort_unstable();
        assert_eq!(conflict(&mut sketch), involved, "{}", case.name);
    }
}

#[test]
fn a_driven_dimension_only_measures() {
    for case in cases() {
        let mut sketch = case.sketch.clone();
        for dimension in &mut sketch.dimensions {
            dimension.driving = false;
        }
        if sketch.dimensions.is_empty() || !sketch.constraints.is_empty() {
            continue;
        }
        let before = sketch.clone();
        sketch.solve().unwrap();
        assert_eq!(sketch, before, "{}", case.name);
        for dimension in &sketch.dimensions {
            let read = sketch.measure(&dimension.size).unwrap();
            assert!((read - size(&sketch, &dimension.size)).abs() < 1e-12, "{}: it reads {read}", case.name);
        }
    }
}
