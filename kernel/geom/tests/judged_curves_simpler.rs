// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A spline curve or surface with fewer points, against `cases/judged/curves_simpler.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, told};
use geom::{Curve, Segment, Spline, SplineSurface};
use judged::{Case, Ours};
use num::{Result, Vec3};
use std::sync::Arc;

/// Weights that are all 1 are none.
fn weights(case: &Case) -> Vec<f64> {
    let weights = case.list("weights");
    if weights.iter().all(|&w| w == 1.0) { Vec::new() } else { weights }
}

/// The curve of a case, after its added knots and raised degree.
fn curve(case: &Case) -> Spline {
    let mut spline = Spline {
        degree: case.number("degree") as usize,
        knots: case.list("knots"),
        points: points(case, "points"),
        weights: weights(case),
    };
    // What is wrong is left to `simpler` to see
    if case.word("what") == "refused" {
        return spline;
    }
    for t in case.list("added").into_iter().filter(|&t| t >= 0.0) {
        spline = spline.with_knot(t, 1);
    }
    match case.number("raised") as usize {
        0 => spline,
        degree => spline.raised(degree),
    }
}

fn surface(case: &Case) -> SplineSurface {
    let mut surface = SplineSurface {
        degree_u: case.number("degree_u") as usize,
        degree_v: case.number("degree_v") as usize,
        knots_u: case.list("knots_u"),
        knots_v: case.list("knots_v"),
        points: points(case, "points"),
        weights: weights(case),
    };
    for t in case.list("added_u").into_iter().filter(|&t| t >= 0.0) {
        surface = surface.with_knot_u(t, 1);
    }
    for t in case.list("added_v").into_iter().filter(|&t| t >= 0.0) {
        surface = surface.with_knot_v(t, 1);
    }
    match (case.number("raise_u") as usize, case.number("raise_v") as usize) {
        (0, _) => surface,
        (u, v) => surface.raised(u, v),
    }
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// The parameter at the part f of a range.
fn part((first, last): (f64, f64), f: f64) -> f64 {
    first + (last - first) * f
}

/// The largest distance between places with the same parameters.
fn apart_curves(a: &Spline, b: &Spline) -> f64 {
    let places = (0..=4000).map(|i| part(a.domain(), i as f64 / 4000.0));
    places.map(|t| (a.point(t) - b.point(t)).length()).fold(0.0, f64::max)
}

fn apart_surfaces(a: &SplineSurface, b: &SplineSurface) -> f64 {
    let mut most = 0.0f64;
    for i in 0..=120 {
        for j in 0..=120 {
            let (u, v) = (part(a.domain_u(), i as f64 / 120.0), part(a.domain_v(), j as f64 / 120.0));
            most = most.max((a.point(u, v) - b.point(u, v)).length());
        }
    }
    most
}

/// The knots of a rule with five places over -1 to 1, with their shares.
const PLACES: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

/// The places and their shares of a rule over all steps of the knots, each step cut in eight parts.
fn rule(knots: &[f64]) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    for step in knots.windows(2).filter(|step| step[1] > step[0]) {
        let half = (step[1] - step[0]) / 16.0;
        for i in 0..8 {
            let middle = step[0] + half * (2 * i + 1) as f64;
            found.extend(PLACES.map(|(place, share)| (middle + half * place, share * half)));
        }
    }
    found
}

/// Area and centre of a surface, by sums over its derivatives.
fn area(surface: &SplineSurface) -> (f64, Vec3) {
    let (mut area, mut sum) = (0.0, Vec3::ZERO);
    let whole = geom::Surface::Spline(Arc::new(surface.clone()));
    let across = rule(&surface.knots_v);
    for (u, a) in rule(&surface.knots_u) {
        for &(v, b) in &across {
            let d = whole.derivatives(u, v);
            let piece = d.u.cross(d.v).length() * a * b;
            area += piece;
            sum = sum + d.point * piece;
        }
    }
    (area, sum * (1.0 / area))
}

fn ours_curve(case: &Case) -> Result<Ours> {
    let old = curve(case);
    let tolerance = case.number("tol");
    let new = old.simpler(tolerance)?;
    if case.word("what") == "refused" {
        return told(&whole(new), 5);
    }
    let rational = if new.weights.is_empty() { 0.0 } else { 1.0 };
    if tolerance > 1e-6 {
        let inside = if apart_curves(&old, &new) <= tolerance { 1.0 } else { 0.0 };
        return Ok(Ours::numbers(&[("inside", inside), ("rational", rational)]));
    }
    let mut ours = told(&whole(new.clone()), 5)?;
    ours.values.push(("rational".into(), [rational].to_vec()));
    ours.values.extend((0..5).map(|i| (format!("at{i}"), list(new.point(part(new.domain(), i as f64 / 4.0))))));
    Ok(ours)
}

