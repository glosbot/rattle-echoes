// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Measures a sketch without the solver's own equations, and shakes sketches in a repeatable way.
#![allow(dead_code)]

pub mod curves;

use num::Vec2;
use sketch::solver::{Along, Constraint, CurveId, Entity, Link, PointId, Shape, Size, Sketch, Trouble};

/// The largest gap that a constraint or a driving dimension leaves, in millimetres.
pub fn gap(sketch: &Sketch) -> f64 {
    let mut worst = 0.0f64;
    let mut take = |gap: f64| worst = if gap <= worst { worst } else { gap };
    for curve in &sketch.curves {
        if let Shape::Ellipse { centre, direction, first, second, ends: Some((start, end)) } = curve.shape {
            for end in [start, end] {
                let out = turned(at(sketch, end) - at(sketch, centre), -direction);
                take(((out.x / first).hypot(out.y / second) - 1.0).abs() * first.min(second));
            }
        }
        if let Shape::Arc { centre, start, end } = curve.shape {
            let at = |p: PointId| sketch.points[p].at;
            take(((at(start) - at(centre)).length() - (at(end) - at(centre)).length()).abs());
        }
    }
    for constraint in &sketch.constraints {
        take(open(sketch, constraint));
    }
    for dimension in &sketch.dimensions {
        if dimension.driving {
            let factor = match dimension.size {
                Size::Angle { one, two, .. } => axis_of(sketch, one).1.min(axis_of(sketch, two).1),
                _ => 1.0,
            };
            take(factor * (size(sketch, &dimension.size) - dimension.value).abs());
        }
    }
    worst
}

fn at(sketch: &Sketch, point: PointId) -> Vec2 {
    sketch.points[point].at
}

fn ends(sketch: &Sketch, line: CurveId) -> (Vec2, Vec2) {
    match sketch.curves[line].shape {
        Shape::Line { start, end } => (at(sketch, start), at(sketch, end)),
        _ => panic!("curve {line} is not a line"),
    }
}

fn length(sketch: &Sketch, line: CurveId) -> f64 {
    let (a, b) = ends(sketch, line);
    (b - a).length()
}

fn is_line(sketch: &Sketch, curve: CurveId) -> bool {
    matches!(sketch.curves[curve].shape, Shape::Line { .. })
}

pub fn circle(sketch: &Sketch, curve: CurveId) -> (Vec2, f64) {
    match sketch.curves[curve].shape {
        Shape::Circle { centre, radius } => (at(sketch, centre), radius),
        Shape::Arc { centre, start, .. } => (at(sketch, centre), (at(sketch, start) - at(sketch, centre)).length()),
        _ => panic!("curve {curve} is not round"),
    }
}

/// How far a point lies to the left of a line.
fn beside(line: (Vec2, Vec2), point: Vec2) -> f64 {
    let normal = (line.1 - line.0).unit().unwrap();
    normal.cross(point - line.0)
}

fn mirrored(line: (Vec2, Vec2), point: Vec2) -> Vec2 {
    let along = (line.1 - line.0).unit().unwrap();
    line.0 + along * (2.0 * along.dot(point - line.0)) - (point - line.0)
}

fn turned(v: Vec2, angle: f64) -> Vec2 {
    Vec2::new(v.x * angle.cos() - v.y * angle.sin(), v.x * angle.sin() + v.y * angle.cos())
}

