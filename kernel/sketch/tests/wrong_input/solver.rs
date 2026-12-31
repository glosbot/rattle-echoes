// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The solver and its formulas.

use crate::{BAD, refused, v};
use num::Vec2;
use sketch::Drawing;
use sketch::solver::formula::{self, Formulas};
use sketch::solver::{Constraint, Entity, Links, Shape, Size, Sketch, Trouble, solve};

/// A square corner and a circle: points 0 to 4, lines 0 and 1, circle 2.
fn base() -> Sketch {
    let mut sketch = Sketch::default();
    let places = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0), (5.0, 4.0)];
    let p: Vec<usize> = places.iter().map(|&(x, y)| sketch.point(x, y)).collect();
    sketch.line(p[0], p[1]);
    sketch.line(p[1], p[2]);
    sketch.circle(p[4], 2.0);
    sketch
}

/// Both ways of asking a sketch refuse it with an error that says so, and it stays as it was.
#[track_caller]
fn unsolved(name: &str, sketch: Sketch) {
    let mut after = sketch.clone();
    let solved: Result<_, Trouble> = after.solve();
    assert!(solved.is_err() && sketch.state().is_err(), "{name}: an answer for wrong input");
    assert!(!solved.unwrap_err().to_string().is_empty(), "{name}: an error without a text");
    // Compared as texts, because a number that is none is not equal to itself.
    assert!(format!("{after:?}") == format!("{sketch:?}"), "{name}: the sketch changed");
}

#[test]
fn table() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut sketch = base();
        sketch.points[1].at = Vec2::new(bad, 0.0);
        unsolved("a point", sketch);
        let mut sketch = base();
        sketch.curves[2].shape = Shape::Circle { centre: 4, radius: bad };
        unsolved("a radius", sketch);
        let mut sketch = base();
        sketch.dimension(Size::Length(0), bad);
        unsolved("a length", sketch);
        let mut sketch = base();
        sketch.constrain(Constraint::Place(0, Vec2::new(bad, 0.0)));
        unsolved("a place", sketch);
    }
    for id in [99, usize::MAX] {
        let points = [
            Constraint::Coincident(id, Entity::Point(0)),
            Constraint::Coincident(0, Entity::Curve(id)),
            Constraint::Horizontal(id),
            Constraint::HorizontalPoints(0, id),
            Constraint::Parallel(0, id),
            Constraint::Smooth(id, 0),
            Constraint::Offset(vec![(0, id)]),
            Constraint::Aside { curve: id, points: vec![0] },
            Constraint::Aside { curve: 0, points: vec![id] },
            Constraint::Ring { centre: id, sets: vec![] },
        ];
        for constraint in points {
            let mut sketch = base();
            sketch.constrain(constraint);
            unsolved("a number that is not there", sketch);
        }
        let sizes = [
            Size::Length(id),
            Size::Radius(id),
            Size::Gap(id, 0),
            Size::Offset { line: 0, to: Entity::Point(id) },
            Size::Reach { from: Entity::Point(0), from_far: false, to: id, far: true },
            Size::AcrossAxis { axis: id, to: Entity::Point(0) },
        ];
        for size in sizes {
            assert!(base().measure(&size).is_err(), "{size:?}");
            let mut sketch = base();
            sketch.dimension(size, 3.0);
            unsolved("a size of what is not there", sketch);
        }
        let mut sketch = base();
        sketch.line(id, 0);
        unsolved("a line to nowhere", sketch);
        assert!(base().angle_at(id, 0, Vec2::ZERO).is_none());
        let mut drawing = Drawing::default();
        drawing.point(v(0.0, 0.0, 0.0));
        let links = Links { fixed: vec![Entity::Point(id)], ..Links::default() };
        refused("fixed point that is not there", solve(&mut drawing, &links), "does not exist");
        let mut named = Formulas::default();
        named.set("a", "1 mm").unwrap();
        refused("a name for no dimension", base().solve_by(&[("a".into(), id)], &named).map_err(Into::into), "");
    }
    for bad in BAD {
        let mut drawing = Drawing::default();
        drawing.point(v(0.0, 0.0, bad));
        if !bad.is_finite() {
            refused("a height that is none", solve(&mut drawing, &Links::default()), "number");
        }
    }
}

#[test]
fn formulas() {
    let deep = |open: &str, close: &str| format!("{}1{}", open.repeat(100_000), close.repeat(100_000));
    let texts = [
        (String::new(), "needed"),
        ("1+".into(), "needed"),
        (")".into(), "needed"),
        ("1/0".into(), "zero"),
        ("1e999".into(), "too large"),
        ("10^10^10".into(), "finite"),
        ("sqrt(-1)".into(), "negative"),
        ("5 mm + 3 deg".into(), "angle"),
        ("x".into(), "unknown name x"),
        (deep("(", ")"), "nested"),
        (deep("sin(", ")"), "nested"),
        (deep("-", ""), "nested"),
        ("\u{1F600}".into(), "sign"),
    ];
    for (text, word) in texts {
        refused("evaluate", formula::evaluate(&text, &[]), word);
    }
    // A long sum is a list and not deep.
    let long = format!("1{}", "+1".repeat(100_000));
    assert_eq!(formula::evaluate(&long, &[]).unwrap().value, 100_001.0);
    let mut named = Formulas::default();
    refused("a name", named.set("1a", "1"), "not a name");
    named.set("a", "b").unwrap();
    named.set("b", "a").unwrap();
    refused("a ring", named.values(&[]), "needs");
    assert!(!named.remove("c"));
}
