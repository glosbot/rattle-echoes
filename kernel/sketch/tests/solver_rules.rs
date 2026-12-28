// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules and sizes of curves beyond lines and circles, copies in rows and rings, and sizes in any direction. What has to
//! come out is measured without the solver's equations, or known from a formula that stands beside it.

mod solver_check;

use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, PI, TAU};

use num::{Fault, Vec2};
use sketch::solver::{Along, Constraint, CurveId, Entity, Link, PointId, Shape, Size, Sketch, State, Trouble};
use solver_check::{Dice, conflict, curves, gap, shake, size};

fn solved(name: &str, sketch: &mut Sketch) -> State {
    let state = sketch.solve().unwrap_or_else(|trouble| panic!("{name}: {trouble}"));
    let gap = gap(sketch);
    assert!(gap < 1e-8, "{name}: {gap:e} mm are left");
    let again = sketch.clone();
    assert_eq!(sketch.solve(), Ok(state.clone()), "{name}");
    assert_eq!(*sketch, again, "{name}: what holds stays to the last bit");
    state
}

fn points(sketch: &mut Sketch, places: &[(f64, f64)]) -> Vec<PointId> {
    places.iter().map(|&(x, y)| sketch.point(x, y)).collect()
}

fn line(sketch: &mut Sketch, a: (f64, f64), b: (f64, f64)) -> CurveId {
    let ends = points(sketch, &[a, b]);
    sketch.line(ends[0], ends[1])
}

fn fitted(sketch: &mut Sketch, places: &[(f64, f64)]) -> CurveId {
    let points = points(sketch, places);
    sketch.curve(Shape::Fitted { points, closed: false, start: None, end: None })
}

fn control(sketch: &mut Sketch, places: &[(f64, f64)], closed: bool) -> CurveId {
    let points = points(sketch, places);
    sketch.curve(Shape::Control { points, degree: 3, closed })
}

fn ellipse(sketch: &mut Sketch, centre: (f64, f64), direction: f64, first: f64, second: f64) -> CurveId {
    let centre = sketch.point(centre.0, centre.1);
    sketch.curve(Shape::Ellipse { centre, direction, first, second, ends: None })
}

/// A piece of an ellipse between two angles before it is squeezed.
fn oval_arc(sketch: &mut Sketch, centre: (f64, f64), direction: f64, radii: (f64, f64), angles: (f64, f64)) -> CurveId {
    let out = |angle: f64| {
        let (x, y) = (radii.0 * angle.cos(), radii.1 * angle.sin());
        let (sin, cos) = direction.sin_cos();
        (centre.0 + x * cos - y * sin, centre.1 + x * sin + y * cos)
    };
    let points = points(sketch, &[centre, out(angles.0), out(angles.1)]);
    let ends = Some((points[1], points[2]));
    sketch.curve(Shape::Ellipse { centre: points[0], direction, first: radii.0, second: radii.1, ends })
}

const WAVE: [(f64, f64); 5] = [(0.0, 0.0), (8.0, 7.0), (17.0, -2.0), (25.0, 6.0), (33.0, 1.0)];
const RING: [(f64, f64); 6] = [(20.0, 0.0), (11.0, 14.0), (-9.0, 13.0), (-21.0, 1.0), (-10.0, -12.0), (12.0, -13.0)];

/// Every kind of curve that the sketch can move, one per sketch.
fn kinds() -> Vec<(&'static str, Sketch, CurveId)> {
    let mut all = Vec::new();
    let mut add = |name, make: &dyn Fn(&mut Sketch) -> CurveId| {
        let mut sketch = Sketch::default();
        let curve = make(&mut sketch);
        all.push((name, sketch, curve));
    };
    add("line", &|s| line(s, (0.0, 0.0), (20.0, 5.0)));
    add("circle", &|s| {
        let centre = s.point(1.0, 2.0);
        s.circle(centre, 9.0)
    });
    add("arc", &|s| {
        let p = points(s, &[(0.0, 0.0), (10.0, 0.0), (-6.0, 8.0)]);
        s.arc(p[0], p[1], p[2])
    });
    add("ellipse", &|s| ellipse(s, (1.0, 1.0), 0.4, 15.0, 7.0));
    add("piece of an ellipse", &|s| oval_arc(s, (1.0, 1.0), 0.4, (15.0, 7.0), (0.3, 2.5)));
    add("fitted", &|s| fitted(s, &WAVE));
    add("closed fitted", &|s| {
        let points = points(s, &RING);
        s.curve(Shape::Fitted { points, closed: true, start: None, end: None })
    });
    add("control", &|s| control(s, &WAVE, false));
    add("closed control", &|s| control(s, &RING, true));
    all
}

