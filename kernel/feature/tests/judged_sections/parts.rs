// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bodies and curves of `cases/judges/ops/sections_parts.py`, built with our kernel, and the same measures.

use crate::judged::{Case, Ours};
use body::{Body, Shapes, Wire, cut, join};
use feature::{Axis, End, Extrude, Revolve, cone, cuboid, extrude, revolve, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

pub fn vector(a: &[f64]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

pub fn bezier(points: Vec<Vec3>) -> Segment {
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    Segment { curve: Curve::Spline(Spline { degree, knots, points, weights: Vec::new() }.into()), start: 0.0, end: 1.0 }
}

/// A closed row of lines, and before them one curve that is there already.
fn closed(first: Option<Segment>, corners: &[Vec3]) -> Border {
    let lines = corners.windows(2).filter(|two| two[0] != two[1]).map(|two| line(two[0], two[1]));
    (0..).zip(first.into_iter().chain(lines)).collect()
}

fn raised(shapes: &mut Shapes, height: f64, at: Vec3, border: Border) -> Result<Body> {
    let place = Frame { origin: at, ..Frame::WORLD };
    extrude(shapes, &Extrude { place, borders: &[border], start: 0.0, end: height, taper: [0.0; 2], solid: true })
}

fn part(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let (kind, a) = (row[0].abs() as u32, &row[1..]);
    let flat = |a: &[f64]| -> Vec<Vec3> { a.chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect() };
    match kind {
        1 => {
            let size = vector(a);
            cuboid(shapes, &Frame { origin: vector(&a[3..]) + size / 2.0, ..Frame::WORLD }, size)
        }
        2 => {
            let (at, up) = (vector(&a[3..]), vector(&a[6..]).unit().expect("an axis"));
            cone(shapes, End { centre: at, radius: a[0] }, End { centre: at + up * a[2], radius: a[1] })
        }
        3 => sphere(shapes, vector(&a[1..]), a[0]),
        4 => torus(shapes, &Axis { origin: vector(&a[2..]), direction: vector(&a[5..]) }, a[0], a[1]),
        5 => {
            let turned = Frame { x: Vec3::Y, y: -Vec3::X, ..Frame::WORLD };
            let frame = if a[0] >= a[1] { Frame::WORLD } else { turned };
            let curve = Curve::Ellipse { frame, major: a[0].max(a[1]), minor: a[0].min(a[1]) };
            raised(shapes, a[2], vector(&a[3..]), vec![(0, Segment { curve, start: 0.0, end: TAU })])
        }
        6 => {
            let mut corners = flat(&a[2..]);
            corners.push(corners[0]);
            raised(shapes, a[0], Vec3::Z * a[1], closed(None, &corners))
        }
        7 => {
            let points = flat(&a[2..]);
            let ends = [points[points.len() - 1], points[0]];
            raised(shapes, a[0], Vec3::Z * a[1], closed(Some(bezier(points)), &ends))
        }
        8 => {
            let points = flat(&a[1..]);
            let (first, last) = (points[0], points[points.len() - 1]);
            let bore = Vec3::X * a[0];
            let corners = [last, bore + Vec3::Y * last.y, bore + Vec3::Y * first.y, first];
            let border = closed(Some(bezier(points)), &corners);
            let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            revolve(shapes, &Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true })
        }
        _ => Err(Error::argument("a part of no known kind")),
    }
}

/// The body of a parameter that is a list of parts.
pub fn made(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let mut whole = part(shapes, &rows[0])?;
    for row in &rows[1..] {
        let next = part(shapes, row)?;
        whole = if row[0] < 0.0 { cut(shapes, &whole, &[&next])? } else { join(shapes, &[&whole, &next])? };
    }
    Ok(whole)
}

pub fn curve(row: &[f64]) -> Segment {
    let a = &row[1..];
    match row[0] as u32 {
        1 => line(vector(a), vector(&a[3..])),
        2 => {
            let frame = Frame::new(vector(&a[1..]), vector(&a[4..]), vector(&a[7..])).expect("a place");
            let (start, end) = (a[10].to_radians(), a[11].to_radians());
            Segment { curve: Curve::Circle { frame, radius: a[0] }, start, end }
        }
        _ => bezier(a.chunks(3).map(vector).collect()),
    }
}

/// The curves of a parameter.
pub fn curves(case: &Case, name: &str) -> Vec<Segment> {
    case.rows(name).iter().map(|row| curve(row)).collect()
}

/// The frame at `origin` that looks along `up`, with x along `along`.
pub fn place(case: &Case) -> Frame {
    let [origin, up, along] = ["origin", "up", "along"].map(|name| vector(&case.three(name)));
    Frame::new(origin, up, along).expect("a place")
}

const ABSCISSAS: [f64; 4] = [0.1834346424956498, 0.525532409916329, 0.7966664774136267, 0.9602898564975363];
const WEIGHTS: [f64; 4] = [0.362683783378362, 0.3137066458778873, 0.2223810344533745, 0.1012285362903763];

/// Length and first moment of a curve: Gauss on many pieces of its speed.
pub fn sizes(segment: &Segment) -> (f64, Vec3) {
    let mut stops = vec![0.0, 1.0];
    if let Curve::Spline(spline) = &segment.curve {
        let share = |knot: &f64| (knot - segment.start) / (segment.end - segment.start);
        stops.extend(spline.knots.iter().map(share).filter(|s| *s > 0.0 && *s < 1.0));
    }
    stops.sort_by(f64::total_cmp);
    stops.dedup();
    let (mut length, mut moment) = (0.0, Vec3::ZERO);
    let parts = if stops.len() > 2 { 4 } else { 64 };
    for two in stops.windows(2) {
        let half = (two[1] - two[0]) / 2.0 / parts as f64;
        for i in 0..parts {
            let middle = two[0] + half * (2 * i + 1) as f64;
            for (x, w) in ABSCISSAS.iter().zip(WEIGHTS).flat_map(|(x, w)| [(*x, w), (-x, w)]) {
                let t = segment.start + (segment.end - segment.start) * (middle + x * half);
                let [p, v, _] = segment.curve.derivatives(t);
                let size = v.length() * (segment.end - segment.start).abs() * w * half;
                (length, moment) = (length + size, moment + p * size);
            }
        }
    }
    (length, moment)
}

/// How far a curve reaches along a direction, exact where it is a line, a circle or an ellipse.
fn reach(segment: &Segment, way: Vec3) -> f64 {
    let at = |t: f64| segment.curve.point(t).dot(way);
    let mut best = at(segment.start).max(at(segment.end));
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    if let Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } = &segment.curve {
        let middle = frame.origin.dot(way);
        let top = (at(FRAC_PI_2) - middle).atan2(at(0.0) - middle);
        let turns = (-3..=3).map(|k| top + f64::from(k) * TAU).filter(|t| (low..=high).contains(t));
        return turns.fold(best, |best, t| best.max(at(t)));
    }
    let count = 2000;
    let part = |i: f64| at(low + (high - low) * i / f64::from(count));
    for i in 1..count {
        let i = f64::from(i);
        let (a, b, c) = (part(i - 1.0), part(i), part(i + 1.0));
        if b >= a && b >= c {
            // The top of the parabola through the three places
            let bend = a - 2.0 * b + c;
            let by = if bend < 0.0 { (a - c) / (2.0 * bend) } else { 0.0 };
            best = best.max(b).max(part(i + by.clamp(-1.0, 1.0)));
        }
    }
    best
}

