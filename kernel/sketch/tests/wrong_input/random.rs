// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values, thrown at the functions with fixed random numbers. Whatever comes back as an
//! answer is sound: every number is one, and areas have a size.

use crate::{add, square, v};
use num::{Matrix, Vec3};
use sketch::edit::{Row, break_up, copy, extend_to, join, pattern_rows, split, trim, turning};
use sketch::shapes::{arc, circle, ellipse, line, slot};
use sketch::solver::Entity;
use sketch::{Corners, CurveKind, Drawing, Ends, areas, offset, outline_around, round_corner};

/// Its own small generator, so that every run draws the same.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u32 {
        (self.next() % n) as u32
    }

    /// Mostly an ordinary number, now and then one that is wrong.
    fn number(&mut self) -> f64 {
        const ODD: [f64; 8] = [0.0, f64::NAN, f64::INFINITY, -1.0, 1e300, 1e-300, 1e9, 1e-5];
        match self.below(8) {
            0 => ODD[self.below(8) as usize],
            _ => (self.next() % 2000) as f64 / 100.0 - 10.0,
        }
    }

    fn place(&mut self) -> Vec3 {
        v(self.number(), self.number(), 0.0)
    }
}

/// Every place that a curve hangs on is one, and so is every area.
fn sound(drawing: &Drawing, after: u32) {
    for point in &drawing.points {
        assert!(point.x.is_finite() && point.y.is_finite() && point.z.is_finite(), "after step {after}: {point:?}");
    }
    // A curve that nobody can use must say so; it must not make areas without a size.
    for area in areas(drawing).unwrap_or_default() {
        assert!(area.size.is_finite() && area.size > 0.0, "after step {after}: an area of {}", area.size);
        assert!(area.centre.x.is_finite() && area.centre.y.is_finite());
    }
}

#[test]
fn thrown() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..40 {
        let mut drawing = square();
        for step in 0..12 {
            let (a, b, c) = (random.place(), random.place(), random.place());
            let (x, y) = (random.number(), random.number());
            let curve = random.below(drawing.curves.len() as u64 + 2);
            let other = random.below(drawing.curves.len() as u64 + 2);
            let entity = [Entity::Curve(curve as usize)];
            let _ = match random.below(14) {
                0 => line(&mut drawing, a, b).map(drop),
                1 => circle(&mut drawing, a, x).map(drop),
                2 => arc(&mut drawing, a, b, c).map(drop),
                3 => ellipse(&mut drawing, a, b, x).map(drop),
                4 => slot(&mut drawing, a, b, x).map(drop),
                5 => trim(&mut drawing, curve, a).map(drop),
                6 => split(&mut drawing, curve, a).map(drop),
                7 => break_up(&mut drawing, curve).map(drop),
                8 => extend_to(&mut drawing, curve, a).map(drop),
                9 => join(&mut drawing, curve, other).map(drop),
                10 => round_corner(&mut drawing, (curve, a), (other, b), x).map(drop),
                11 => offset(&mut drawing, &[curve], a, x).map(drop),
                12 => copy(&mut drawing, &entity, &turning(a, x)).map(drop),
                _ => outline_around(&mut drawing, &[curve], a, [x, y], Corners::Round, Ends::Round).map(drop),
            };
            sound(&drawing, round * 12 + step);
            // Enough to look through.
            if drawing.curves.len() > 40 {
                break;
            }
        }
        let row = Row { direction: random.place(), count: random.below(6), spacing: random.number(), symmetric: false };
        let _ = pattern_rows(&mut drawing, &[Entity::Curve(0)], &row, None, &[]);
        let _ = drawing.shift(&[Entity::Curve(0)], &Matrix { origin: random.place(), ..Matrix::IDENTITY });
        sound(&drawing, round);
        // A curve written into the drawing by hand, with whatever numbers: it must say what is wrong, or be sound.
        let degree = random.below(30) as usize;
        let points = (0..5).map(|_| drawing.point(random.place())).collect();
        let last = add(&mut drawing, CurveKind::Control { points, degree, closed: random.below(2) == 0 });
        if let Ok(curve) = drawing.segment(last) {
            assert!(curve.start_point().x.is_finite() && curve.end_point().y.is_finite(), "round {round}");
        }
    }
}