/// The length of every curve: read, then driven to another value.
#[test]
fn every_curve_has_a_length() {
    for (name, mut sketch, curve) in kinds() {
        let length = Size::Length(curve);
        let (read, expected) = (sketch.measure(&length).unwrap(), size(&sketch, &length));
        assert!((read - expected).abs() < 1e-8 * expected, "{name}: {read}, not {expected}");
        for factor in [1.0, 1.2, 0.8] {
            sketch.dimension(length, factor * expected);
            let state = solved(name, &mut sketch);
            assert!(state.repeated.is_empty(), "{name}");
            sketch.dimensions.clear();
        }
    }
    // Ramanujan's second formula for the way around an ellipse, whose error is below 1e-11 of it for such radii.
    let mut sketch = Sketch::default();
    let oval = ellipse(&mut sketch, (0.0, 0.0), 1.0, 10.0, 9.0);
    let h = (1.0f64 / 19.0).powi(2);
    let around = PI * 19.0 * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()));
    assert!((sketch.measure(&Size::Length(oval)).unwrap() - around).abs() < 1e-9 * around);
}

#[test]
fn curves_of_all_kinds_are_equally_long() {
    let count = kinds().len();
    for i in 0..count {
        let (name, mut sketch, one) = kinds().swap_remove(i);
        for (other, two) in [
            ("a line", line(&mut sketch, (0.0, 40.0), (30.0, 45.0))),
            ("a spline", control(&mut sketch, &[(0.0, 60.0), (10.0, 66.0), (20.0, 55.0), (30.0, 60.0)], false)),
        ] {
            sketch.constraints = vec![Constraint::SameLength(one, two)];
            solved(&format!("{name} and {other}"), &mut sketch);
        }
    }
}

/// The middle of a curve is as far along it from both ends.
#[test]
fn every_open_curve_has_a_middle() {
    for (name, mut sketch, curve) in kinds() {
        let point = sketch.point(12.0, 12.0);
        sketch.constrain(Constraint::MidPoint(point, curve));
        if ["circle", "ellipse", "closed fitted", "closed control"].contains(&name) {
            let trouble = sketch.solve().unwrap_err();
            assert!(
                matches!(trouble, Trouble::Unsuitable { link: Link::Constraint(0), fault: Fault::Refused, .. }),
                "{name}: {trouble}"
            );
            continue;
        }
        let state = solved(name, &mut sketch);
        assert!(state.repeated.is_empty(), "{name}");
    }
    // By symmetry the middle of a spline that is its own mirror image lies on the mirror.
    let mut sketch = Sketch::default();
    let curve = fitted(&mut sketch, &[(-10.0, 0.0), (-4.0, 6.0), (4.0, 6.0), (10.0, 0.0)]);
    sketch.curves[curve].fixed = true;
    let point = sketch.point(3.0, 3.0);
    sketch.constrain(Constraint::MidPoint(point, curve));
    solved("a mirrored spline", &mut sketch);
    assert!(sketch.points[point].at.x.abs() < 1e-9);
}

