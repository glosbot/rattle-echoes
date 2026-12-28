// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The shapes of `cases/judges/ops/curves_near.py`, built with our kernel, and what the judges are told about them.

#![allow(dead_code)]

use crate::judged::{Case, Ours};
use geom::curve_tools::{Near, Shape, near};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// A curve or a surface with its window.
pub enum Built {
    Curve(Segment),
    Surface(Surface, [f64; 4]),
}

impl Built {
    pub fn shape(&self) -> Shape<'_> {
        match self {
            Built::Curve(segment) => Shape::Curve(segment),
            Built::Surface(surface, window) => Shape::Surface(surface, *window),
        }
    }

    /// The point at the parameters of a place.
    pub fn point(&self, at: [f64; 2]) -> Vec3 {
        match self {
            Built::Curve(segment) => segment.curve.point(at[0]),
            Built::Surface(surface, _) => surface.point(at[0], at[1]),
        }
    }
}

fn vec(d: &[f64]) -> Vec3 {
    Vec3::new(d[0], d[1], d[2])
}

/// Uniform knots over 0 to 1, clamped.
fn knots(degree: usize, count: usize) -> Vec<f64> {
    let spans = count - degree;
    (0..count + degree + 1).map(|i| (i.saturating_sub(degree).min(spans)) as f64 / spans as f64).collect()
}

fn poles(d: &[f64]) -> Vec<Vec3> {
    d.chunks(3).map(vec).collect()
}

/// The shape that the parameters `NAME_kind` and `NAME` of a case give.
pub fn built(case: &Case, name: &str) -> Result<Built> {
    let kind = case.word(&format!("{name}_kind"));
    let d = case.list(name);
    let whole = |curve, start, end| Ok(Built::Curve(Segment { curve, start, end }));
    match kind {
        "line" => {
            let (from, to) = (vec(&d), vec(&d[3..]));
            let Some(direction) = (to - from).unit() else {
                // A line without length has no direction: the kernel has to refuse the piece.
                return whole(Curve::Line { origin: from, direction: Vec3::X }, 0.0, 0.0);
            };
            whole(Curve::Line { origin: from, direction }, 0.0, (to - from).length())
        }
        "spline" => {
            let (degree, count) = (d[0] as usize, d[1] as usize);
            let points = poles(&d[2..]);
            let spline = Spline { degree, knots: knots(degree, count), points, weights: Vec::new() };
            whole(Curve::Spline(Arc::new(spline)), 0.0, 1.0)
        }
        "patch" => {
            let (du, dv, nu, nv) = (d[0] as usize, d[1] as usize, d[2] as usize, d[3] as usize);
            let surface = SplineSurface {
                degree_u: du,
                degree_v: dv,
                knots_u: knots(du, nu),
                knots_v: knots(dv, nv),
                points: poles(&d[4..]),
                weights: Vec::new(),
            };
            Ok(Built::Surface(Surface::Spline(Arc::new(surface)), [0.0, 1.0, 0.0, 1.0]))
        }
        _ => {
            let frame = Frame::new(vec(&d), vec(&d[3..]), vec(&d[6..])).ok_or_else(|| Error::refused("no frame"))?;
            let rest = &d[9..];
            let face = |surface, window| Ok(Built::Surface(surface, window));
            match kind {
                "circle" => whole(Curve::Circle { frame, radius: rest[0] }, rest[1].to_radians(), rest[2].to_radians()),
                "ellipse" => {
                    let curve = Curve::Ellipse { frame, major: rest[0], minor: rest[1] };
                    whole(curve, rest[2].to_radians(), rest[3].to_radians())
                }
                "plane" => face(Surface::Plane { frame }, [rest[0], rest[1], rest[2], rest[3]]),
                "sphere" => face(Surface::Sphere { frame, radius: rest[0] }, [0.0, TAU, -FRAC_PI_2, FRAC_PI_2]),
                "cylinder" => face(Surface::Cylinder { frame, radius: rest[0] }, [0.0, TAU, rest[1], rest[2]]),
                "cone" => {
                    let surface = Surface::Cone { frame, radius: rest[0], half_angle: rest[1].to_radians() };
                    face(surface, [0.0, TAU, rest[2], rest[3]])
                }
                "torus" => face(Surface::Torus { frame, major: rest[0], minor: rest[1] }, [0.0, TAU, 0.0, TAU]),
                other => panic!("no shape {other}"),
            }
        }
    }
}

/// The distances of the places that the judges list: those where the way is square to both shapes. Of surfaces that
/// cross, places on the line of crossing that are among the spots, as where it meets a seam, are no single places.
fn square(found: &Near, crossing: bool) -> Vec<f64> {
    let square = found.spots.iter().filter(|spot| spot.square && !(crossing && spot.distance <= 1e-6));
    square.map(|spot| spot.distance).collect()
}

/// `n` square places with their distances `d0`, `d1`, ..., the smallest distance `min` with its points, and the
/// distance `level` where the shapes run side by side.
pub fn told(found: &Near, crossing: bool) -> Result<Ours> {
    let mut values = Vec::new();
    let distances = square(found, crossing);
    values.push(("n".to_string(), vec![distances.len() as f64]));
    values.extend(distances.iter().enumerate().map(|(i, &d)| (format!("d{i}"), vec![d])));
    let nearest = found.nearest().ok_or_else(|| Error::refused("nothing is found"))?;
    values.push(("min".to_string(), vec![nearest.distance]));
    let [a, b] = nearest.points;
    for (name, x) in ["ax", "ay", "az", "bx", "by", "bz"].into_iter().zip([a.x, a.y, a.z, b.x, b.y, b.z]) {
        values.push((name.to_string(), vec![x]));
    }
    if let Some(spot) = found.level.first() {
        values.push(("level".to_string(), vec![spot.distance]));
    }
    Ok(Ours { values, ..Ours::default() })
}

/// What holds for every result: the points lie on the shapes, at their distance, and the nearest come first.
pub fn check(found: &Near, a: &Built, b: &Built) {
    for spot in found.spots.iter().chain(&found.level) {
        let [p, q] = spot.points;
        let slack = 1e-9 * (1.0 + p.length() + q.length());
        assert!((a.point(spot.at[0]) - p).length() <= slack, "{p:?} is not at {:?}", spot.at[0]);
        assert!((b.point(spot.at[1]) - q).length() <= slack, "{q:?} is not at {:?}", spot.at[1]);
        assert!(((p - q).length() - spot.distance).abs() <= slack, "the distance of {spot:?}");
    }
    assert!(found.spots.windows(2).all(|pair| pair[0].distance <= pair[1].distance));
}

/// Builds both shapes of a case and finds their nearest places.
pub fn ours(case: &Case) -> Result<Ours> {
    let (a, b) = (built(case, "a")?, built(case, "b")?);
    let found = near(a.shape(), b.shape())?;
    check(&found, &a, &b);
    let surfaces = matches!((&a, &b), (Built::Surface(..), Built::Surface(..)));
    told(&found, surfaces && case.number("crossing") > 0.0)
}
