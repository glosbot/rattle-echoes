// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules and sizes that a sketch gets by itself, against figures whose rules are known.

mod auto_figures;
mod solver_check;

use auto_figures::{NUMBERS, drawn, figures};
use num::{Fault, Vec2, Vec3};
use sketch::auto::{Limits, Proposal, Rule, propose, propose_for};
use sketch::solver::{Constraint, Dimension, Entity, Links, Shape, Size, Sketch, solve};
use sketch::{Curve, CurveKind, Drawing};
use solver_check::{Dice, gap, open};

/// What has to be true of every proposal, measured without the solver's own equations.
fn holds(drawn: &Sketch, limits: &Limits, found: &Proposal) {
    let mut solved = drawn.clone();
    for step in &found.steps {
        match &step.rule {
            Rule::Constraint(constraint) => drop(solved.constrain(constraint.clone())),
            Rule::Dimension(dimension) => solved.dimensions.push(*dimension),
        }
    }
    let state = solved.solve().unwrap();
    assert_eq!(state.free, 0);
    assert!(state.repeated.is_empty(), "{:?}", state.repeated);
    assert_eq!(solved, found.sketch);
    assert!(gap(&solved) < 1e-9, "{}", gap(&solved));
    for (a, b) in drawn.points.iter().zip(&solved.points) {
        assert!((a.at - b.at).length() <= limits.place + 1e-9);
    }
}