/// The shortest and the longest way from points and curves to all curves.
#[test]
fn a_distance_leads_to_every_curve() {
    let mut dice = Dice(3);
    for (name, sketch, curve) in kinds() {
        for (from, make) in [
            (
                "point",
                &(|s: &mut Sketch, at: (f64, f64)| Entity::Point(s.point(at.0, at.1)))
                    as &dyn Fn(&mut Sketch, (f64, f64)) -> Entity,
            ),
            ("circle", &|s, at| {
                let centre = s.point(at.0, at.1);
                Entity::Curve(s.circle(centre, 3.0))
            }),
            ("line", &|s, at| Entity::Curve(line(s, (at.0 - 30.0, at.1 + 9.0), (at.0 + 30.0, at.1 + 12.0)))),
            ("ellipse", &|s, at| Entity::Curve(ellipse(s, (at.0, at.1 + 10.0), 0.3, 6.0, 4.0))),
            ("spline", &|s, at| {
                Entity::Curve(control(
                    s,
                    &[(at.0 - 9.0, at.1 + 9.0), (at.0, at.1), (at.0 + 5.0, at.1 + 4.0), (at.0 + 9.0, at.1 + 12.0)],
                    false,
                ))
            }),
        ] {
            if name == "line" && from == "line" {
                continue;
            }
            for far in [false, true] {
                let mut sketch = sketch.clone();
                let from_entity = make(&mut sketch, (12.0 + 5.0 * dice.next(), 30.0 + 5.0 * dice.next()));
                let reach = Size::Reach { from: from_entity, from_far: far, to: curve, far };
                let what = format!("{from} to {name}, far: {far}");
                let read = match sketch.measure(&reach) {
                    Ok(read) => read,
                    Err(why) => {
                        // A line has no far side.
                        assert!(far && (name == "line" || from == "line"), "{what}: {why}");
                        continue;
                    }
                };
                if !(far && (name == "line" || from == "line")) {
                    let expected =
                        if far && ["ellipse", "spline"].contains(&from) { read } else { size(&sketch, &reach) };
                    assert!((read - expected).abs() < 1e-7, "{what}: {read}, not {expected} {sketch:?}");
                }
                for value in [read, read + 4.0, 0.7 * read] {
                    let mut sketch = sketch.clone();
                    sketch.dimension(reach, value);
                    let state = sketch.solve().unwrap_or_else(|trouble| panic!("{what} {value}: {trouble}"));
                    let reached = sketch.measure(&reach).unwrap();
                    assert!((reached - value).abs() < 1e-8, "{what}: {reached}, not {value}");
                    assert!(state.repeated.is_empty(), "{what}");
                    if !far {
                        let own = size(&sketch, &reach);
                        assert!((own - value).abs() < 1e-7, "{what}: {own}, not {value} {:?}", sketch);
                    }
                }
            }
        }
    }
}

/// Mirrored ellipses and splines, whichever way their points are listed.
#[test]
fn everything_is_mirrored() {
    let mut dice = Dice(9);
    for backwards in [false, true] {
        for (name, places, make) in [
            (
                "control",
                WAVE.to_vec(),
                &(|s: &mut Sketch, p: &[(f64, f64)]| control(s, p, false))
                    as &dyn Fn(&mut Sketch, &[(f64, f64)]) -> CurveId,
            ),
            ("closed control", RING.to_vec(), &|s, p| control(s, p, true)),
            ("fitted", WAVE.to_vec(), &|s, p| fitted(s, p)),
            ("closed fitted", RING.to_vec(), &|s, p| {
                let points = points(s, p);
                s.curve(Shape::Fitted { points, closed: true, start: None, end: None })
            }),
        ] {
            let mut sketch = Sketch::default();
            let axis = line(&mut sketch, (40.0, -20.0), (40.0, 20.0));
            sketch.curves[axis].fixed = true;
            let one = make(&mut sketch, &places);
            let mut copy: Vec<(f64, f64)> = places.iter().map(|&(x, y)| (80.0 - x, y)).collect();
            if backwards {
                copy.reverse();
                // The first point of a closed curve stays the first.
                if name.starts_with("closed") {
                    copy.rotate_right(1);
                }
            }
            let two = make(&mut sketch, &copy);
            sketch.constrain(Constraint::Symmetric(Entity::Curve(one), Entity::Curve(two), axis));
            shake(&mut sketch, 1.0, &mut dice);
            let state = solved(name, &mut sketch);
            assert_eq!(state.free, 2 * places.len(), "{name}");
        }
    }
    let mut sketch = Sketch::default();
    let axis = line(&mut sketch, (40.0, -20.0), (45.0, 20.0));
    sketch.curves[axis].fixed = true;
    let one = ellipse(&mut sketch, (10.0, 3.0), 0.5, 12.0, 5.0);
    let two = ellipse(&mut sketch, (71.0, 0.0), PI - 0.4, 11.0, 6.0);
    sketch.constrain(Constraint::Symmetric(Entity::Curve(one), Entity::Curve(two), axis));
    assert_eq!(solved("ellipses", &mut sketch).free, 5);
}

