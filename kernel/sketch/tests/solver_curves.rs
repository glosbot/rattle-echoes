// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points on ellipses and splines, and curves that touch, cross or join them anywhere. Everything is measured by looking
//! at many places of the curves (`solver_check/curves.rs`), not with the solver's equations.

mod solver_check;

use std::f64::consts::TAU;
use std::sync::Arc;

use geom::{Segment, Spline};
use num::{Vec2, Vec3};
use sketch::solver::{Constraint, CurveId, Entity, PointId, Shape, Sketch};
use solver_check::{Dice, curves, gap};

/// What a random curve can be.
const KINDS: [&str; 9] =
    ["line", "circle", "arc", "ellipse", "fitted", "closed fitted", "control", "closed control", "exact"];

/// A curve of a kind near a place, about 20 mm large.
fn curve(sketch: &mut Sketch, kind: &str, near: Vec2, dice: &mut Dice) -> CurveId {
    let mut some = |x: f64, y: f64| near + Vec2::new(x + 3.0 * dice.next(), y + 3.0 * dice.next());
    let wave: Vec<Vec2> =
        [(-15.0, -3.0), (-7.0, 6.0), (1.0, -5.0), (8.0, 6.0), (16.0, 0.0)].map(|p| some(p.0, p.1)).into();
    let loop_: Vec<Vec2> =
        (0..6).map(|i| (TAU * i as f64 / 6.0).sin_cos()).map(|(s, c)| some(14.0 * c, 9.0 * s)).collect();
    let mut add = |points: &[Vec2]| -> Vec<PointId> { points.iter().map(|p| sketch.point(p.x, p.y)).collect() };
    let shape = match kind {
        "line" => {
            let ends = add(&[wave[0], wave[4]]);
            Shape::Line { start: ends[0], end: ends[1] }
        }
        "circle" => Shape::Circle { centre: add(&[near])[0], radius: 9.0 + 3.0 * dice.next() },
        "arc" => {
            let (radius, turn) = (9.0 + 3.0 * dice.next(), 3.0 * dice.next());
            let out = |angle: f64| near + Vec2::new(angle.cos(), angle.sin()) * radius;
            let points = add(&[near, out(turn), out(turn + 2.0)]);
            Shape::Arc { centre: points[0], start: points[1], end: points[2] }
        }
        "ellipse" => {
            let (direction, first, second) = (3.0 * dice.next(), 14.0 + 3.0 * dice.next(), 7.0 + 2.0 * dice.next());
            Shape::Ellipse { centre: add(&[near])[0], direction, first, second, ends: None }
        }
        "fitted" => Shape::Fitted { points: add(&wave), closed: false, start: None, end: None },
        "closed fitted" => Shape::Fitted { points: add(&loop_), closed: true, start: None, end: None },
        "control" => Shape::Control { points: add(&wave), degree: 3, closed: false },
        "closed control" => Shape::Control { points: add(&loop_), degree: 3, closed: true },
        "exact" => {
            let places: Vec<Vec3> = wave.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect();
            let spline = Arc::new(Spline::fitted(&places, false, [None, None]).unwrap());
            let ends = add(&[wave[0], wave[4]]);
            let piece = Arc::new(Segment { curve: geom::Curve::Spline(spline), start: 0.0, end: 1.0 });
            Shape::Exact { piece, start: ends[0], end: ends[1] }
        }
        _ => panic!("no such kind"),
    };
    sketch.curve(shape)
}

/// The sum of the squares of all ways that points and sizes went.
fn way(one: &Sketch, two: &Sketch) -> f64 {
    let points: f64 = one.points.iter().zip(&two.points).map(|(a, b)| (a.at - b.at).dot(a.at - b.at)).sum();
    let sizes = one.curves.iter().zip(&two.curves).map(|(a, b)| match (&a.shape, &b.shape) {
        (Shape::Circle { radius: a, .. }, Shape::Circle { radius: b, .. }) => (a - b).powi(2),
        _ => 0.0,
    });
    points + sizes.sum::<f64>()
}