/// The direction of a curve at a point on it, of length 1.
fn direction(sketch: &Sketch, curve: CurveId, point: Vec2) -> Vec2 {
    let v = match &sketch.curves[curve].shape {
        Shape::Line { start, end } => at(sketch, *end) - at(sketch, *start),
        Shape::Circle { .. } | Shape::Arc { .. } => {
            turned(point - circle(sketch, curve).0, std::f64::consts::FRAC_PI_2)
        }
        Shape::Fitted { points, start, end, closed: false }
            if [points[0], points[points.len() - 1]].iter().any(|&end| (at(sketch, end) - point).length() < 1e-6) =>
        {
            let first = (at(sketch, points[0]) - point).length() < 1e-6;
            match if first { start } else { end } {
                Some(angle) => Vec2::new(angle.cos(), angle.sin()),
                None => {
                    let path = curves::path(sketch, curve);
                    curves::heading(&path, if first { path.from } else { path.to })
                }
            }
        }
        Shape::Control { points, closed: false, .. }
            if [points[0], points[points.len() - 1]].iter().any(|&end| (at(sketch, end) - point).length() < 1e-6) =>
        {
            let last = points.len() - 1;
            let first = (at(sketch, points[0]) - point).length() < 1e-6;
            if first { at(sketch, points[1]) - point } else { at(sketch, points[last - 1]) - point }
        }
        _ => {
            let path = curves::path(sketch, curve);
            let t = curves::least(&|t| ((path.at)(t) - point).length(), path.from, path.to).1;
            curves::heading(&path, t)
        }
    };
    v.unit().unwrap()
}

/// Where two curves share an end or a point that lies on both.
fn shared(sketch: &Sketch, one: CurveId, two: CurveId) -> Option<Vec2> {
    let on = |curve: CurveId| -> Vec<Vec2> {
        let mut on: Vec<PointId> = match &sketch.curves[curve].shape {
            Shape::Line { start, end } | Shape::Arc { start, end, .. } => vec![*start, *end],
            Shape::Fitted { points, .. } => points.clone(),
            Shape::Control { points, closed: false, .. } => vec![points[0], points[points.len() - 1]],
            Shape::Ellipse { ends: Some((start, end)), .. } | Shape::Exact { start, end, .. } => vec![*start, *end],
            _ => Vec::new(),
        };
        for constraint in &sketch.constraints {
            if let Constraint::Coincident(point, Entity::Curve(other)) = constraint
                && *other == curve
            {
                on.push(*point);
            }
        }
        on.into_iter().map(|point| at(sketch, point)).collect()
    };
    let others = on(two);
    on(one).into_iter().find(|a| others.iter().any(|b| (*a - *b).length() < 1e-7))
}

