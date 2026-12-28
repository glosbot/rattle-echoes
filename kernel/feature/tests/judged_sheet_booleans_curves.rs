// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves divided by solids, surface bodies and each other, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::partition::{CurvePart, divide_curves};
use body::{Body, Shapes};
use feature::{Axis, End, cone, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours};
use num::{Result, Vec3};
use sheet_booleans::{arc, block, pin, sheet, vec, wall};
use std::sync::Arc;

/// A circle or an ellipse stands on its axis and starts towards `along`.
fn place(centre: &[f64], axis: &[f64], along: &[f64]) -> Frame {
    let (z, x) = (vec(axis).unit().expect("an axis"), vec(along).unit().expect("a direction"));
    Frame { origin: vec(centre), x, y: z.cross(x), z }
}

fn curve(kind: &str, v: &[f64]) -> Segment {
    match kind {
        "line" => {
            let (a, way) = (vec(v), vec(&v[3..]) - vec(v));
            let length = way.length();
            // A line without a length has no direction; the kernel has to refuse it
            let direction = way.unit().unwrap_or(Vec3::X);
            Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: length }
        }
        "arc" => Segment {
            curve: Curve::Circle { frame: place(v, &v[6..9], &v[9..12]), radius: v[3] },
            start: v[4].to_radians(),
            end: v[5].to_radians(),
        },
        "ellipse" => Segment {
            curve: Curve::Ellipse { frame: place(v, &v[7..10], &v[10..13]), major: v[3], minor: v[4] },
            start: v[5].to_radians(),
            end: v[6].to_radians(),
        },
        "spline" => {
            let points: Vec<Vec3> = v.chunks(3).map(vec).collect();
            let spans = points.len() - 3;
            let inner = (1..spans).map(|i| i as f64);
            let knots = [0.0; 4].into_iter().chain(inner).chain([spans as f64; 4]).collect();
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: spans as f64 }
        }
        other => panic!("no curve {other}"),
    }
}

fn body(shapes: &mut Shapes, kind: &str, v: &[f64]) -> Result<Body> {
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    Ok(match kind {
        "block" => block(shapes, &v[..3], &v[3..])?,
        "ball" => sphere(shapes, vec(&v[1..]), v[0])?,
        "pin" => pin(shapes, v[0], v[1], &v[2..5], vec(&v[5..]))?,
        "cone" => {
            let (at, way) = (vec(&v[3..]), vec(&v[6..]).unit().expect("a direction"));
            cone(shapes, end(at, v[0]), end(at + way * v[2], v[1]))?
        }
        "torus" => torus(shapes, &Axis { origin: vec(&v[2..]), direction: Vec3::Z }, v[0], v[1])?,
        "sheet" => {
            let (one, two) = (vec(&v[3..]), vec(&v[6..]));
            let (x, y) = (one.unit().expect("a side"), two.unit().expect("a side"));
            let frame = Frame { origin: vec(v), x, y, z: x.cross(y) };
            sheet(shapes, frame, [0.0, 0.0], [one.length(), two.length()])
        }
        "tube" => wall(shapes, Frame::WORLD, arc(v[0], v[1], v[2], 0.0, 360.0), v[3], v[4])?,
        other => panic!("no body {other}"),
    })
}

/// The length of a piece and its centre, by Gauss' rule with three points on many short stretches.
fn size(piece: &Segment) -> (f64, Vec3) {
    const STEPS: usize = 1200;
    let step = (piece.end - piece.start) / STEPS as f64;
    let (mut length, mut moment) = (0.0, Vec3::ZERO);
    let far = (0.6f64).sqrt() / 2.0;
    for i in 0..STEPS {
        for (at, weight) in [(0.5 - far, 5.0 / 18.0), (0.5, 8.0 / 18.0), (0.5 + far, 5.0 / 18.0)] {
            let [p, way, _] = piece.curve.derivatives(piece.start + (i as f64 + at) * step);
            let part = way.length() * step.abs() * weight;
            length += part;
            moment = moment + p * part;
        }
    }
    (length, moment / length)
}

/// The numbers of the file: see `ops/sheet-booleans-curves.py`.
fn table(found: &[CurvePart], curves: usize, bodies: usize, base: Vec3) -> Ours {
    let mut values = vec![("pieces".to_string(), found.len() as f64)];
    let (mut inside, mut on, mut out) = (vec![0.0; bodies], vec![0.0; bodies], vec![0.0; bodies]);
    for i in 0..curves {
        let mut own: Vec<(Vec3, f64, &CurvePart)> = found
            .iter()
            .filter(|part| part.of == i as u32)
            .map(|part| {
                let (length, centre) = size(&part.curve);
                (centre - base, length, part)
            })
            .collect();
        let key = |c: Vec3| [c.x, c.y, c.z].map(|x| (x * 1e5).round() as i64);
        own.sort_by_key(|piece| key(piece.0));
        values.push((format!("pieces{i}"), own.len() as f64));
        for (k, &(centre, length, part)) in own.iter().enumerate() {
            let bits = |of: &[u32]| of.iter().map(|&j| f64::from(1u32 << j)).sum::<f64>();
            let named = [
                ("len", length),
                ("x", centre.x),
                ("y", centre.y),
                ("z", centre.z),
                ("in", bits(&part.inside)),
                ("on", bits(&part.on)),
            ];
            values.extend(named.map(|(name, value)| (format!("{name}{i}_{k}"), value)));
            for j in 0..bodies {
                let (is_in, is_on) = (part.inside.contains(&(j as u32)), part.on.contains(&(j as u32)));
                inside[j] += if is_in { length } else { 0.0 };
                on[j] += if is_on { length } else { 0.0 };
                out[j] += if is_in || is_on { 0.0 } else { length };
            }
        }
    }
    for j in 0..bodies {
        values.push((format!("in_length{j}"), inside[j]));
        values.push((format!("on_length{j}"), on[j]));
        values.push((format!("out_length{j}"), out[j]));
    }
    values.push(("in_total".into(), inside.iter().sum()));
    Ours { values: values.into_iter().map(|(name, x)| (name, vec![x])).collect(), ..Ours::default() }
}

fn divided(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let (curves, count) = (case.number("curves") as usize, case.number("n") as usize);
    let segments: Vec<Segment> =
        (0..curves).map(|i| curve(case.word(&format!("c{i}")), &case.list(&format!("p{i}")))).collect();
    let mut bodies = Vec::new();
    for i in 0..count {
        bodies.push(body(&mut shapes, case.word(&format!("k{i}")), &case.list(&format!("b{i}")))?);
    }
    let found = divide_curves(&shapes, &segments, &bodies.iter().collect::<Vec<_>>())?;
    let base = match case.name.as_str() {
        "curves_far_away" => vec(&case.list("base")),
        _ => Vec3::ZERO,
    };
    Ok(table(&found, curves, count, base))
}

#[test]
fn curves() {
    judged::compare("sheet-booleans-curves", divided);
}
