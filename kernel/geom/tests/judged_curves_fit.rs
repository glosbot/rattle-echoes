// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A cubic near many points, and a spline without weights in place of a conic, against `cases/judged/curves_fit.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, told, vec};
use geom::curve_tools::Fit;
use geom::{Curve, Frame, Hyperbola, Parabola, Segment, Spline};
use judged::{Case, Ours};
use num::{Result, Vec3};
use std::sync::Arc;

/// The place o with the axes ex and ey of a case.
fn frame(case: &Case) -> Frame {
    let [origin, x, y] = ["o", "ex", "ey"].map(|name| vec(case.three(name)));
    Frame { origin, x, y, z: x.cross(y) }
}

/// The point of the known curve at t and its derivative: the same as `on` in `cases/judges/ops/curves_fit.py`.
fn on(case: &Case, t: f64) -> [Vec3; 2] {
    let Frame { origin, x, y, z } = frame(case);
    let (a, b) = (case.number("a"), case.number("b"));
    let (u, v) = match case.word("shape") {
        "ellipse" => ([a * t.cos(), b * t.sin(), 0.0], [-a * t.sin(), b * t.cos(), 0.0]),
        "sine" => ([t, b * (a * t).sin(), 0.0], [1.0, a * b * (a * t).cos(), 0.0]),
        "helix" => ([a * t.cos(), a * t.sin(), b * t], [-a * t.sin(), a * t.cos(), b]),
        "line" => ([t, 0.0, 0.0], [1.0, 0.0, 0.0]),
        other => panic!("{other}"),
    };
    [origin + x * u[0] + y * u[1] + z * u[2], x * v[0] + y * v[1] + z * v[2]]
}

/// The points of a case, with the directions at both ends where the case gives them.
fn cloud(case: &Case) -> (Vec<Vec3>, [Option<Vec3>; 2]) {
    let count = case.number("count") as usize;
    let closed = case.number("closed") != 0.0;
    let [from, to] = case.two("span");
    let z = frame(case).z;
    let place = |i: usize| {
        let part = i as f64 / if closed { count } else { count - 1 } as f64;
        from + (to - from) * if case.word("shape") == "line" { part * part } else { part }
    };
    let noise = |i: usize| case.number("noise") * (i as f64 * 77.7).sin();
    let points = (0..count).map(|i| on(case, place(i))[0] + z * noise(i)).collect();
    let ends = if case.number("ends") != 0.0 { [from, to].map(|t| Some(on(case, t)[1])) } else { [None, None] };
    (points, ends)
}