/// Ellipses take part in rules that lines and circles know.
#[test]
fn an_ellipse_has_axes_and_radii() {
    let mut sketch = Sketch::default();
    let one = ellipse(&mut sketch, (0.0, 0.0), 0.2, 12.0, 5.0);
    let two = ellipse(&mut sketch, (30.0, 4.0), 0.9, 9.0, 6.0);
    let edge = line(&mut sketch, (0.0, 20.0), (30.0, 25.0));
    sketch.constrain(Constraint::Equal(one, two));
    sketch.constrain(Constraint::Horizontal(one));
    sketch.constrain(Constraint::Parallel(two, edge));
    sketch.dimension(Size::Angle { one, two, turned: false }, 0.5);
    sketch.dimension(Size::FirstRadius(one), 11.0);
    let state = solved("axes", &mut sketch);
    // 5 + 5 + 4 numbers less two radii, three directions and one radius.
    assert_eq!(state.free, 8);
    let Shape::Ellipse { direction, first, .. } = sketch.curves[two].shape else { panic!() };
    assert!((direction.abs() - 0.5).abs() < 1e-10 && (first - 11.0).abs() < 1e-9);
    sketch.constrain(Constraint::Vertical(two));
    assert_eq!(conflict(&mut sketch), [Link::Constraint(1), Link::Constraint(3), Link::Dimension(0)]);
    sketch.constraints.pop();
    sketch.constraints.pop();
    sketch.constrain(Constraint::Concentric(one, two));
    solved("concentric", &mut sketch);
}

/// Curves bend equally where they meet: lines, arcs, ellipses and both kinds of splines.
#[test]
fn curves_go_on_smoothly() {
    let check = |name: &str, make: &dyn Fn(&mut Sketch) -> (CurveId, CurveId)| {
        let mut sketch = Sketch::default();
        let (one, two) = make(&mut sketch);
        sketch.constrain(Constraint::Smooth(one, two));
        let state = sketch.solve().unwrap_or_else(|trouble| panic!("{name}: {trouble}"));
        assert!(state.repeated.is_empty(), "{name}");
        // The bend is measured by differences of places, which leaves an error of its own.
        assert!(gap(&sketch) < 2e-6, "{name}: {:e}", gap(&sketch));
    };
    check("fitted to arc", &|s| {
        let p = points(s, &[(0.0, 0.0), (10.0, 0.0), (0.0, 10.0), (-8.0, 13.0), (-17.0, 11.0), (-26.0, 14.0)]);
        let arc = s.arc(p[0], p[1], p[2]);
        (arc, s.curve(Shape::Fitted { points: p[2..].to_vec(), closed: false, start: None, end: None }))
    });
    check("fitted to line", &|s| {
        let p = points(s, &[(0.0, 0.0), (20.0, 0.0), (28.0, 3.0), (36.0, 1.0), (45.0, 4.0)]);
        (s.line(p[0], p[1]), s.curve(Shape::Fitted { points: p[1..].to_vec(), closed: false, start: None, end: None }))
    });
    check("fitted to fitted", &|s| {
        let p = points(s, &[(0.0, 0.0), (8.0, 4.0), (16.0, 3.0), (24.0, 0.0), (33.0, 2.0), (41.0, 7.0)]);
        let first = s.curve(Shape::Fitted { points: p[..4].to_vec(), closed: false, start: None, end: None });
        (first, s.curve(Shape::Fitted { points: p[3..].to_vec(), closed: false, start: None, end: None }))
    });
    check("control to an ellipse", &|s| {
        let oval = oval_arc(s, (0.0, 0.0), 0.0, (15.0, 8.0), (0.2, FRAC_PI_2));
        let Shape::Ellipse { ends: Some((_, end)), .. } = s.curves[oval].shape else { panic!() };
        let mut pulled = vec![end];
        pulled.extend(points(s, &[(-8.0, 8.5), (-15.0, 7.0), (-24.0, 9.0), (-30.0, 5.0)]));
        (oval, s.curve(Shape::Control { points: pulled, degree: 3, closed: false }))
    });
}

