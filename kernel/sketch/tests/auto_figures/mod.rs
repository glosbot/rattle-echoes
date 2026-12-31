// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Drawn figures whose rules are known.
#![allow(dead_code)]

use sketch::solver::Constraint::{
    Coincident, Collinear, Concentric, Equal, Horizontal, HorizontalPoints, MidPoint, Parallel, Perpendicular,
    Symmetric, Tangent, Vertical, VerticalPoints,
};
use sketch::solver::{Constraint, CurveId, Entity, PointId, Shape, Sketch};
use std::f64::consts::{PI, TAU};

/// A figure as it was meant, and the rules that hold in it.
pub struct Figure {
    pub name: &'static str,
    pub sketch: Sketch,
    pub known: Vec<Constraint>,
}

/// Numbers from -1 to 1, always the same ones.
pub const NUMBERS: [f64; 29] = [
    0.62, -0.95, 0.18, 0.77, -0.41, -0.68, 0.99, 0.05, -0.23, 0.51, -0.84, 0.36, -0.07, 0.91, -0.55, 0.28, -1.0, 0.44,
    -0.32, 0.83, -0.14, 0.70, -0.76, 0.11, -0.47, 1.0, -0.60, 0.33, -0.89,
];

/// The figure as somebody drew it: every point that may move is off by up to `by` millimetres in x and in y together, and
/// every radius too.
/// `first` says where in the list of numbers to begin.
pub fn drawn(sketch: &Sketch, by: f64, first: usize) -> Sketch {
    let mut numbers = NUMBERS.iter().cycle().skip(first).map(|number| number * by * 0.5_f64.sqrt());
    let mut next = || numbers.next().unwrap();
    let mut drawn = sketch.clone();
    for point in drawn.points.iter_mut().filter(|point| !point.fixed) {
        point.at.x += next();
        point.at.y += next();
    }
    for curve in &mut drawn.curves {
        match &mut curve.shape {
            Shape::Circle { radius, .. } => *radius += next(),
            Shape::Ellipse { first, second, direction, .. } => {
                *first += next();
                *second += next();
                *direction += next() / 20.0;
            }
            _ => {}
        }
    }
    drawn
}

/// A closed outline of lines through corners: lines 0, 1, 2 ... in order.
fn outline(sketch: &mut Sketch, corners: &[(f64, f64)]) -> (Vec<PointId>, Vec<CurveId>) {
    let points: Vec<PointId> = corners.iter().map(|&(x, y)| sketch.point(x, y)).collect();
    let count = points.len();
    let lines = (0..count).map(|i| sketch.line(points[i], points[(i + 1) % count])).collect();
    (points, lines)
}

fn hole(sketch: &mut Sketch, x: f64, y: f64, radius: f64) -> (PointId, CurveId) {
    let centre = sketch.point(x, y);
    (centre, sketch.circle(centre, radius))
}

/// A line by the places of its ends, which no other curve has.
fn stroke(sketch: &mut Sketch, a: (f64, f64), b: (f64, f64)) -> (PointId, PointId, CurveId) {
    let (from, to) = (sketch.point(a.0, a.1), sketch.point(b.0, b.1));
    (from, to, sketch.line(from, to))
}

fn on(point: PointId, curve: CurveId) -> Constraint {
    Coincident(point, Entity::Curve(curve))
}

fn mirrored(a: PointId, b: PointId, line: CurveId) -> Constraint {
    Symmetric(Entity::Point(a), Entity::Point(b), line)
}

/// The sides run along x and y in turn, the first along x.
fn square(lines: &[CurveId]) -> Vec<Constraint> {
    lines.iter().enumerate().map(|(i, &line)| if i % 2 == 0 { Horizontal(line) } else { Vertical(line) }).collect()
}

fn around(count: usize, radius: f64, from: f64) -> Vec<(f64, f64)> {
    (0..count).map(|i| from + TAU * i as f64 / count as f64).map(|a| (radius * a.cos(), radius * a.sin())).collect()
}