/// The box around curves: the low corner, then the high one.
pub fn around<'a>(segments: impl Iterator<Item = &'a Segment> + Clone) -> [f64; 6] {
    [-Vec3::X, -Vec3::Y, -Vec3::Z, Vec3::X, Vec3::Y, Vec3::Z].map(|way| {
        let far = segments.clone().map(|segment| reach(segment, way)).fold(f64::NEG_INFINITY, f64::max);
        far * (way.x + way.y + way.z)
    })
}

/// What `sections_parts.measured` measures.
pub fn measured(wires: &[Wire]) -> Ours {
    if wires.is_empty() {
        return Ours::default();
    }
    let segments = || wires.iter().flat_map(|wire| &wire.pieces).map(|piece| &piece.curve);
    let (length, moment) = segments().map(sizes).fold((0.0, Vec3::ZERO), |a, b| (a.0 + b.0, a.1 + b.1));
    let centre = moment / length;
    let mut groups: Vec<Vec<Vec3>> = Vec::new();
    for segment in segments() {
        let mut own = vec![segment.start_point(), segment.end_point()];
        let meets = |group: &Vec<Vec3>| group.iter().any(|&p| own.iter().any(|&q| (p - q).length() <= 1e-4));
        let met: Vec<bool> = groups.iter().map(meets).collect();
        let mut others = Vec::new();
        for (group, met) in groups.into_iter().zip(met) {
            if met { own.extend(group) } else { others.push(group) }
        }
        others.push(own);
        groups = others;
    }
    let values = vec![
        ("length".to_string(), vec![length]),
        ("centre".to_string(), vec![centre.x, centre.y, centre.z]),
        ("box".to_string(), around(segments()).to_vec()),
        ("chains".to_string(), vec![groups.len() as f64]),
    ];
    Ours { values, ..Ours::default() }
}

/// What `sections_parts.sheets` measures.
pub fn sheets(areas: &[area2d::Area]) -> Ours {
    if areas.is_empty() {
        return Ours::default();
    }
    let segments = || areas.iter().flat_map(|area| &area.borders).flatten().map(|(_, segment)| segment);
    let size: f64 = areas.iter().map(|area| area.size).sum();
    let middle = |of: fn(&area2d::Area) -> f64| areas.iter().map(|a| a.size * of(a)).sum::<f64>() / size;
    let [low_x, low_y, _, high_x, high_y, _] = around(segments());
    let holes: usize = areas.iter().map(|area| area.borders.len() - 1).sum();
    let values = vec![
        ("area".to_string(), vec![size]),
        ("border".to_string(), vec![segments().map(|segment| sizes(segment).0).sum()]),
        ("centre".to_string(), vec![middle(|a| a.centre.x), middle(|a| a.centre.y), 0.0]),
        ("box".to_string(), vec![low_x, low_y, 0.0, high_x, high_y, 0.0]),
        ("areas".to_string(), vec![areas.len() as f64]),
        ("holes".to_string(), vec![holes as f64]),
    ];
    Ours { values, ..Ours::default() }
}