/// How far a constraint is from holding, in millimetres at the size of the sketch.
pub fn open(sketch: &Sketch, constraint: &Constraint) -> f64 {
    let p = |point: &PointId| at(sketch, *point);
    let apart = |a: Vec2, b: Vec2| (a - b).length();
    let far = |values: Vec<f64>| values.into_iter().fold(0.0, |a: f64, b| if b.abs() <= a { a } else { b.abs() });
    match constraint {
        Constraint::Coincident(a, Entity::Point(b)) => apart(p(a), p(b)),
        Constraint::Coincident(a, Entity::Curve(curve)) => match sketch.curves[*curve].shape {
            Shape::Line { .. } => beside(ends(sketch, *curve), p(a)).abs(),
            Shape::Ellipse { centre, direction, first, second, .. } => {
                let out = turned(p(a) - at(sketch, centre), -direction);
                ((out.x / first).hypot(out.y / second) - 1.0).abs() * first.min(second)
            }
            Shape::Circle { .. } | Shape::Arc { .. } => {
                let (centre, radius) = circle(sketch, *curve);
                (apart(p(a), centre) - radius).abs()
            }
            _ => curves::distance(sketch, *curve, p(a)),
        },
        Constraint::Horizontal(oval) | Constraint::Vertical(oval) if !is_line(sketch, *oval) => {
            let (axis, first) = axis_of(sketch, *oval);
            first * if matches!(constraint, Constraint::Horizontal(_)) { axis.y } else { axis.x }.abs()
        }
        Constraint::Place(a, place) => apart(p(a), *place),
        Constraint::Horizontal(line) => (ends(sketch, *line).1 - ends(sketch, *line).0).y.abs(),
        Constraint::Vertical(line) => (ends(sketch, *line).1 - ends(sketch, *line).0).x.abs(),
        Constraint::HorizontalPoints(a, b) => (p(a) - p(b)).y.abs(),
        Constraint::VerticalPoints(a, b) => (p(a) - p(b)).x.abs(),
        Constraint::Parallel(a, b) => {
            let ((u, first), (v, second)) = (axis_of(sketch, *a), axis_of(sketch, *b));
            u.cross(v).abs() * first.min(second)
        }
        Constraint::Perpendicular(a, b) if is_line(sketch, *a) && !is_line(sketch, *b) && round(sketch, *b) => {
            beside(ends(sketch, *a), circle(sketch, *b).0).abs()
        }
        Constraint::Perpendicular(a, b) if !is_line(sketch, *a) && is_line(sketch, *b) && round(sketch, *a) => {
            beside(ends(sketch, *b), circle(sketch, *a).0).abs()
        }
        Constraint::Perpendicular(a, b) if is_line(sketch, *a) && is_line(sketch, *b) => {
            direction(sketch, *a, Vec2::new(0.0, 0.0)).dot(direction(sketch, *b, Vec2::new(0.0, 0.0))).abs()
        }
        Constraint::Perpendicular(a, b) => {
            let Some(point) = shared(sketch, *a, *b) else {
                if round(sketch, *a) && round(sketch, *b) {
                    let ((c, r), (d, s)) = (circle(sketch, *a), circle(sketch, *b));
                    return (apart(c, d) - r.hypot(s)).abs();
                }
                return curves::aslant(sketch, *a, *b);
            };
            direction(sketch, *a, point).dot(direction(sketch, *b, point)).abs()
        }
        Constraint::Collinear(a, b) => {
            far(vec![beside(ends(sketch, *a), ends(sketch, *b).0), beside(ends(sketch, *a), ends(sketch, *b).1)])
        }
        Constraint::Concentric(a, b) => apart(centre_of(sketch, *a), centre_of(sketch, *b)),
        Constraint::MidPoint(a, curve) if is_line(sketch, *curve) => {
            let (from, to) = ends(sketch, *curve);
            apart(p(a), (from + to) * 0.5)
        }
        Constraint::MidPoint(a, curve) => {
            let Shape::Arc { centre, start, end } = sketch.curves[*curve].shape else {
                let path = curves::path(sketch, *curve);
                let t = curves::least(&|t| apart((path.at)(t), p(a)), path.from, path.to).1;
                let (from, to) = match sketch.curves[*curve].shape {
                    Shape::Ellipse { ends: Some((start, end)), .. } => {
                        let angle = |point: usize| curves::angle(sketch, *curve, at(sketch, point));
                        let (from, to) = (angle(start), angle(end));
                        (from, if to <= from { to + std::f64::consts::TAU } else { to })
                    }
                    _ => (path.from, path.to),
                };
                let t = if t < from { t + std::f64::consts::TAU } else { t };
                let halves = curves::length(&path, from, t) - curves::length(&path, t, to);
                return apart((path.at)(t), p(a)).max(halves.abs() * 1e-2);
            };
            let (from, to) = (p(&start) - p(&centre), p(&end) - p(&centre));
            let sweep = from.cross(to).atan2(from.dot(to)).rem_euclid(std::f64::consts::TAU);
            apart(p(a), p(&centre) + turned(from, sweep / 2.0))
        }
        Constraint::Equal(a, b) if is_line(sketch, *a) => (length(sketch, *a) - length(sketch, *b)).abs(),
        Constraint::Equal(a, b) if !round(sketch, *a) => {
            let radii = |curve: CurveId| match sketch.curves[curve].shape {
                Shape::Ellipse { first, second, .. } => Vec2::new(first, second),
                _ => panic!("no ellipse"),
            };
            (radii(*a) - radii(*b)).length()
        }
        Constraint::Equal(a, b) => (circle(sketch, *a).1 - circle(sketch, *b).1).abs(),
        Constraint::SameLength(a, b) => {
            // The chords of the measurement are exact to about 1e-9 mm.
            (size(sketch, &Size::Length(*a)) - size(sketch, &Size::Length(*b))).abs() * 1e-1
        }
        Constraint::Tangent(a, b) => {
            if let Some(point) = shared(sketch, *a, *b) {
                return direction(sketch, *a, point).cross(direction(sketch, *b, point)).abs();
            }
            if is_line(sketch, *a)
                && let Shape::Ellipse { centre, direction, first, second, .. } = sketch.curves[*b].shape
            {
                // Squeezed into a circle, the ellipse keeps its tangents.
                let squeeze = |point: Vec2| {
                    let out = turned(point - at(sketch, centre), -direction);
                    Vec2::new(out.x / first, out.y / second)
                };
                let (from, to) = ends(sketch, *a);
                let distance = beside((squeeze(from), squeeze(to)), Vec2::new(0.0, 0.0)).abs();
                return (distance - 1.0).abs() * first.min(second);
            }
            let simple = |curve: CurveId| is_line(sketch, curve) || round(sketch, curve);
            if !simple(*a) || !simple(*b) {
                return curves::untouched(sketch, *a, *b);
            }
            let (centre, radius) = circle(sketch, *b);
            if is_line(sketch, *a) {
                return (beside(ends(sketch, *a), centre).abs() - radius).abs();
            }
            let (other, second) = circle(sketch, *a);
            let distance = apart(centre, other);
            (distance - radius - second).abs().min((distance - (radius - second).abs()).abs())
        }
        Constraint::Smooth(a, b) => {
            let point = shared(sketch, *a, *b).unwrap();
            let (first, second) = (curvature(sketch, *a, point), curvature(sketch, *b, point));
            let turn = direction(sketch, *a, point).cross(direction(sketch, *b, point)).abs();
            turn.max((first - second).length())
        }
        Constraint::Symmetric(a, b, axis) => {
            let axis = ends(sketch, *axis);
            match (a, b) {
                (Entity::Point(a), Entity::Point(b)) => apart(mirrored(axis, p(a)), p(b)),
                (Entity::Curve(a), Entity::Curve(b)) if is_line(sketch, *a) => {
                    let (from, to) = ends(sketch, *a);
                    let other = ends(sketch, *b);
                    far(vec![beside(other, mirrored(axis, from)), beside(other, mirrored(axis, to))])
                }
                (Entity::Curve(a), Entity::Curve(b)) if !round(sketch, *a) => {
                    // Every place of the one lies mirrored on the other.
                    let one = curves::path(sketch, *a);
                    let place = |i: usize| (one.at)(one.from + (one.to - one.from) * i as f64 / 23.0);
                    far((0..24).map(|i| curves::distance(sketch, *b, mirrored(axis, place(i)))).collect())
                }
                (Entity::Curve(a), Entity::Curve(b)) => {
                    let ((a, r), (b, s)) = (circle(sketch, *a), circle(sketch, *b));
                    apart(mirrored(axis, a), b).max((r - s).abs())
                }
                _ => panic!("a point and a curve"),
            }
        }
        Constraint::Polygon { centre, corners } => {
            let step = std::f64::consts::TAU / corners.len() as f64;
            let first = p(&corners[0]) - p(centre);
            let gaps = |way: f64| {
                far(corners
                    .iter()
                    .enumerate()
                    .map(|(i, corner)| apart(p(corner), p(centre) + turned(first, way * step * i as f64)))
                    .collect())
            };
            gaps(1.0).min(gaps(-1.0))
        }
        Constraint::Offset(pairs) => {
            let distance = |&(a, b): &(CurveId, CurveId)| {
                if is_line(sketch, a) {
                    let (from, to) = ends(sketch, b);
                    let line = ends(sketch, a);
                    (beside(line, from).abs(), beside(line, to).abs())
                } else {
                    let ((c, r), (d, s)) = (circle(sketch, a), circle(sketch, b));
                    ((r - s).abs(), (r - s).abs() + apart(c, d))
                }
            };
            let first = distance(&pairs[0]).0;
            far(pairs.iter().map(distance).flat_map(|(a, b)| [a - first, b - first]).collect())
        }
        Constraint::Turned { centre, angle, copies } => {
            far(copies.iter().map(|(a, b)| apart(p(centre) + turned(p(a) - p(centre), *angle), p(b))).collect())
        }
        Constraint::Shifted { by, copies } => far(copies.iter().map(|(a, b)| apart(p(a) + *by, p(b))).collect()),
        Constraint::Aside { curve, points } => {
            let away = |point: &PointId| {
                size(sketch, &Size::Reach { from: Entity::Point(*point), from_far: false, to: *curve, far: false })
            };
            let first = away(&points[0]);
            far(points.iter().map(|point| away(point) - first).collect())
        }
        Constraint::Row { along, sets } => {
            let first = &sets[0];
            let last = first.len() - 1;
            let step = (mark(sketch, first[last].unwrap()) - mark(sketch, first[0].unwrap())) * (1.0 / last as f64);
            let mut gaps = copies(sketch, sets, &|p, i| p + step * i);
            if let Some(line) = along {
                gaps.push(step.cross(direction(sketch, *line, step)));
            }
            far(gaps)
        }
        Constraint::Ring { centre, sets } => {
            let centre = p(centre);
            let first = &sets[0];
            let (a, b) = (mark(sketch, first[0].unwrap()) - centre, mark(sketch, first[1].unwrap()) - centre);
            let step = a.cross(b).atan2(a.dot(b));
            far(copies(sketch, sets, &|p, i| centre + turned(p - centre, step * i)))
        }
    }
}