/// A slot: two lines and two arcs, turned around its first centre.
fn slot(sketch: &mut Sketch, at: (f64, f64), long: f64, radius: f64, turn: f64) -> ([PointId; 2], [CurveId; 4]) {
    let place = |x: f64, y: f64| (at.0 + x * turn.cos() - y * turn.sin(), at.1 + x * turn.sin() + y * turn.cos());
    let mut point = |x: f64, y: f64| {
        let (x, y) = place(x, y);
        sketch.point(x, y)
    };
    let (one, two) = (point(0.0, 0.0), point(long, 0.0));
    let (a, b) = (point(0.0, -radius), point(long, -radius));
    let (c, d) = (point(long, radius), point(0.0, radius));
    let curves = [sketch.line(a, b), sketch.arc(two, b, c), sketch.line(c, d), sketch.arc(one, d, a)];
    ([one, two], curves)
}

fn all_tangent(curves: &[CurveId]) -> Vec<Constraint> {
    (0..curves.len()).map(|i| Tangent(curves[i], curves[(i + 1) % curves.len()])).collect()
}

/// Thirty and some figures.
pub fn figures() -> Vec<Figure> {
    let mut all = Vec::new();
    let mut add = |name: &'static str, draw: &dyn Fn(&mut Sketch) -> Vec<Constraint>| {
        let mut sketch = Sketch::default();
        let known = draw(&mut sketch);
        all.push(Figure { name, sketch, known });
    };
    add("rectangle", &|s| {
        let (_, l) = outline(s, &[(0.0, 0.0), (40.0, 0.0), (40.0, 25.0), (0.0, 25.0)]);
        square(&l)
    });
    add("angle", &|s| {
        let (_, l) = outline(s, &[(0.0, 0.0), (50.0, 0.0), (50.0, 8.0), (8.0, 8.0), (8.0, 35.0), (0.0, 35.0)]);
        [square(&l), vec![Equal(l[1], l[5])]].concat().into_iter().take(6).collect()
    });
    add("tee", &|s| {
        let corners = [
            (-5.0, 0.0),
            (5.0, 0.0),
            (5.0, 30.0),
            (20.0, 30.0),
            (20.0, 38.0),
            (-20.0, 38.0),
            (-20.0, 30.0),
            (-5.0, 30.0),
        ];
        let (p, l) = outline(s, &corners);
        [square(&l), vec![Equal(l[2], l[6]), Equal(l[3], l[5]), HorizontalPoints(p[2], p[7])]].concat()
    });
    add("channel", &|s| {
        let corners =
            [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (34.0, 20.0), (34.0, 6.0), (6.0, 6.0), (6.0, 20.0), (0.0, 20.0)];
        let (_, l) = outline(s, &corners);
        [square(&l), vec![Collinear(l[2], l[6]), Equal(l[2], l[6])]].concat()
    });
    add("plate with four holes", &|s| {
        let (_, l) = outline(s, &[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)]);
        let holes: Vec<_> =
            [(8.0, 8.0), (52.0, 8.0), (52.0, 32.0), (8.0, 32.0)].map(|(x, y)| hole(s, x, y, 3.0)).into();
        let mut known = square(&l);
        known.extend((1..4).map(|i| Equal(holes[0].1, holes[i].1)));
        known.extend([HorizontalPoints(holes[0].0, holes[1].0), HorizontalPoints(holes[2].0, holes[3].0)]);
        known.extend([VerticalPoints(holes[0].0, holes[3].0), VerticalPoints(holes[1].0, holes[2].0)]);
        known
    });
    add("slot", &|s| {
        let ([a, b], c) = slot(s, (5.0, 7.0), 30.0, 6.0, 0.0);
        [all_tangent(&c), vec![Horizontal(c[0]), Horizontal(c[2]), Equal(c[1], c[3]), HorizontalPoints(a, b)]].concat()
    });
    add("slot at a slant", &|s| {
        let (_, c) = slot(s, (5.0, 7.0), 30.0, 6.0, PI / 6.0);
        [all_tangent(&c), vec![Parallel(c[0], c[2]), Equal(c[1], c[3])]].concat()
    });
    add("rounded rectangle", &|s| rounded(s).1);
    add("hexagon", &|s| {
        let (_, l) = outline(s, &around(6, 20.0, 0.0));
        let mut known: Vec<_> = (1..6).map(|i| Equal(l[0], l[i])).collect();
        known.extend([Parallel(l[0], l[3]), Parallel(l[2], l[5]), Horizontal(l[1]), Horizontal(l[4])]);
        known
    });
    add("triangle with equal sides", &|s| {
        let (_, l) = outline(s, &[(0.0, 0.0), (30.0, 0.0), (15.0, 15.0 * 3.0_f64.sqrt())]);
        vec![Horizontal(l[0]), Equal(l[0], l[1]), Equal(l[0], l[2])]
    });
    add("triangle with a right angle", &|s| {
        let (_, l) = outline(s, &[(3.0, 2.0), (27.0, 20.0), (15.0, 36.0)]);
        vec![Perpendicular(l[0], l[1])]
    });
    add("parallelogram", &|s| {
        let (_, l) = outline(s, &[(0.0, 0.0), (35.0, 0.0), (47.0, 21.0), (12.0, 21.0)]);
        vec![Horizontal(l[0]), Horizontal(l[2]), Parallel(l[1], l[3]), Equal(l[0], l[2])]
    });
    add("trapezium with a centre line", &|s| {
        let (p, l) = outline(s, &[(-20.0, 0.0), (20.0, 0.0), (11.0, 24.0), (-11.0, 24.0)]);
        let (a, b, axis) = stroke(s, (0.0, 0.0), (0.0, 24.0));
        let sides = [Horizontal(l[0]), Horizontal(l[2]), Vertical(axis), MidPoint(a, l[0]), MidPoint(b, l[2])];
        [sides.to_vec(), vec![mirrored(p[0], p[1], axis), mirrored(p[2], p[3], axis)]].concat()
    });
    add("flange", &|s| {
        let origin = s.fixed_point(0.0, 0.0);
        let (outer, bore) = (s.circle(origin, 45.0), hole(s, 0.0, 0.0, 18.0));
        let holes: Vec<_> = around(4, 32.0, 0.0).into_iter().map(|(x, y)| hole(s, x, y, 4.5)).collect();
        let mut known = vec![Concentric(outer, bore.1), HorizontalPoints(origin, holes[0].0)];
        known.extend((1..4).map(|i| Equal(holes[0].1, holes[i].1)));
        known.extend([HorizontalPoints(origin, holes[2].0), VerticalPoints(origin, holes[1].0)]);
        known
    });
    add("washer", &|s| {
        let (one, two) = (hole(s, 12.0, 9.0, 10.0), hole(s, 12.0, 9.0, 5.25));
        vec![Concentric(one.1, two.1)]
    });
    add("house", &|s| {
        let (_, l) = outline(s, &[(0.0, 0.0), (24.0, 0.0), (24.0, 16.0), (12.0, 28.0), (0.0, 16.0)]);
        vec![Horizontal(l[0]), Vertical(l[1]), Vertical(l[4]), Equal(l[1], l[4]), Perpendicular(l[2], l[3])]
    });
    add("cross", &|s| {
        let corners = [
            (-4.0, -20.0),
            (4.0, -20.0),
            (4.0, -4.0),
            (20.0, -4.0),
            (20.0, 4.0),
            (4.0, 4.0),
            (4.0, 20.0),
            (-4.0, 20.0),
            (-4.0, 4.0),
            (-20.0, 4.0),
            (-20.0, -4.0),
            (-4.0, -4.0),
        ];
        let (_, l) = outline(s, &corners);
        [square(&l), vec![Equal(l[0], l[3]), Equal(l[1], l[2]), Collinear(l[1], l[5]), Collinear(l[2], l[10])]].concat()
    });
    add("circle between two lines", &|s| {
        let (_, _, one) = stroke(s, (0.0, 0.0), (40.0, 0.0));
        let (_, _, two) = stroke(s, (0.0, 16.0), (40.0, 16.0));
        let (_, c) = hole(s, 22.0, 8.0, 8.0);
        vec![Horizontal(one), Horizontal(two), Tangent(one, c), Tangent(two, c)]
    });
    add("two circles that touch", &|s| {
        let (one, two) = (hole(s, 0.0, 0.0, 14.0), hole(s, 23.0, 0.0, 9.0));
        vec![Tangent(one.1, two.1), HorizontalPoints(one.0, two.0)]
    });
    add("belt around two wheels", &|s| {
        let ((_, one), (_, two)) = (hole(s, 0.0, 0.0, 20.0), hole(s, 60.0, 0.0, 10.0));
        let (sin, cos) = (10.0 / 60.0, (1.0 - 1.0 / 36.0_f64).sqrt());
        let mut known = Vec::new();
        for side in [1.0, -1.0] {
            let (a, b, l) = stroke(s, (20.0 * sin, 20.0 * cos * side), (60.0 + 10.0 * sin, 10.0 * cos * side));
            known.extend([on(a, one), on(b, two), Tangent(l, one), Tangent(l, two)]);
        }
        known
    });
    add("rhombus", &|s| {
        let (p, l) = outline(s, &[(-15.0, 0.0), (0.0, -8.0), (15.0, 0.0), (0.0, 8.0)]);
        let mut known: Vec<_> = (1..4).map(|i| Equal(l[0], l[i])).collect();
        known.extend([HorizontalPoints(p[0], p[2]), VerticalPoints(p[1], p[3]), Parallel(l[0], l[2])]);
        known
    });
    add("line on the middle of another", &|s| {
        let (_, _, one) = stroke(s, (2.0, 3.0), (42.0, 13.0));
        let (foot, _, two) = stroke(s, (22.0, 8.0), (17.0, 28.0));
        vec![MidPoint(foot, one), Perpendicular(one, two)]
    });
    add("triangle with a line to the middle", &|s| {
        let (p, l) = outline(s, &[(0.0, 0.0), (36.0, 0.0), (9.0, 26.0)]);
        let foot = s.point(18.0, 0.0);
        s.line(p[2], foot);
        vec![Horizontal(l[0]), MidPoint(foot, l[0])]
    });
    add("ellipse in a frame", &|s| {
        let origin = s.fixed_point(0.0, 0.0);
        let (_, l) = outline(s, &[(-30.0, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0)]);
        let centre = s.point(0.0, 0.0);
        let oval = s.curve(Shape::Ellipse { centre, direction: 0.0, first: 22.0, second: 12.0, ends: None });
        [square(&l), vec![Coincident(origin, Entity::Point(centre)), Horizontal(oval)]].concat()
    });
    add("half an ellipse", &|s| {
        let (centre, a, b) = (s.point(4.0, 6.0), s.point(29.0, 6.0), s.point(-21.0, 6.0));
        let oval = s.curve(Shape::Ellipse { centre, direction: 0.0, first: 25.0, second: 10.0, ends: Some((a, b)) });
        let line = s.line(b, a);
        vec![Horizontal(oval), Horizontal(line), MidPoint(centre, line)]
    });
    add("spline that goes on into a line", &|s| {
        let points: Vec<PointId> =
            [(0.0, 0.0), (12.0, 9.0), (25.0, 12.0), (40.0, 5.0)].map(|(x, y)| s.point(x, y)).into();
        let from = s.point(-20.0, 0.0);
        let line = s.line(from, points[0]);
        let spline = s.curve(Shape::Fitted { points, closed: false, start: Some(0.0), end: None });
        vec![Horizontal(line), Tangent(line, spline)]
    });
    add("shaft with a flat", &|s| {
        let (centre, a, b) = (s.point(0.0, 0.0), s.point(6.0, 8.0), s.point(6.0, -8.0));
        s.arc(centre, a, b);
        let flat = s.line(b, a);
        vec![Vertical(flat)]
    });
    add("keyhole", &|s| {
        let y = -(100.0_f64 - 9.0).sqrt();
        let (centre, a, b) = (s.point(0.0, 0.0), s.point(3.0, y), s.point(-3.0, y));
        let round = s.arc(centre, a, b);
        let (c, d) = (s.point(-3.0, -28.0), s.point(3.0, -28.0));
        let l = [s.line(b, c), s.line(c, d), s.line(d, a)];
        let _ = round;
        vec![Vertical(l[0]), Horizontal(l[1]), Vertical(l[2]), Equal(l[0], l[2]), HorizontalPoints(a, b)]
    });
    add("arrow with a centre line", &|s| {
        let corners = [(0.0, -4.0), (30.0, -4.0), (30.0, -11.0), (48.0, 0.0), (30.0, 11.0), (30.0, 4.0), (0.0, 4.0)];
        let (p, l) = outline(s, &corners);
        let (_, _, axis) = stroke(s, (-5.0, 0.0), (55.0, 0.0));
        let mut known = vec![Horizontal(axis), on(p[3], axis), Horizontal(l[0]), Vertical(l[1]), Vertical(l[6])];
        known.extend([(0, 6), (1, 5), (2, 4)].map(|(a, b)| mirrored(p[a], p[b], axis)));
        known.push(Collinear(l[1], l[4]));
        known
    });
    add("outline of loose strokes", &|s| {
        let corners = [(0.0, 0.0), (33.0, 0.0), (33.0, 19.0), (0.0, 19.0)];
        let sides: Vec<_> = (0..4).map(|i| stroke(s, corners[i], corners[(i + 1) % 4])).collect();
        let mut known = square(&sides.iter().map(|side| side.2).collect::<Vec<_>>());
        known.extend((0..4).map(|i| Coincident(sides[i].1, Entity::Point(sides[(i + 1) % 4].0))));
        known
    });
    add("turned square around a circle", &|s| {
        let (_, l) = outline(s, &around(4, 20.0, 0.4));
        let (_, c) = hole(s, 0.0, 0.0, 20.0 * 0.5_f64.sqrt());
        let mut known: Vec<_> = (0..4).map(|i| Tangent(l[i], c)).collect();
        known.extend([Perpendicular(l[0], l[1]), Parallel(l[0], l[2]), Equal(l[0], l[1])]);
        known
    });
    add("lever", &|s| {
        // Two eyes, joined by lines that touch both, with their bores
        let (big, small) = (hole(s, 0.0, 0.0, 6.0), hole(s, 50.0, 0.0, 3.0));
        let (sin, cos) = (6.0 / 50.0, (1.0 - 0.0144_f64).sqrt());
        let (left, right) = (s.point(0.0, 0.0), s.point(50.0, 0.0));
        let [a, b] = [1.0, -1.0].map(|side| s.point(12.0 * sin, 12.0 * cos * side));
        let [c, d] = [1.0, -1.0].map(|side| s.point(50.0 + 6.0 * sin, 6.0 * cos * side));
        let curves = [s.arc(left, a, b), s.line(b, d), s.arc(right, d, c), s.line(c, a)];
        [all_tangent(&curves), vec![Concentric(big.1, curves[0]), Concentric(small.1, curves[2])]].concat()
    });
    all
}

/// Four lines and four arcs with the radius 5.
fn rounded(s: &mut Sketch) -> (Vec<CurveId>, Vec<Constraint>) {
    let (w, h, r) = (50.0, 30.0, 5.0);
    let p = [(r, 0.0), (w - r, 0.0), (w, r), (w, h - r), (w - r, h), (r, h), (0.0, h - r), (0.0, r)];
    let p: Vec<PointId> = p.iter().map(|&(x, y)| s.point(x, y)).collect();
    let c = [(w - r, r), (w - r, h - r), (r, h - r), (r, r)].map(|(x, y)| s.point(x, y));
    let mut curves = Vec::new();
    for i in 0..4 {
        curves.push(s.line(p[2 * i], p[2 * i + 1]));
        curves.push(s.arc(c[i], p[2 * i + 1], p[(2 * i + 2) % 8]));
    }
    let mut known = all_tangent(&curves);
    known.extend([Horizontal(curves[0]), Vertical(curves[2]), Horizontal(curves[4]), Vertical(curves[6])]);
    known.extend((1..4).map(|i| Equal(curves[1], curves[2 * i + 1])));
    (curves, known)
}
