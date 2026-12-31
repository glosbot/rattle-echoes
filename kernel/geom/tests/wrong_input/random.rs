// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values, from fixed random numbers: whatever comes back as an answer is sound.

use crate::kit::*;
use geom::crossing::{Area, Borders, curve_and_curve, surfaces};
use geom::curve_tools::Extend;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;

/// A small generator of its own (xorshift), so that the numbers are the same everywhere.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }

    /// Mostly an ordinary number, sometimes a wrong one.
    fn number(&mut self) -> f64 {
        if self.below(12) == 0 { NUMBERS[self.below(8)] } else { (self.below(2001) as f64 - 1000.0) / 100.0 }
    }

    fn point(&mut self) -> Vec3 {
        v(self.number(), self.number(), self.number())
    }

    fn segment(&mut self) -> Segment {
        match self.below(3) {
            0 => {
                let (from, to) = (self.point(), self.point());
                line(from, to)
            }
            1 => circle(self.number(), self.number(), self.number()),
            _ => {
                let count = 2 + self.below(5);
                let points: Vec<Vec3> = (0..count).map(|_| self.point()).collect();
                let degree = 1 + self.below(count.min(4) as u64 - 1);
                of_spline(spline(&points, degree))
            }
        }
    }
}

#[test]
fn mixtures_of_numbers() {
    let mut dice = Dice(0x2545_F491_4F6C_DD1D);
    let (mut fine, mut refused) = (0, 0);
    let mut count = |answer: Option<String>| match answer {
        None => fine += 1,
        Some(text) => {
            assert!(!text.is_empty());
            refused += 1;
        }
    };
    for _ in 0..300 {
        let segment = dice.segment();
        let (a, b) = (dice.number(), dice.number());
        count(error(segment.cut(a, b)));
        count(error(segment.split(&[a, b])));
        count(error(segment.extension(a > 0.0, b, [Extend::Straight, Extend::Round, Extend::Natural][dice.below(3)])));
        count(error(segment.at_length(a)));
        count(error(segment.evenly(dice.below(20))));
        count(error(segment.offset(Vec3::Z, a * 0.1, 0.001)));
        count(error(segment.special_places()));
        let points: Vec<Vec3> = (0..dice.below(7)).map(|_| dice.point()).collect();
        count(error(Spline::through(&points, None, None)));
        count(error(Curve::circle_through([dice.point(), dice.point(), dice.point()])));
        count(error(Segment::arc_from(dice.point(), dice.point(), dice.point())));
    }
    for _ in 0..40 {
        let (one, two) = (dice.segment(), dice.segment());
        count(error(curve_and_curve(&one, &two)));
        let frame = Frame::around(dice.point(), dice.point()).unwrap_or(Frame::WORLD);
        let ball = Surface::Sphere { frame, radius: dice.number() };
        let window = Borders::Window([dice.number(), dice.number(), -5.0, 5.0]);
        let plane = Area { surface: Surface::Plane { frame: Frame::WORLD }, borders: window };
        count(error(surfaces(&Area::whole(ball), &plane, 1e-6)));
    }
    // Both kinds of answer happen often, or the mixture tests nothing
    assert!(fine > 300 && refused > 300, "{fine} answers, {refused} refused");
}