/// The first point of a thing.
fn mark(sketch: &Sketch, entity: Entity) -> Vec2 {
    match entity {
        Entity::Point(point) => at(sketch, point),
        Entity::Curve(curve) => at(sketch, sketch.curves[curve].shape.points()[0]),
    }
}

/// How far copies lie from where they belong: their points, and places on them.
fn copies(sketch: &Sketch, sets: &[Vec<Option<Entity>>], place: &dyn Fn(Vec2, f64) -> Vec2) -> Vec<f64> {
    let mut gaps = Vec::new();
    for set in sets {
        for (i, copy) in set.iter().enumerate().skip(1) {
            match (set[0].unwrap(), copy) {
                (_, None) => {}
                (Entity::Curve(a), Some(Entity::Curve(b))) => {
                    let (one, two) = (curves::path(sketch, a), curves::path(sketch, *b));
                    for k in 0..12 {
                        let t = |path: &curves::Path| path.from + (path.to - path.from) * k as f64 / 12.0;
                        let wanted = place((one.at)(t(&one)), i as f64);
                        gaps.push(if round(sketch, a) {
                            curves::distance(sketch, *b, wanted)
                        } else {
                            ((two.at)(t(&two)) - wanted).length()
                        });
                    }
                }
                (one, Some(two)) => gaps.push((place(mark(sketch, one), i as f64) - mark(sketch, *two)).length()),
            }
        }
    }
    gaps
}