/// Points at the same distance from a curve, on both sides of it.
#[test]
fn points_lie_beside_a_curve() {
    for (name, sketch, curve) in kinds() {
        let mut sketch = sketch;
        let beside = points(&mut sketch, &[(3.0, 13.0), (14.0, 12.0), (18.0, -12.0), (6.0, 15.0)]);
        let rule = sketch.constrain(Constraint::Aside { curve, points: beside });
        let state = solved(name, &mut sketch);
        assert!(state.repeated.is_empty(), "{name}");
        sketch.dimension(Size::OffsetOf(rule), 5.0);
        let held = solved(name, &mut sketch);
        assert_eq!(held.free + 1, state.free, "{name}");
    }
}

/// Holes in a row, in a grid with one left out, and around a centre; steps and spans are dimensions.
#[test]
fn copies_stand_in_rows_and_rings() {
    let mut dice = Dice(31);
    let mut sketch = Sketch::default();
    let edge = line(&mut sketch, (0.0, 0.0), (100.0, 10.0));
    let mut hole = |s: &mut Sketch, x: f64, y: f64| {
        let centre = s.point(x + dice.next(), y + dice.next());
        s.circle(centre, 3.0 + 0.5 * dice.next())
    };
    let grid: Vec<Vec<CurveId>> =
        (0..3).map(|i| (0..4).map(|j| hole(&mut sketch, 15.0 * j as f64, 20.0 + 12.0 * i as f64)).collect()).collect();
    let set = |curves: Vec<CurveId>| curves.into_iter().map(|curve| Some(Entity::Curve(curve))).collect::<Vec<_>>();
    let row = sketch.constrain(Constraint::Row { along: Some(edge), sets: vec![set(grid[0].clone())] });
    let mut columns: Vec<Vec<Option<Entity>>> = (0..4).map(|j| set((0..3).map(|i| grid[i][j]).collect())).collect();
    columns[2][1] = None;
    let column = sketch.constrain(Constraint::Row { along: None, sets: columns });
    let state = solved("a grid", &mut sketch);
    // The edge 4, the first hole 3, the step along the edge 1, the other step 2, and the hole that is left out 3.
    assert_eq!(state.free, 13);
    sketch.dimension(Size::SpanOf(row), 48.0);
    sketch.dimension(Size::StepOf(column), 11.0);
    assert_eq!(solved("a grid with sizes", &mut sketch).free, 11);
    let at = |s: &Sketch, curve: CurveId| solver_check::circle(s, curve).0;
    assert!(((at(&sketch, grid[0][3]) - at(&sketch, grid[0][0])).length() - 48.0).abs() < 1e-9);
    assert!(((at(&sketch, grid[1][0]) - at(&sketch, grid[0][0])).length() - 11.0).abs() < 1e-9);
    sketch.dimension(Size::StepOf(row), 15.0);
    assert_eq!(conflict(&mut sketch), [Link::Dimension(0), Link::Dimension(2)]);

    let mut sketch = Sketch::default();
    let centre = sketch.fixed_point(5.0, 5.0);
    let mut sets = vec![Vec::new(), Vec::new()];
    for i in 0..6 {
        let (sin, cos) = (i as f64 * 1.0).sin_cos();
        let mut out = |r: f64| (5.0 + r * cos + 0.3 * dice.next(), 5.0 + r * sin);
        let (a, b) = (out(20.0), out(30.0));
        let spoke = line(&mut sketch, a, b);
        sets[0].push(if i == 3 { None } else { Some(Entity::Curve(spoke)) });
        let place = out(35.0);
        let hole = sketch.point(place.0, place.1);
        sets[1].push(Some(Entity::Point(hole)));
    }
    let ring = sketch.constrain(Constraint::Ring { centre, sets });
    // The first spoke, the first hole, the step, and the spoke that is left out.
    assert_eq!(solved("a ring", &mut sketch).free, 4 + 2 + 1 + 4);
    sketch.dimension(Size::StepOf(ring), FRAC_PI_3);
    assert_eq!(solved("a ring of sixths", &mut sketch).free, 10);
    sketch.dimensions[0].size = Size::SpanOf(ring);
    sketch.dimensions[0].value = 5.0 * 0.9;
    assert_eq!(solved("a ring with a span", &mut sketch).free, 10);
    assert!((size(&sketch, &Size::StepOf(ring)) - 0.9).abs() < 1e-10);
}

