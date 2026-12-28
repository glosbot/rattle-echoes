// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of curves and curves written another way, against `cases/judged/curves_cut.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, told, vec};
use geom::{Curve, Frame, Parabola, Segment, Spline};
use std::sync::Arc;

/// The segment of a case, walked from `ends[0]` to `ends[1]`; without ends all of its spline.
fn segment(case: &judged::Case) -> num::Result<Segment> {
    let three = |name| vec(case.three(name));
    let [start, end] = if case.word("op") == "domain" {
        let knots = case.list("knots");
        [knots[0], knots[knots.len() - 1]]
    } else {
        case.two("ends")
    };
    let kind = case.word("curve");
    let curve = match kind {
        "line" => Curve::Line { origin: three("origin"), direction: three("direction").unit().unwrap() },
        "spline" => {
            let mut weights = case.list("weights");
            if weights.iter().all(|&w| w == 1.0) {
                weights.clear();
            }
            let degree = case.number("degree") as usize;
            let spline = Spline { degree, knots: case.list("knots"), points: points(case, "points"), weights };
            Curve::Spline(Arc::new(spline))
        }
        _ => {
            let frame = Frame::new(three("centre"), three("z"), three("x")).unwrap();
            let sizes = case.list("sizes");
            match kind {
                "circle" => Curve::Circle { frame, radius: sizes[0] },
                "ellipse" => Curve::Ellipse { frame, major: sizes[0], minor: sizes[1] },
                "parabola" => return Parabola::new(frame, sizes[0])?.piece(start, end),
                other => panic!("{other}"),
            }
        }
    };
    Ok(Segment { curve, start, end })
}

/// The pieces one after the other, told as one curve. The parts of a split have no gap between them, so the length, the
/// centre and the box of the whole are those of the parts together.
fn split(old: &Segment, places: &[f64]) -> num::Result<judged::Ours> {
    let parts = old.split(places)?;
    let mut all = told(old, 5)?;
    let (mut length, mut sum, mut low, mut high) = (0.0, vec([0.0; 3]), [f64::MAX; 3], [f64::MIN; 3]);
    for (i, part) in parts.iter().enumerate() {
        let one = told(part, 2)?;
        let value = |name: &str| one.values.iter().find(|v| v.0 == name).unwrap().1.clone();
        let long = value("length")[0];
        let centre = value("centre");
        length += long;
        sum = sum + vec([centre[0], centre[1], centre[2]]) * long;
        for k in 0..3 {
            low[k] = low[k].min(value("box")[k]);
            high[k] = high[k].max(value("box")[k + 3]);
        }
        all.values.push((format!("length{i}"), vec![long]));
        all.values.push((format!("from{i}"), list(part.start_point())));
        all.values.push((format!("to{i}"), list(part.end_point())));
    }
    for (name, values) in &mut all.values {
        match name.as_str() {
            "length" => *values = vec![length],
            "centre" => *values = list(sum / length),
            "box" => *values = [low, high].concat(),
            _ => {}
        }
    }
    Ok(all)
}

#[test]
fn curves_cut() {
    judged::compare("curves_cut", |case| {
        let old = segment(case)?;
        match case.word("op") {
            "cut" => {
                let [from, to] = case.two("part");
                let piece = old.cut(from, to)?;
                let mut result = told(&piece, 5)?;
                result.values.push(("mid".into(), list(piece.curve.point((from + to) / 2.0))));
                Ok(result)
            }
            "split" => split(&old, &case.list("places")),
            "start" => {
                let new = old.starting_at(case.number("t"))?;
                let mut result = told(&new, 5)?;
                result.values.push(("mid".into(), list(new.curve.point((new.start + new.end) / 2.0))));
                Ok(result)
            }
            "domain" => {
                let Curve::Spline(spline) = &old.curve else { panic!("only a spline has a domain") };
                let [first, last] = case.two("to");
                let spline = spline.with_domain(first, last)?;
                let at = spline.point(first + 0.3 * (last - first));
                let new = Segment { curve: Curve::Spline(Arc::new(spline)), start: first, end: last };
                let mut result = told(&new, 5)?;
                result.values.push(("at".into(), list(at)));
                Ok(result)
            }
            "reversed" => told(&old.reversed(), 5),
            other => panic!("{other}"),
        }
    });
}

// OpenCascade trims a circle to any pair of parameters, so these refusals are ours alone.
#[test]
fn places_outside_are_refused() {
    let frame = Frame::new(vec([0.0; 3]), vec([0.0, 0.0, 1.0]), vec([1.0, 0.0, 0.0])).unwrap();
    let arc = Segment { curve: Curve::Circle { frame, radius: 2.0 }, start: 3.0, end: 1.0 };
    assert!(arc.cut(1.0, 3.0).is_ok());
    for (from, to) in [(0.5, 2.0), (2.0, 3.5), (2.0, 2.0), (f64::NAN, 2.0)] {
        assert!(arc.cut(from, to).is_err(), "{from} {to}");
    }
    assert!(arc.split(&[2.0, f64::NAN]).is_err() && arc.split(&[0.0]).is_err());
    // An arc that is not closed has a first place
    assert!(arc.starting_at(2.0).is_err());
    let whole = Segment { start: 0.0, end: std::f64::consts::TAU, ..arc };
    assert!(whole.starting_at(7.0).is_err() && whole.starting_at(f64::NAN).is_err());
    let spline = Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 1.0],
        points: vec![vec([0.0; 3]), vec([1.0, 0.0, 0.0])],
        weights: Vec::new(),
    };
    for (first, last) in [(0.0, f64::INFINITY), (f64::NAN, 1.0), (2.0, 2.0)] {
        assert!(spline.with_domain(first, last).is_err(), "{first} {last}");
    }
}