/// The direction of a line or of the first axis of an ellipse, and its length.
fn axis_of(sketch: &Sketch, curve: CurveId) -> (Vec2, f64) {
    match sketch.curves[curve].shape {
        Shape::Ellipse { direction, first, .. } => (Vec2::new(direction.cos(), direction.sin()), first),
        _ => {
            let (a, b) = ends(sketch, curve);
            ((b - a).unit().unwrap(), (b - a).length())
        }
    }
}

fn centre_of(sketch: &Sketch, curve: CurveId) -> Vec2 {
    match sketch.curves[curve].shape {
        Shape::Ellipse { centre, .. } => at(sketch, centre),
        _ => circle(sketch, curve).0,
    }
}

fn round(sketch: &Sketch, curve: CurveId) -> bool {
    matches!(sketch.curves[curve].shape, Shape::Circle { .. } | Shape::Arc { .. })
}

/// From a point on a curve towards the centre of its bend, as long as the curvature; measured on the curve itself.
fn curvature(sketch: &Sketch, curve: CurveId, point: Vec2) -> Vec2 {
    match &sketch.curves[curve].shape {
        Shape::Line { .. } => Vec2::new(0.0, 0.0),
        Shape::Control { points, degree, closed: false }
            if [points[0], points[points.len() - 1]].iter().any(|&end| (at(sketch, end) - point).length() < 1e-6) =>
        {
            let mut points: Vec<Vec2> = points.iter().map(|point| at(sketch, *point)).collect();
            if (points[0] - point).length() > 1e-6 {
                points.reverse();
            }
            let (first, second) = speed(&points, *degree);
            turned(first.unit().unwrap(), std::f64::consts::FRAC_PI_2) * (first.cross(second) / first.length().powi(3))
        }
        Shape::Circle { .. } | Shape::Arc { .. } => {
            let (centre, radius) = circle(sketch, curve);
            (centre - point) * (1.0 / (radius * radius))
        }
        _ => {
            let path = curves::path(sketch, curve);
            let t = curves::least(&|t| ((path.at)(t) - point).length(), path.from, path.to).1;
            // From inside the curve, so that nothing is asked beyond its ends.
            let h = 2e-3 * (path.to - path.from).min(1.0);
            let h = if t + 4.0 * h > path.to && !path.endless { -h } else { h };
            let shares = if path.endless || (t - path.from > 4.0 * h.abs() && path.to - t > 4.0 * h.abs()) {
                let far = |k: f64| (path.at)(t + k * h);
                let first = ((far(1.0) - far(-1.0)) * 8.0 - (far(2.0) - far(-2.0))) * (1.0 / 12.0);
                let second = ((far(1.0) + far(-1.0)) * 16.0 - (far(2.0) + far(-2.0)) - far(0.0) * 30.0) * (1.0 / 12.0);
                (first, second)
            } else {
                let sum = |shares: [f64; 6]| {
                    (0..6).fold(Vec2::new(0.0, 0.0), |sum, k| sum + (path.at)(t + k as f64 * h) * shares[k])
                };
                let first = [-137.0 / 60.0, 5.0, -5.0, 10.0 / 3.0, -1.25, 0.2];
                let second = [15.0 / 4.0, -77.0 / 6.0, 107.0 / 6.0, -13.0, 61.0 / 12.0, -5.0 / 6.0];
                (sum(first), sum(second))
            };
            let (first, second) = shares;
            turned(first.unit().unwrap(), std::f64::consts::FRAC_PI_2) * (first.cross(second) / first.length().powi(3))
        }
    }
}

