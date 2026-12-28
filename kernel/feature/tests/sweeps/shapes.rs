// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Paths and outlines from numbers, as `kernel/cases/judges/ops/sweeps/parts.py` writes them.
#![allow(dead_code)]

use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

pub fn vector(n: &[f64]) -> Vec3 {
    Vec3::new(n[0], n[1], n[2])
}

pub fn place(n: &[f64]) -> Frame {
    Frame::new(vector(n), vector(&n[3..]), vector(&n[6..])).expect("a place")
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// The arc from a through m to b.
pub fn arc(a: Vec3, m: Vec3, b: Vec3) -> Segment {
    let (u, v) = (m - a, b - a);
    let w = u.cross(v);
    let middle = a + (w.cross(u) * v.dot(v) + v.cross(w) * u.dot(u)) / (2.0 * w.dot(w));
    let frame = Frame::new(middle, w, a - middle).expect("three points");
    let end = (b - middle).dot(frame.y).atan2((b - middle).dot(frame.x)).rem_euclid(TAU);
    Segment { curve: Curve::Circle { frame, radius: (a - middle).length() }, start: 0.0, end }
}

/// The curve of degree 3 with these control points.
pub fn curve(points: Vec<Vec3>) -> Segment {
    spline(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points)
}

fn spline(degree: usize, knots: Vec<f64>, points: Vec<Vec3>) -> Segment {
    let end = knots[knots.len() - 1];
    Segment { curve: Curve::Spline(Arc::new(Spline { degree, knots, points, weights: vec![] })), start: 0.0, end }
}

/// A screw around z, by so many pieces of degree 3 that nobody can tell it from the exact one.
pub fn screw(radius: f64, pitch: f64, turns: f64) -> Segment {
    let count = (turns * 48.0).ceil() as usize;
    let step = TAU * turns / count as f64;
    let mut knots = vec![0.0];
    let mut points = Vec::new();
    for i in 0..=count {
        let t = step * i as f64;
        let (p, d) = (
            Vec3::new(radius * t.cos(), radius * t.sin(), pitch * t / TAU),
            Vec3::new(-radius * t.sin(), radius * t.cos(), pitch / TAU) * (step / 3.0),
        );
        knots.extend([t; 3]);
        if i > 0 {
            points.push(p - d);
        }
        points.push(p);
        if i < count {
            points.push(p + d);
        }
    }
    knots.push(step * count as f64);
    spline(3, knots, points)
}

pub fn path(rows: &[Vec<f64>]) -> Vec<Segment> {
    let one = |row: &Vec<f64>| {
        let p: Vec<Vec3> = row[1..].chunks_exact(3).map(vector).collect();
        match row[0] as usize {
            1 => line(p[0], p[1]),
            2 => arc(p[0], p[1], p[2]),
            3 => curve(p),
            _ => screw(row[1], row[2], row[3]),
        }
    };
    rows.iter().map(one).collect()
}

/// An outline in its plane, open for 3 and 4. A hole runs the other way round.
pub fn ring(row: &[f64], hole: bool) -> Border {
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let round = |x: f64, y: f64, radius: f64, start: f64, end: f64| {
        let frame = Frame { origin: v(x, y), ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius }, start, end }
    };
    let pieces = match row[0] as usize {
        0 => {
            let p: Vec<Vec3> = row[1..].chunks_exact(2).map(|p| v(p[0], p[1])).collect();
            (0..p.len()).map(|i| line(p[i], p[(i + 1) % p.len()])).collect()
        }
        3 => {
            let p: Vec<Vec3> = row[1..].chunks_exact(2).map(|p| v(p[0], p[1])).collect();
            p.windows(2).map(|pair| line(pair[0], pair[1])).collect()
        }
        4 => vec![round(0.0, 0.0, row[1], row[2].to_radians(), row[3].to_radians())],
        1 => vec![round(row[2], row[3], row[1], 0.0, TAU)],
        _ => {
            let (a, b, r) = (row[1] / 2.0, row[2] / 2.0, row[3]);
            let (c, d) = (a - r, b - r);
            let mut all = Vec::new();
            let sides = [(v(-c, -b), v(c, -b)), (v(a, -d), v(a, d)), (v(c, b), v(-c, b)), (v(-a, d), v(-a, -d))];
            for (i, (x, y)) in [(c, -d), (c, d), (-c, d), (-c, -d)].into_iter().enumerate() {
                let from = (i as f64 - 1.0) * FRAC_PI_2;
                all.extend([line(sides[i].0, sides[i].1), round(x, y, r, from, from + FRAC_PI_2)]);
            }
            all
        }
    };
    let pieces: Vec<Segment> = if hole { pieces.iter().rev().map(Segment::reversed).collect() } else { pieces };
    pieces.into_iter().enumerate().map(|(i, s)| (i as u32, s)).collect()
}

/// A plane with this normal, or a cylinder, a ball or a ring around z.
pub fn surface(row: &[f64]) -> Surface {
    let frame = Frame::WORLD;
    match row[0] as usize {
        0 => {
            let x = if row[1].abs() < 0.5 { Vec3::X } else { Vec3::Y };
            Surface::Plane { frame: Frame::new(Vec3::ZERO, vector(&row[1..]), x).expect("a normal") }
        }
        1 => Surface::Cylinder { frame, radius: row[1] },
        2 => Surface::Sphere { frame, radius: row[1] },
        _ => Surface::Torus { frame, major: row[1], minor: row[2] },
    }
}