#[test]
fn known_figures() {
    let limits = Limits::default();
    let figures = figures();
    assert!(figures.len() >= 30);
    let mut bad = 0;
    for figure in &figures {
        assert!(gap(&figure.sketch) < 1e-9, "{}", figure.name);
        for rule in &figure.known {
            let off = open(&figure.sketch, rule);
            assert!(off < 1e-9, "{}: {rule:?} is off by {off}", figure.name);
        }
        for first in 0..NUMBERS.len() {
            let drawn = drawn(&figure.sketch, 0.05, first);
            let found = match propose(&drawn, &limits) {
                Ok(found) => found,
                Err(error) => {
                    println!("{} {first}: {error:?}", figure.name);
                    bad += 1;
                    continue;
                }
            };
            holds(&drawn, &limits, &found);
            for rule in &figure.known {
                let off = open(&found.sketch, rule);
                if off > 1e-9 {
                    println!("{} {first}: missed {rule:?} by {off}", figure.name);
                    bad += 1;
                }
            }
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn nothing_to_find_and_nothing_to_do() {
    // Four corners without any rule: only sizes
    let mut sketch = Sketch::default();
    let corners = [(1.3, 2.1), (33.7, 7.9), (41.2, 29.6), (12.9, 21.4)].map(|(x, y)| sketch.point(x, y));
    for i in 0..4 {
        sketch.line(corners[i], corners[(i + 1) % 4]);
    }
    let found = propose(&sketch, &Limits { place: 0.02, angle: 0.01 }).unwrap();
    holds(&sketch, &Limits { place: 0.02, angle: 0.01 }, &found);
    let rules = found.steps.iter().filter(|step| matches!(step.rule, Rule::Constraint(_))).count();
    assert_eq!(rules, 1, "only the place of one corner: {:?}", found.steps);
    // Once more: it is finished
    let again = propose(&found.sketch, &Limits::default()).unwrap();
    assert!(again.steps.is_empty());
    assert_eq!(again.sketch, found.sketch);
    // And an empty one
    let empty = propose(&Sketch::default(), &Limits::default()).unwrap();
    assert!(empty.steps.is_empty() && empty.state.free == 0);
}

#[test]
fn what_is_refused() {
    let mut sketch = Sketch::default();
    let (a, b) = (sketch.point(0.0, 0.0), sketch.point(20.0, 3.0));
    let line = sketch.line(a, b);
    for limits in [(0.0, 0.1), (-1.0, 0.1), (f64::NAN, 0.1), (0.1, 0.0), (0.1, 1.0), (0.1, f64::NAN)] {
        let limits = Limits { place: limits.0, angle: limits.1 };
        assert_eq!(propose(&sketch, &limits).unwrap_err().fault, Fault::Argument);
    }
    let mut torn = sketch.clone();
    torn.dimension(Size::Length(line), 10.0);
    torn.dimension(Size::Length(line), 12.0);
    assert_eq!(propose(&torn, &Limits::default()).unwrap_err().fault, Fault::Refused);
    let points = [(30.0, 0.0), (40.0, 12.0), (52.0, 9.0)].map(|(x, y)| sketch.point(x, y)).to_vec();
    sketch.curve(Shape::Fitted { points, closed: false, start: Some(0.3), end: None });
    let error = propose(&sketch, &Limits::default()).unwrap_err();
    assert_eq!(error.fault, Fault::Missing);
    assert!(error.text.contains("spline 1"), "{}", error.text);
}

#[test]
fn far_away_small_and_large() {
    for (scale, away) in [(1.0, 1e5), (0.01, 0.0), (1000.0, 0.0)] {
        let limits = Limits { place: 0.1 * scale, ..Limits::default() };
        for figure in figures() {
            let mut sketch = drawn(&figure.sketch, 0.05, 11);
            for point in &mut sketch.points {
                point.at = point.at * scale + if point.fixed { Vec2::new(0.0, 0.0) } else { Vec2::new(away, -away) };
            }
            for curve in &mut sketch.curves {
                match &mut curve.shape {
                    Shape::Circle { radius, .. } => *radius *= scale,
                    Shape::Ellipse { first, second, .. } => (*first, *second) = (*first * scale, *second * scale),
                    _ => {}
                }
            }
            let found = propose(&sketch, &limits).unwrap_or_else(|e| panic!("{} times {scale}: {e:?}", figure.name));
            holds(&sketch, &limits, &found);
            // With a fixed point left behind, or numbers rounded to 0.1 mm of a figure a hundred times smaller, others hold
            if figure.sketch.points.iter().any(|point| point.fixed) && away > 0.0 {
                continue;
            }
            for rule in &figure.known {
                let off = open(&found.sketch, rule);
                assert!(off < 1e-9 * scale.max(1.0), "{} times {scale}: {rule:?} by {off}", figure.name);
            }
        }
    }
}

#[test]
fn heaps_of_curves() {
    // Whatever is drawn, the answer is a sketch that is held, or an error, and never a wrong one
    let mut dice = Dice(5);
    let (mut failed, mut slowest) = (0, std::time::Duration::ZERO);
    for round in 0..300 {
        let mut sketch = Sketch::default();
        let mut place = |sketch: &mut Sketch| {
            let old = sketch.points.len();
            // Often a point that is there, or one on a coarse grid, so that much nearly fits
            let grid = |x: f64| (x * 6.0).round() * 5.0;
            let near = Vec2::new(grid(dice.next()) + 0.08 * dice.next(), grid(dice.next()) + 0.08 * dice.next());
            if old > 0 && dice.next() > 0.3 { dice.below(old) } else { sketch.point(near.x, near.y) }
        };
        for i in 0..4 + round % 12 {
            let (a, b, c) = (place(&mut sketch), place(&mut sketch), place(&mut sketch));
            let at = |p: usize| sketch.points[p].at;
            let far = (at(a) - at(b)).length().min((at(b) - at(c)).length()).min((at(a) - at(c)).length());
            if far < 1.0 {
                continue;
            }
            let radius = (at(a) - at(b)).length() / 2.0;
            match (i + round) % 5 {
                0 | 1 => drop(sketch.line(a, b)),
                2 => drop(sketch.circle(a, radius)),
                3 => {
                    let way = (at(c) - at(a)).unit().unwrap() * (at(b) - at(a)).length();
                    let end = at(a) + way;
                    let end = sketch.point(end.x, end.y);
                    sketch.arc(a, b, end);
                }
                _ => drop(sketch.curve(Shape::Fitted { points: vec![a, b, c], closed: false, start: None, end: None })),
            }
        }
        let clock = std::time::Instant::now();
        let answer = propose(&sketch, &Limits::default());
        slowest = slowest.max(clock.elapsed());
        match answer {
            Ok(found) => holds(&sketch, &Limits::default(), &found),
            Err(error) => {
                assert_eq!(error.fault, Fault::Limit, "{round}: {error:?}");
                failed += 1;
            }
        }
    }
    println!("{failed} of 300 heaps got no proposal, the slowest took {slowest:?}");
    // Among tangles of splines a few are left where the rules together have more than one solution
    assert!(failed <= 6);
}

#[test]
fn a_drawing_with_rules_of_its_own() {
    // The user fixed the origin and gave one width; an erased point stands in the way
    let mut drawing = Drawing::default();
    let points = [(0.0, 0.0), (0.03, 0.02), (29.96, -0.04), (30.02, 17.95), (-0.01, 18.03), (30.0, 40.0)];
    drawing.points = points.map(|(x, y)| Vec3::new(x, y, 0.0)).to_vec();
    drawing.gone = vec![5];
    for (start, end) in [(1, 2), (2, 3), (3, 4), (4, 1)] {
        drawing.curves.push(Curve { kind: CurveKind::Line { start, end }, construction: false, reference: false });
    }
    let mut links = Links { fixed: vec![Entity::Point(0)], ..Links::default() };
    links.dimensions.push(Dimension { size: Size::Length(0), value: 30.0, driving: true });
    let found = propose_for(&drawing, &links, &Limits::default()).unwrap();
    found.add_to(&mut links);
    assert_eq!(links.dimensions.len(), 2);
    assert!(links.constraints.contains(&Constraint::Coincident(0, Entity::Point(1))));
    let state = solve(&mut drawing, &links).unwrap();
    assert!(state.free == 0 && state.repeated.is_empty());
    for (p, (x, y)) in drawing.points[1..5].iter().zip([(0.0, 0.0), (30.0, 0.0), (30.0, 18.0), (0.0, 18.0)]) {
        assert!((*p - Vec3::new(x, y, 0.0)).length() < 1e-9, "{p:?}");
    }
}

#[test]
fn a_large_plate() {
    let mut sketch = Sketch::default();
    let corners = [(0.0, 0.0), (220.0, 0.0), (220.0, 160.0), (0.0, 160.0)].map(|(x, y)| sketch.point(x, y));
    for i in 0..4 {
        sketch.line(corners[i], corners[(i + 1) % 4]);
    }
    for i in 0..150 {
        let centre = sketch.point(12.0 + 14.0 * f64::from(i % 15), 10.0 + 15.0 * f64::from(i / 15));
        sketch.circle(centre, 4.0);
    }
    let drawn = drawn(&sketch, 0.05, 3);
    let clock = std::time::Instant::now();
    let found = propose(&drawn, &Limits::default()).unwrap();
    println!("150 holes: {} steps in {:?}", found.steps.len(), clock.elapsed());
    holds(&drawn, &Limits::default(), &found);
}

/// Numbers from -1 to 1 by which a hand misses.
const MISSES: [f64; 17] =
    [0.62, -0.95, 0.18, 0.77, -0.41, -0.68, 0.99, 0.05, -0.23, 0.51, -0.84, 0.36, -0.07, 0.91, -0.55, 0.28, -1.0];
fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}
fn add(d: &mut Drawing, kind: CurveKind) {
    d.curves.push(Curve { kind, construction: false, reference: false });
}
fn corners(x: f64, y: f64) -> [Vec3; 4] {
    [at(-x, -y), at(x, -y), at(x, y), at(-x, y)]
}
/// A square plate with round corners, four slots, four screw holes and a bore.
fn slotted_plate(travel: f64, pitch: f64) -> Drawing {
    let mut d = Drawing::default();
    let (h, r) = (34.0, 6.0);
    let ends = [
        at(r - h, -h),
        at(h - r, -h),
        at(h, r - h),
        at(h, h - r),
        at(h - r, h),
        at(r - h, h),
        at(-h, h - r),
        at(-h, r - h),
    ]
    .map(|p| d.point(p));
    let c = corners(h - r, h - r);
    let c = [c[1], c[2], c[3], c[0]].map(|p| d.point(p));
    for s in 0..4 {
        add(&mut d, CurveKind::Line { start: ends[2 * s], end: ends[2 * s + 1] });
        add(&mut d, CurveKind::Arc { centre: c[s], start: ends[2 * s + 1], end: ends[(2 * s + 2) % 8] });
    }
    for m in corners(22.0, 27.0) {
        let [l, r] = [-1.0, 1.0].map(|s| m + Vec3::X * (s * travel / 2.0));
        let u = Vec3::Y * 2.5;
        let e = [l - u, r - u, r + u, l + u].map(|p| d.point(p));
        let [l, r] = [l, r].map(|p| d.point(p));
        add(&mut d, CurveKind::Line { start: e[0], end: e[1] });
        add(&mut d, CurveKind::Arc { centre: r, start: e[1], end: e[2] });
        add(&mut d, CurveKind::Line { start: e[2], end: e[3] });
        add(&mut d, CurveKind::Arc { centre: l, start: e[3], end: e[0] });
    }
    for (c, radius) in corners(pitch / 2.0, pitch / 2.0).map(|c| (c, 1.7)).into_iter().chain([(Vec3::ZERO, 11.5)]) {
        let centre = d.point(c);
        add(&mut d, CurveKind::Circle { centre, radius });
    }
    d
}
/// The drawing as a hand makes it: each number off by up to `off` millimetres.
fn hand(m: &Drawing, off: f64) -> Drawing {
    let mut k = MISSES.iter().cycle().map(|n| n * off * 0.5_f64.sqrt());
    let mut d = m.clone();
    for p in &mut d.points {
        (p.x, p.y) = (p.x + k.next().unwrap(), p.y + k.next().unwrap());
    }
    for c in &mut d.curves {
        if let CurveKind::Circle { radius, .. } = &mut c.kind {
            *radius += k.next().unwrap();
        }
    }
    d
}

/// The centre of one corner lies 0.19 mm beside the end of a slot by chance. That is no rule, and it must not take the
/// place of those that were meant.
#[test]
fn what_lies_close_by_chance() {
    for travel in [4.0, 5.0, 7.0, 10.0] {
        for pitch in [30.0, 31.0, 33.0] {
            for off in [0.02, 0.05, 0.07] {
                let meant = slotted_plate(travel, pitch);
                let drawn = hand(&meant, off);
                let found = propose_for(&drawn, &Links::default(), &Limits::default()).unwrap();
                holds(&Sketch::of(&drawn, &Links::default()).unwrap(), &Limits::default(), &found);
                for (point, solved) in meant.points.iter().zip(&found.sketch.points) {
                    let away = (point.x - solved.at.x).hypot(point.y - solved.at.y);
                    assert!(away < 1e-6, "travel {travel}, pitch {pitch}, off {off}: {away} mm");
                }
            }
        }
    }
}

/// Two openings in a plate, so far apart that each lies like the mirror image of the other at one of its own sides. Some
/// rules then say something new only as long as the drawing is off: they must not be taken.
#[test]
fn what_seems_new_beside_the_right_place() {
    let rounded = |drawing: &mut Drawing, low: Vec3, high: Vec3, r: f64| {
        let (a, b) = (low + at(r, r), high - at(r, r));
        let ends = [
            at(a.x, low.y),
            at(b.x, low.y),
            at(high.x, a.y),
            at(high.x, b.y),
            at(b.x, high.y),
            at(a.x, high.y),
            at(low.x, b.y),
            at(low.x, a.y),
        ]
        .map(|p| drawing.point(p));
        let centres = [at(b.x, a.y), b, at(a.x, b.y), a].map(|p| drawing.point(p));
        for (side, centre) in centres.into_iter().enumerate() {
            add(drawing, CurveKind::Line { start: ends[2 * side], end: ends[2 * side + 1] });
            let (start, end) = (ends[2 * side + 1], ends[(2 * side + 2) % 8]);
            add(drawing, CurveKind::Arc { centre, start, end });
        }
    };
    for opening in [14.5, 15.0] {
        for off in [0.02, 0.03, 0.04, 0.05, 0.06] {
            let long = 32.0 + 3.0 * opening;
            let mut meant = Drawing::default();
            rounded(&mut meant, Vec3::ZERO, at(long, 24.0), 4.0);
            for from in [17.0, long - 17.0 - opening] {
                rounded(&mut meant, at(from, 5.0), at(from + opening, 19.0), 2.0);
            }
            for x in [9.0, long - 9.0] {
                let centre = meant.point(at(x, 12.0));
                add(&mut meant, CurveKind::Circle { centre, radius: 2.5 });
            }
            let drawn = hand(&meant, off);
            let limits = Limits::default();
            let found = propose_for(&drawn, &Links::default(), &limits);
            let found = found.unwrap_or_else(|error| panic!("opening {opening}, off {off}: {error:?}"));
            holds(&Sketch::of(&drawn, &Links::default()).unwrap(), &limits, &found);
        }
    }
}