/// The first and the second derivative of an open spline where it starts: twice the rule that the derivative of a spline
/// is one of a lower degree, whose points are the differences of neighbours divided by their share of the knots.
fn speed(points: &[Vec2], degree: usize) -> (Vec2, Vec2) {
    let spans = points.len() - degree;
    let knot = |i: usize| (i.saturating_sub(degree) as f64 / spans as f64).min(1.0);
    let first: Vec<Vec2> =
        (0..2).map(|i| (points[i + 1] - points[i]) * (degree as f64 / (knot(i + degree + 1) - knot(i + 1)))).collect();
    let second = (first[1] - first[0]) * ((degree - 1) as f64 / (knot(degree + 1) - knot(2)));
    (first[0], second)
}

/// What a dimension measures.
pub fn size(sketch: &Sketch, size: &Size) -> f64 {
    let p = |point: PointId| at(sketch, point);
    let away = |line: CurveId, to: Entity| match to {
        Entity::Point(point) => beside(ends(sketch, line), p(point)).abs(),
        Entity::Curve(other) => {
            let (a, b) = ends(sketch, other);
            beside(ends(sketch, line), (a + b) * 0.5).abs()
        }
    };
    match *size {
        Size::Distance { from, to, along } => match along {
            Along::Aligned => (p(from) - p(to)).length(),
            Along::Horizontal => (p(from) - p(to)).x.abs(),
            Along::Vertical => (p(from) - p(to)).y.abs(),
            Along::Direction(angle) => (p(from) - p(to)).dot(Vec2::new(angle.cos(), angle.sin())).abs(),
            Along::Line(line) => (p(from) - p(to)).dot(axis_of(sketch, line).0).abs(),
        },
        Size::Offset { line, to } => away(line, to),
        Size::Angle { one, two, turned } => {
            let (u, v) = (axis_of(sketch, one).0, axis_of(sketch, two).0);
            let v = if turned { -v } else { v };
            u.cross(v).abs().atan2(u.dot(v))
        }
        Size::Slope(curve) => {
            let axis = axis_of(sketch, curve).0;
            axis.y.abs().atan2(axis.x)
        }
        Size::AngleAt { corner, from, to } => {
            let (u, v) = (p(from) - p(corner), p(to) - p(corner));
            u.cross(v).abs().atan2(u.dot(v))
        }
        Size::Sweep(curve) => {
            let Shape::Arc { centre, start, end } = sketch.curves[curve].shape else { panic!("no arc") };
            let (u, v) = (p(start) - p(centre), p(end) - p(centre));
            u.cross(v).atan2(u.dot(v)).rem_euclid(std::f64::consts::TAU)
        }
        Size::Length(curve) => {
            let path = curves::path(sketch, curve);
            match sketch.curves[curve].shape {
                Shape::Line { start, end } => (p(start) - p(end)).length(),
                Shape::Arc { .. } => self::size(sketch, &Size::Sweep(curve)) * circle(sketch, curve).1,
                Shape::Ellipse { ends: Some((start, end)), .. } => {
                    let angle = |point: usize| curves::angle(sketch, curve, at(sketch, point));
                    let (from, to) = (angle(start), angle(end));
                    curves::length(&path, from, if to <= from { to + std::f64::consts::TAU } else { to })
                }
                _ => curves::length(&path, path.from, path.to),
            }
        }
        Size::StepOf(constraint) | Size::SpanOf(constraint) => {
            let (step, count) = match &sketch.constraints[constraint] {
                Constraint::Row { sets, .. } => {
                    ((mark(sketch, sets[0][1].unwrap()) - mark(sketch, sets[0][0].unwrap())).length(), sets[0].len())
                }
                Constraint::Ring { centre, sets } => {
                    let out = |i: usize| mark(sketch, sets[0][i].unwrap()) - p(*centre);
                    (out(0).cross(out(1)).atan2(out(0).dot(out(1))).abs(), sets[0].len())
                }
                _ => panic!("no pattern"),
            };
            if matches!(size, Size::StepOf(_)) { step } else { step * (count - 1) as f64 }
        }
        Size::Radius(curve) => circle(sketch, curve).1,
        Size::Diameter(curve) => 2.0 * circle(sketch, curve).1,
        Size::FirstRadius(curve) | Size::SecondRadius(curve) => match sketch.curves[curve].shape {
            Shape::Ellipse { first, second, .. } => {
                if matches!(size, Size::FirstRadius(_)) {
                    first
                } else {
                    second
                }
            }
            _ => panic!("curve {curve} is not an ellipse"),
        },
        Size::Gap(a, b) => (circle(sketch, a).1 - circle(sketch, b).1).abs(),
        Size::Reach { from, from_far, to, far }
            if ![Some(to), if let Entity::Curve(one) = from { Some(one) } else { None }]
                .into_iter()
                .flatten()
                .all(|curve| is_line(sketch, curve) || round(sketch, curve)) =>
        {
            reach(sketch, from, from_far, to, far)
        }
        Size::Reach { from: Entity::Point(point), to, .. } if is_line(sketch, to) => {
            beside(ends(sketch, to), p(point)).abs()
        }
        Size::Reach { from: Entity::Curve(one), from_far, to, .. } if is_line(sketch, to) => {
            let (centre, radius) = circle(sketch, one);
            (beside(ends(sketch, to), centre).abs() + if from_far { radius } else { -radius }).abs()
        }
        Size::Reach { from, from_far, to, far } => {
            let (centre, radius) = circle(sketch, to);
            let edge = |far: bool, radius: f64| if far { radius } else { -radius };
            let distance = match from {
                Entity::Point(point) => (p(point) - centre).length(),
                Entity::Curve(curve) if is_line(sketch, curve) => beside(ends(sketch, curve), centre).abs(),
                Entity::Curve(curve) => {
                    let (other, second) = circle(sketch, curve);
                    (other - centre).length() + edge(from_far, second)
                }
            };
            (distance + edge(far, radius)).abs()
        }
        Size::AcrossAxis { axis, to } => 2.0 * away(axis, to),
        Size::OffsetOf(constraint) => match &sketch.constraints[constraint] {
            Constraint::Offset(pairs) if is_line(sketch, pairs[0].0) => away(pairs[0].0, Entity::Curve(pairs[0].1)),
            Constraint::Aside { curve, points } => {
                let from = Entity::Point(points[0]);
                self::size(sketch, &Size::Reach { from, from_far: false, to: *curve, far: false })
            }
            Constraint::Offset(pairs) => (circle(sketch, pairs[0].0).1 - circle(sketch, pairs[0].1).1).abs(),
            _ => panic!("constraint {constraint} is not an offset"),
        },
    }
}