/// Splines and ellipses have copies too, with the directions at their ends.
#[test]
fn copies_of_all_curves() {
    for (name, sketch, curve) in kinds() {
        for ring in [false, true] {
            let mut sketch = sketch.clone();
            let centre = sketch.fixed_point(80.0, 0.0);
            let mut set = vec![Some(Entity::Curve(curve))];
            for i in 1..3 {
                let shape = sketch.curves[curve].shape.clone();
                let place = |at: Vec2| {
                    if ring {
                        let (sin, cos) = (0.9 * i as f64).sin_cos();
                        let out = at - Vec2::new(80.0, 0.0);
                        Vec2::new(80.3 + out.x * cos - out.y * sin, out.x * sin + out.y * cos)
                    } else {
                        at + Vec2::new(0.4 + 40.0 * i as f64, 5.0 * i as f64)
                    }
                };
                let news: Vec<PointId> = shape
                    .points()
                    .into_iter()
                    .map(|p| {
                        let at = place(sketch.points[p].at);
                        sketch.point(at.x, at.y)
                    })
                    .collect();
                let turn = if ring { 0.8 * i as f64 } else { 0.1 };
                let copy = match shape {
                    Shape::Line { .. } => Shape::Line { start: news[0], end: news[1] },
                    Shape::Circle { radius, .. } => Shape::Circle { centre: news[0], radius: radius + 1.0 },
                    Shape::Arc { .. } => Shape::Arc { centre: news[0], start: news[1], end: news[2] },
                    Shape::Ellipse { direction, first, second, ends, .. } => Shape::Ellipse {
                        centre: news[0],
                        direction: direction + turn,
                        first: first + 0.5,
                        second,
                        ends: ends.map(|_| (news[1], news[2])),
                    },
                    Shape::Fitted { closed, start, end, .. } => Shape::Fitted { points: news, closed, start, end },
                    Shape::Control { degree, closed, .. } => Shape::Control { points: news, degree, closed },
                    other => other,
                };
                set.push(Some(Entity::Curve(sketch.curve(copy))));
            }
            let free = {
                let alone = Sketch { constraints: Vec::new(), ..sketch.clone() };
                alone.state().unwrap().free
            };
            let sets = vec![set];
            let rule = if ring { Constraint::Ring { centre, sets } } else { Constraint::Row { along: None, sets } };
            sketch.constrain(rule);
            let state = solved(&format!("{name}, ring: {ring}"), &mut sketch);
            assert_eq!(state.free, free / 3 + if ring { 1 } else { 2 }, "{name}, ring: {ring}");
            assert!(state.repeated.is_empty(), "{name}, ring: {ring}: {state:?}");
        }
    }
}