fn ours_surface(case: &Case) -> Result<Ours> {
    let old = surface(case);
    let tolerance = case.number("tol");
    let new = old.simpler(tolerance)?;
    if tolerance > 1e-6 {
        let inside = if apart_surfaces(&old, &new) <= tolerance { 1.0 } else { 0.0 };
        return Ok(Ours::numbers(&[("inside", inside)]));
    }
    let (size, centre) = area(&new);
    let mut values = vec![("area".into(), [size].to_vec()), ("centre".into(), list(centre))];
    for i in 0..4 {
        for j in 0..4 {
            let at = new.point(part(new.domain_u(), i as f64 / 3.0), part(new.domain_v(), j as f64 / 3.0));
            values.push((format!("s{i}{j}"), list(at)));
        }
    }
    Ok(Ours { values, ..Ours::default() })
}

#[test]
fn curves_simpler() {
    judged::compare("curves_simpler", |case| match case.word("what") {
        "surface" => ours_surface(case),
        _ => ours_curve(case),
    });
}

/// How many points are left: fewer than were given, not more than about twice as many as OpenCascade's approximation
/// has (`their_poles`, in the file), and where the input was made from a smaller spline, as few as that one. The
/// distance bound of `most_apart` holds against places that are measured here.
#[test]
fn number_of_points() {
    let mut wrong = Vec::new();
    for case in judged::cases("curves_simpler").into_iter().filter(|case| case.kind != "refused") {
        let tolerance = case.number("tol");
        let (given, ours, weighted) = if case.word("what") == "surface" {
            let old = surface(&case);
            let new = old.simpler(tolerance).unwrap();
            (old.points.len(), new.points.len(), !new.weights.is_empty())
        } else {
            let old = curve(&case);
            let new = old.simpler(tolerance).unwrap();
            let (bound, far) = (old.most_apart(&new).unwrap(), apart_curves(&old, &new));
            println!("case {}: bound {bound:.3e}, measured {far:.3e}", case.name);
            // The measured places themselves are rounded: a few units of the last place of their coordinates
            let size = old.points.iter().map(|p| p.length()).fold(1.0, f64::max);
            if !(far <= bound + 1e-9 + 16.0 * f64::EPSILON * size && bound <= tolerance) {
                wrong.push(format!("{}: the bound {bound:e} and the distance {far:e}", case.name));
            }
            (old.points.len(), new.points.len(), !new.weights.is_empty())
        };
        let theirs = case.number("their_poles") as usize;
        println!("case {}: {given} points given, ours {ours}, OpenCascade {theirs}", case.name);
        if ours >= given || ours > 2 * theirs {
            wrong.push(format!("{}: {ours} points of {given}, OpenCascade has {theirs}", case.name));
        }
        if weighted && weights(&case).is_empty() {
            wrong.push(format!("{}: weights out of nothing", case.name));
        }
    }
    // What was made from a smaller spline comes back with its number of points. `simpler` keeps the own degree or
    // makes a cubic, so the arc of degree 2 comes back as a cubic of 4 points and the cylinder as 4 by 3.
    let fewest = [
        ("knots_come_out", 6),
        ("raised_degree", 6),
        ("raised_and_cut", 6),
        ("far_away", 6),
        ("tiny", 6),
        ("many_on_a_line", 2),
        ("corner_stays", 3),
        ("rational_arc", 4),
        ("bumps_refined", 25),
        ("flat_many_points", 4),
        ("cylinder_quarter", 12),
        ("ball_eighth", 9),
    ];
    for case in judged::cases("curves_simpler") {
        let Some(&(_, least)) = fewest.iter().find(|f| f.0 == case.name) else { continue };
        let tolerance = case.number("tol");
        let ours = if case.word("what") == "surface" {
            surface(&case).simpler(tolerance).unwrap().points.len()
        } else {
            curve(&case).simpler(tolerance).unwrap().points.len()
        };
        if ours != least {
            wrong.push(format!("{}: {ours} points where {least} are enough", case.name));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
}

/// What OpenCascade accepts and we refuse, so no case can show it: no tolerance, a negative one or no number.
#[test]
fn what_is_refused() {
    let line =
        Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0], points: vec![Vec3::ZERO, Vec3::X], weights: Vec::new() };
    let sheet = SplineSurface::extruded(&line, Vec3::Y);
    for tolerance in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(line.simpler(tolerance).is_err(), "{tolerance}");
        assert!(sheet.simpler(tolerance).is_err(), "{tolerance}");
    }
}