/// The shortest or the longest way to an ellipse or a spline.
fn reach(sketch: &Sketch, from: Entity, from_far: bool, to: CurveId, far: bool) -> f64 {
    let away = |curve: CurveId, point: Vec2, far: bool| {
        if far { curves::farthest(sketch, curve, point) } else { curves::distance(sketch, curve, point) }
    };
    match from {
        Entity::Point(point) => away(to, at(sketch, point), far),
        Entity::Curve(line) if is_line(sketch, line) => {
            let (path, line) = (curves::path(sketch, to), ends(sketch, line));
            let sign = if far { -1.0 } else { 1.0 };
            sign * curves::least(&|t| sign * beside(line, (path.at)(t)).abs(), path.from, path.to).0
        }
        Entity::Curve(one) if round(sketch, one) => {
            let (centre, radius) = circle(sketch, one);
            (away(to, centre, far) + if from_far { radius } else { -radius }).abs()
        }
        Entity::Curve(one) if round(sketch, to) || is_line(sketch, to) => {
            reach(sketch, Entity::Curve(to), far, one, from_far)
        }
        Entity::Curve(one) => curves::between(sketch, one, to),
    }
}

/// The same numbers in every run, from -1 to 1.
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    pub fn below(&mut self, count: usize) -> usize {
        ((self.next() + 1.0) / 2.0 * count as f64) as usize
    }
}