/// Distances along any direction, angles from the x axis and in a corner, and the angle of an arc.
#[test]
fn sizes_in_any_direction() {
    let mut sketch = Sketch::default();
    let p = points(&mut sketch, &[(0.0, 0.0), (20.0, 5.0), (3.0, 18.0)]);
    let way = line(&mut sketch, (0.0, -10.0), (30.0, 10.0));
    sketch.points[p[0]].fixed = true;
    sketch.dimension(Size::Distance { from: p[0], to: p[1], along: Along::Direction(0.6) }, 25.0);
    sketch.dimension(Size::Distance { from: p[0], to: p[2], along: Along::Line(way) }, 11.0);
    sketch.dimension(Size::AngleAt { corner: p[0], from: p[1], to: p[2] }, 1.1);
    sketch.dimension(Size::Slope(way), 0.7);
    let state = solved("directions", &mut sketch);
    assert_eq!(state.free, 4 + 4 - 4);
    let at = |i: usize| sketch.points[p[i]].at;
    assert!((at(1).x * 0.6f64.cos() + at(1).y * 0.6f64.sin() - 25.0).abs() < 1e-9);
    assert!((at(2).x * 0.7f64.cos() + at(2).y * 0.7f64.sin() - 11.0).abs() < 1e-9);

    // An arc of more than half a turn, its length and its angle: 270 degrees at a radius of 4 / 1.5.
    let mut sketch = Sketch::default();
    let q = points(&mut sketch, &[(0.0, 0.0), (3.0, 0.0), (0.5, -3.0)]);
    let arc = sketch.arc(q[0], q[1], q[2]);
    sketch.dimension(Size::Sweep(arc), 1.5 * PI);
    sketch.dimension(Size::Length(arc), 4.0 * PI);
    solved("an arc", &mut sketch);
    assert!((solver_check::circle(&sketch, arc).1 - 8.0 / 3.0).abs() < 1e-9);
    sketch.dimension(Size::Radius(arc), 3.0);
    assert_eq!(conflict(&mut sketch), [0, 1, 2].map(Link::Dimension));
    sketch.dimensions.clear();
    sketch.dimension(Size::Sweep(arc), TAU + 0.1);
    assert!(matches!(sketch.solve(), Err(Trouble::Unsuitable { link: Link::Dimension(0), .. })));
}

/// What cannot hold is named, on splines and ellipses too.
#[test]
fn contradictions_on_curves_are_named() {
    // Two concentric circles cannot both touch the same circle from inside, and a point 30 mm away is on no such curve.
    for (name, mut sketch, curve) in kinds() {
        if name == "line" {
            continue;
        }
        sketch.curves[curve].fixed = true;
        let point = sketch.fixed_point(15.0, 60.0);
        sketch.constrain(Constraint::Coincident(point, Entity::Curve(curve)));
        assert_eq!(conflict(&mut sketch), [Link::Constraint(0)], "{name}");
        sketch.constraints.clear();
        let nearest = curves::distance(&sketch, curve, Vec2::new(15.0, 60.0));
        sketch.dimension(Size::Reach { from: Entity::Point(point), from_far: false, to: curve, far: false }, nearest);
        solved(name, &mut sketch);
        sketch.dimensions[0].value = nearest + 1.0;
        assert_eq!(conflict(&mut sketch), [Link::Dimension(0)], "{name}");
    }
}

/// The offset of a spline is no spline: the error says so and names the way that works.
#[test]
fn what_is_not_there_is_an_error() {
    let mut sketch = Sketch::default();
    let (one, two) = (fitted(&mut sketch, &WAVE), fitted(&mut sketch, &WAVE.map(|(x, y)| (x, y + 5.0))));
    sketch.constrain(Constraint::Offset(vec![(one, two)]));
    let Err(Trouble::Unsuitable { fault, why, .. }) = sketch.solve() else { panic!("an offset spline") };
    assert_eq!(fault, Fault::Refused, "{why}");
    assert!(why.contains("Aside"), "{why}");
}

/// At the tip of an ellipse the centre of curvature lies b^2 / a inside. An arc whose centre is drawn elsewhere may not
/// end on the other side, where it has the same radius and bends away.
#[test]
fn a_smooth_arc_bends_to_the_same_side() {
    for at in [(4.0, 1.0), (4.0, 0.0), (5.0, 0.5), (3.0, -1.0), (9.0, 2.0)] {
        let mut sketch = Sketch::default();
        let centre = sketch.point(0.0, 0.0);
        let (start, tip) = (sketch.point(0.0, -5.0), sketch.point(10.0, 0.0));
        let ends = Some((start, tip));
        let oval = sketch.curve(Shape::Ellipse { centre, direction: 0.0, first: 10.0, second: 5.0, ends });
        sketch.curves[oval].fixed = true;
        let (centre, end) = (sketch.point(at.0, at.1), sketch.point(at.0 - 5.0, at.1 + 1.0));
        let arc = sketch.arc(centre, tip, end);
        sketch.constrain(Constraint::Smooth(oval, arc));
        sketch.solve().unwrap();
        assert!((sketch.points[centre].at - Vec2::new(7.5, 0.0)).length() < 1e-8, "{at:?}");
    }
}