#[test]
fn a_point_comes_onto_every_curve() {
    let mut dice = Dice(11);
    for kind in KINDS {
        for round in 0..30 {
            let mut sketch = Sketch::default();
            let curve = curve(&mut sketch, kind, Vec2::new(0.0, 0.0), &mut dice);
            let point = sketch.point(20.0 * dice.next(), 14.0 * dice.next());
            sketch.curves[curve].fixed = round % 2 == 0;
            sketch.constrain(Constraint::Coincident(point, Entity::Curve(curve)));
            let before = sketch.clone();
            let state = sketch.solve().unwrap_or_else(|trouble| panic!("{kind} {round}: {trouble}"));
            assert!(gap(&sketch) < 1e-8, "{kind} {round}: {} is left", gap(&sketch));
            assert!(state.repeated.is_empty(), "{kind} {round}: {state:?}");
            if sketch.curves[curve].fixed || kind == "exact" {
                // The curve stays, so the way is the distance to its nearest place, as long as the point lies beside it.
                assert_eq!(sketch.curves[curve], before.curves[curve]);
                let (start, end) = (before.points[point].at, sketch.points[point].at);
                let nearest = curves::distance(&before, curve, start);
                assert!(
                    ((end - start).length() - nearest).abs() < 1e-7,
                    "{kind} {round}: {} and {nearest}",
                    (end - start).length()
                );
                assert!(state.free <= 1, "{kind} {round}: {state:?}");
            }
        }
    }
}

/// Every pair of kinds touches and crosses at a right angle.
#[test]
fn every_two_curves_touch_and_cross() {
    let mut dice = Dice(5);
    let mut failed = Vec::new();
    for (i, one) in KINDS.iter().enumerate() {
        for two in &KINDS[i..] {
            for tangent in [true, false] {
                let simple = |kind: &str| ["line", "circle", "arc"].contains(&kind);
                if simple(one) && simple(two) || (*one == "exact" && *two == "exact") {
                    continue;
                }
                for round in 0..5 {
                    let mut sketch = Sketch::default();
                    let a = curve(&mut sketch, one, Vec2::new(0.0, 0.0), &mut dice);
                    let far = if tangent { 17.0 } else { 6.0 };
                    let b = curve(&mut sketch, two, Vec2::new(3.0 * dice.next(), far), &mut dice);
                    let rule = if tangent { Constraint::Tangent(a, b) } else { Constraint::Perpendicular(a, b) };
                    sketch.constrain(rule);
                    let before = sketch.clone();
                    let what = format!("{one}, {two}, tangent {tangent}, {round}");
                    match sketch.solve() {
                        Err(trouble) => failed.push(format!("{what}: {trouble}")),
                        Ok(state) => {
                            let left = gap(&sketch);
                            if left > 1e-8 {
                                failed.push(format!("{what}: {left} is left, way {}", way(&before, &sketch)));
                            }
                            if !state.repeated.is_empty() {
                                failed.push(format!("{what}: {state:?}"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} failed:\n{}", failed.len(), failed.join("\n"));
}

/// A circle that touches a fixed curve moves its centre and its radius by half of what is missing each: together the
/// root of a half of it. That is the least that a sketch can do here.
#[test]
fn a_circle_goes_the_shortest_way_to_a_curve() {
    let mut dice = Dice(23);
    for kind in ["ellipse", "fitted", "closed fitted", "control", "closed control", "exact"] {
        for round in 0..20 {
            let mut sketch = Sketch::default();
            let curve = curve(&mut sketch, kind, Vec2::new(0.0, 0.0), &mut dice);
            sketch.curves[curve].fixed = true;
            let centre = sketch.point(20.0 * dice.next(), 25.0 + 4.0 * dice.next());
            let (at, radius) = (sketch.points[centre].at, 8.0 + 3.0 * dice.next());
            let circle = sketch.circle(centre, radius);
            sketch.constrain(Constraint::Tangent(curve, circle));
            let before = sketch.clone();
            let state = sketch.solve().unwrap_or_else(|trouble| panic!("{kind} {round}: {trouble}"));
            assert!(gap(&sketch) < 1e-8, "{kind} {round}");
            assert_eq!(state.free, 2, "{kind} {round}");
            let nearest = curves::distance(&before, curve, at);
            let path = curves::path(&before, curve);
            let ends = if path.endless {
                f64::INFINITY
            } else {
                ((path.at)(path.from) - at).length().min(((path.at)(path.to) - at).length())
            };
            // Next to an end of the curve the shortest way leads past it, where nothing can touch.
            if nearest < ends - 1e-3 {
                let best = (nearest - radius).abs() / 2f64.sqrt();
                let way = way(&before, &sketch).sqrt();
                assert!(way < best + 1e-6, "{kind} {round}: {way}, but {best} would do");
            }
        }
    }
}