/// Moves everything that may move by up to `far`.
pub fn shake(sketch: &mut Sketch, far: f64, dice: &mut Dice) {
    let held: Vec<PointId> =
        sketch.curves.iter().filter(|curve| curve.fixed).flat_map(|curve| curve.shape.points()).collect();
    for (id, point) in sketch.points.iter_mut().enumerate() {
        if !point.fixed && !held.contains(&id) {
            point.at = point.at + Vec2::new(dice.next(), dice.next()) * far;
        }
    }
    for curve in sketch.curves.iter_mut().filter(|curve| !curve.fixed) {
        match &mut curve.shape {
            Shape::Circle { radius, .. } => *radius = (*radius + dice.next() * far).max(0.2 * *radius),
            Shape::Ellipse { direction, first, second, .. } => {
                *first = (*first + dice.next() * far).max(0.2 * *first);
                *second = (*second + dice.next() * far).max(0.2 * *second);
                *direction += dice.next() * far / *first;
            }
            _ => {}
        }
    }
}

/// The largest way that a point or a radius went.
pub fn way(one: &Sketch, two: &Sketch) -> f64 {
    let points = one.points.iter().zip(&two.points).map(|(a, b)| (a.at - b.at).length());
    let radii = one.curves.iter().zip(&two.curves).map(|(a, b)| match (&a.shape, &b.shape) {
        (Shape::Circle { radius: a, .. }, Shape::Circle { radius: b, .. }) => (a - b).abs(),
        (Shape::Ellipse { first: a, second: c, .. }, Shape::Ellipse { first: b, second: d, .. }) => {
            (a - b).abs().max((c - d).abs())
        }
        _ => 0.0,
    });
    points.chain(radii).fold(0.0, f64::max)
}

/// Solves a sketch that has to contradict itself and gives the names of what is involved.
pub fn conflict(sketch: &mut Sketch) -> Vec<Link> {
    let before = sketch.clone();
    match sketch.solve() {
        Err(Trouble::Contradiction { links, gap }) => {
            assert!(gap > 1e-9, "a contradiction without a gap");
            assert_eq!(*sketch, before, "a sketch without solution stays as it was");
            links
        }
        other => panic!("expected a contradiction, got {other:?} for {before:?}"),
    }
}