fn fit(case: &Case) -> Result<Fit> {
    let (points, ends) = cloud(case);
    Spline::near_points(&points, case.number("closed") != 0.0, ends, case.number("tol"))
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// How far each point lies from the curve, found without the kernel's own search: the nearest of many places, and from
/// there a search by thirds between its neighbours.
fn distances(curve: &Spline, points: &[Vec3]) -> Vec<f64> {
    let (first, last) = curve.domain();
    let count = 20_000;
    let step = (last - first) / count as f64;
    let samples: Vec<Vec3> = (0..=count).map(|i| curve.point(first + step * i as f64)).collect();
    let one = |&p: &Vec3| {
        let square = |q: Vec3| (q - p).dot(q - p);
        let best = (0..=count).min_by(|&i, &j| square(samples[i]).total_cmp(&square(samples[j]))).unwrap_or(0);
        let mut low = first + step * best.saturating_sub(1) as f64;
        let mut high = (first + step * (best + 1) as f64).min(last);
        for _ in 0..80 {
            let third = (high - low) / 3.0;
            if square(curve.point(low + third)) < square(curve.point(high - third)) {
                high -= third;
            } else {
                low += third;
            }
        }
        (curve.point(low) - p).length().min((samples[best] - p).length())
    };
    points.iter().map(one).collect()
}

fn most(values: Vec<f64>) -> f64 {
    values.into_iter().fold(0.0, f64::max)
}

/// The spline that the parameters of a case describe.
fn spline(case: &Case) -> Spline {
    let weights = case.list("weights");
    let even = weights.iter().all(|&w| w == weights[0]);
    Spline {
        degree: case.number("degree") as usize,
        knots: case.list("knots"),
        points: points(case, "points"),
        weights: if even { Vec::new() } else { weights },
    }
}

/// The conic of a case, or its spline, as a piece from span[0] to span[1].
fn conic(case: &Case) -> Result<Segment> {
    let [start, end] = case.two("span");
    let frame = frame(case);
    let (a, b) = (case.number("a"), case.number("b"));
    let curve = match case.word("shape") {
        "ellipse" if a == b => Curve::Circle { frame, radius: a },
        "ellipse" => Curve::Ellipse { frame, major: a, minor: b },
        "hyperbola" => return Hyperbola::new(frame, a, b)?.piece(start, end),
        "parabola" => return Parabola::new(frame, a)?.piece(start, end),
        "spline" => Curve::Spline(Arc::new(spline(case))),
        "line" => {
            let ends = points(case, "points");
            let direction = (ends[1] - ends[0]) * (1.0 / (ends[1] - ends[0]).length());
            Curve::Line { origin: ends[0], direction }
        }
        other => panic!("{other}"),
    };
    Ok(Segment { curve, start, end })
}

fn plain(case: &Case) -> Result<Ours> {
    let old = conic(case)?;
    let new = old.without_weights(case.number("limit"))?;
    let Curve::Spline(made) = &new.curve else { panic!("no spline: {new:?}") };
    let rational = if made.weights.is_empty() { 0.0 } else { 1.0 };
    let at = |segment: &Segment, i: usize, n: usize| {
        segment.curve.point(segment.start + (segment.end - segment.start) * i as f64 / n as f64)
    };
    if case.number("rough") != 0.0 {
        // The promise: at the same parameter no farther than the limit
        let far = most((0..=5000).map(|i| (at(&old, i, 5000) - at(&new, i, 5000)).length()).collect());
        let inside = if far <= case.number("limit") { 1.0 } else { 0.0 };
        println!("case {}: {} points, farthest {far:.3e}", case.name, made.points.len());
        return Ok(Ours::numbers(&[("inside", inside), ("rational", rational)]));
    }
    let mut ours = told(&new, 5)?;
    ours.values.push(("rational".into(), [rational].to_vec()));
    if case.number("same") != 0.0 {
        ours.values.extend((0..5).map(|i| (format!("at{i}"), list(at(&new, i, 4)))));
    }
    Ok(ours)
}

#[test]
fn curves_fit() {
    judged::compare("curves_fit", |case| match case.word("what") {
        "plain" => plain(case),
        "refused" => {
            let fit = Spline::near_points(&points(case, "points"), false, [None, None], case.number("tol"))?;
            told(&whole(fit.curve), 5)
        }
        "near" => {
            let fit = fit(case)?;
            let tolerance = case.number("tol");
            if case.number("noise") == 0.0 && tolerance <= 1e-6 {
                return told(&whole(fit.curve), 5);
            }
            let far = most(distances(&fit.curve, &cloud(case).0));
            let inside = if far <= tolerance && fit.distance <= tolerance { 1.0 } else { 0.0 };
            Ok(Ours::numbers(&[("inside", inside)]))
        }
        other => panic!("{other}"),
    });
}

/// `Fit::distance` is what an independent measurement finds, and the curve has few points: far fewer than were given,
/// and not more than about twice as many as OpenCascade's curve of the same degree (`their_poles`, in the file).
#[test]
fn distance_and_number_of_points() {
    let mut wrong = Vec::new();
    for case in judged::cases("curves_fit").into_iter().filter(|case| case.kind == "numbers" || case.kind == "curve") {
        if case.word("what") != "near" {
            continue;
        }
        let (given, ends) = cloud(&case);
        let tolerance = case.number("tol");
        let fit = fit(&case).unwrap();
        let far = most(distances(&fit.curve, &given));
        let (ours, theirs) = (fit.curve.points.len(), case.number("their_poles") as usize);
        println!(
            "case {}: {} points given, ours {ours}, OpenCascade {theirs}; distance told {:.3e}, measured {far:.3e}",
            case.name,
            given.len(),
            fit.distance
        );
        let mut say = |fine: bool, what: &str| {
            if !fine {
                wrong.push(format!("{}: {what}", case.name));
            }
        };
        say(far <= tolerance, "a point lies too far");
        say((far - fit.distance).abs() <= 1e-9 + 1e-3 * far, "the distance that is told is another one");
        let loose = case.number("noise") < tolerance && given.len() >= 50;
        // At a tolerance near the rounding of a curve many points are needed: then only fewer than were given
        let few = if tolerance < 1e-3 { ours < given.len() } else { ours * 5 <= given.len() };
        say(!loose || few, "not far fewer points than were given");
        say(!loose || ours <= 2 * theirs, "more than twice OpenCascade's number of points");
        let closed = case.number("closed") != 0.0;
        say(fit.curve.is_closed() == closed, "open and closed");
        if !closed {
            say((fit.curve.points[0] - given[0]).length() == 0.0, "the first point");
            say((fit.curve.points[ours - 1] - given[given.len() - 1]).length() == 0.0, "the last point");
        }
        for (end, way) in ends.iter().enumerate() {
            let Some(way) = way else { continue };
            let t = if end == 0 { fit.curve.domain().0 } else { fit.curve.domain().1 };
            let along = fit.curve.derivatives(t)[1];
            say(along.cross(*way).length() <= 1e-9 * along.length() * way.length(), "a direction");
            say(along.dot(*way) > 0.0, "a direction is turned");
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
}

/// What OpenCascade accepts and we refuse, so no case can show it: no tolerance or a negative one, a point that is no
/// number, points that are all one, a closed curve with a direction, and a limit that no spline can hold.
#[test]
fn what_is_refused() {
    let line = [Vec3::ZERO, Vec3::X, Vec3::Y];
    for tolerance in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(Spline::near_points(&line, false, [None, None], tolerance).is_err(), "{tolerance}");
    }
    let broken = [Vec3::ZERO, Vec3::new(f64::NAN, 0.0, 0.0), Vec3::Y];
    assert!(Spline::near_points(&broken, false, [None, None], 0.1).is_err());
    assert!(Spline::near_points(&[Vec3::X; 5], false, [None, None], 0.1).is_err());
    assert!(Spline::near_points(&line[..2], true, [None, None], 0.1).is_err());
    assert!(Spline::near_points(&line, true, [Some(Vec3::X), None], 0.1).is_err());
    assert!(Spline::near_points(&line, false, [Some(Vec3::ZERO), None], 0.1).is_err());
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 5.0 }, start: 0.0, end: 3.0 };
    for limit in [0.0, -1.0, f64::NAN, 1e-12] {
        assert!(circle.without_weights(limit).is_err(), "{limit}");
    }
}
