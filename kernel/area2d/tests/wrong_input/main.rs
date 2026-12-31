// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wrong input of the flat areas that `echoes_kernel` hands on: an error that says what is wrong, never a panic, a call
//! without end or a wrong answer. A table, and then mixtures with fixed random numbers.

use area2d::{area_of, common, cut, enclosed, join, together, triangulate};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec2, Vec3};
use std::sync::Arc;

type Border = Vec<(u32, Segment)>;

const BAD: [f64; 6] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e12];

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    let direction = way.unit().unwrap_or(Vec3::X);
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: way.length() }
}

fn square(size: f64) -> Border {
    let p = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)].map(|(x, y)| Vec3::new(x, y, 0.0));
    (0..4).map(|i| (i as u32, line(p[i], p[(i + 1) % 4]))).collect()
}

fn one(curve: Curve, end: f64) -> Border {
    vec![(0, Segment { curve, start: 0.0, end })]
}

/// Borders that are none, whatever the number is.
fn wrong(bad: f64) -> Vec<(&'static str, Border)> {
    let frame = Frame { origin: Vec3::new(5.0, 5.0, 0.0), ..Frame::WORLD };
    let mut end = square(10.0);
    end[1].1.end = bad;
    let mut corner = square(10.0);
    corner[1].1 = line(Vec3::new(10.0, 0.0, 0.0), Vec3::new(bad, 10.0, 0.0));
    let spline = Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, Vec3::new(bad, 1.0, 0.0)],
        weights: vec![],
    };
    vec![
        ("end", end),
        ("corner", corner),
        ("radius", one(Curve::Circle { frame, radius: bad }, std::f64::consts::TAU)),
        ("turn", one(Curve::Circle { frame, radius: 2.0 }, bad)),
        ("minor axis", one(Curve::Ellipse { frame, major: 5.0, minor: bad }, std::f64::consts::TAU)),
        ("control point", one(Curve::Spline(Arc::new(spline)), 1.0)),
    ]
}

#[track_caller]
fn refused<T>(name: &str, result: Result<T>, word: &str) {
    match result {
        Ok(_) => panic!("{name}: an answer for wrong input"),
        Err(error) => assert!(error.text.contains(word), "{name}: `{}` does not say `{word}`", error.text),
    }
}

#[track_caller]
fn all(name: &str, border: &Border, word: &str) {
    refused(name, enclosed(border), word);
    refused(name, together(border, &[0]), word);
    refused(name, join(std::slice::from_ref(border)), word);
    refused(name, cut(&[square(20.0)], std::slice::from_ref(border)), word);
    refused(name, common(std::slice::from_ref(border), &[square(20.0)]), word);
}

#[test]
fn table() {
    for bad in BAD {
        for (name, border) in wrong(bad) {
            all(name, &border, "");
        }
        let points = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(bad, 10.0)];
        if !bad.is_finite() {
            refused("triangles", triangulate(&points, &[vec![0, 1, 2]]), "number");
        }
    }
    let empty = Spline { degree: 30, knots: vec![], points: vec![], weights: vec![] };
    all("a spline of nothing", &one(Curve::Spline(Arc::new(empty)), 1.0), "degree");
    refused("no curves", join(&[vec![]]), "no curves");
    refused("open", join(&[square(5.0)[..3].to_vec()]), "open");
    refused("no such area", together(&square(5.0), &[7]), "no area 7");
    refused("no such area at all", together(&square(5.0), &[usize::MAX]), "no area");
    refused("no such point", triangulate(&[Vec2::ZERO], &[vec![0, 1, 99]]), "point");
    assert!(enclosed(&[]).unwrap().is_empty());
    assert!(together(&square(5.0), &[]).unwrap().is_empty());
    assert!(triangulate(&[], &[]).unwrap().triangles.is_empty());
    assert!(area_of(&[]) == 0.0);
}

/// Its own small generator, so that every run draws the same.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// Mostly an ordinary number, now and then one that is wrong.
    fn number(&mut self) -> f64 {
        const ODD: [f64; 8] = [0.0, f64::NAN, f64::INFINITY, -1.0, 1e300, 1e-300, 1e9, 1e-5];
        match self.below(10) {
            0 => ODD[self.below(8) as usize],
            _ => self.below(100) as f64 / 10.0,
        }
    }

    fn border(&mut self) -> Border {
        match self.below(3) {
            0 => {
                let count = 3 + self.below(4) as usize;
                let p: Vec<Vec3> = (0..count).map(|_| Vec3::new(self.number(), self.number(), 0.0)).collect();
                (0..count).map(|i| (i as u32, line(p[i], p[(i + 1) % count]))).collect()
            }
            1 => {
                let frame = Frame { origin: Vec3::new(self.number(), self.number(), 0.0), ..Frame::WORLD };
                one(Curve::Circle { frame, radius: self.number() }, std::f64::consts::TAU)
            }
            _ => square(self.number()),
        }
    }
}

#[test]
fn thrown() {
    let mut random = Random(0x1234_5678_9ABC_DEF1);
    for round in 0..300 {
        let (a, b) = (random.border(), random.border());
        let found = match random.below(4) {
            0 => enclosed(&a),
            1 => join(&[a, b]),
            2 => cut(&[a], &[b]),
            _ => common(&[a], &[b]),
        };
        for area in found.unwrap_or_default() {
            assert!(area.size > 0.0 && area.size.is_finite(), "round {round}: an area of {}", area.size);
            assert!(area.centre.x.is_finite() && area.centre.y.is_finite(), "round {round}");
        }
    }
}
