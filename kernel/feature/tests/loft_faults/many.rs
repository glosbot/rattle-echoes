// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Straight lofts between two parallel outlines that dice have drawn, always the same ones.

use crate::shapes::*;
use crate::ways::{busy, content};
use body::{Shapes, measure, section};
use feature::LoftWays;
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + (high - low) * (self.0 >> 12) as f64 / (1u64 << 52) as f64
    }

    /// From `low` on, below `high`.
    fn whole(&mut self, low: usize, high: usize) -> usize {
        (self.between(low as f64, high as f64) as usize).min(high - 1)
    }
}

/// Points around a middle, as evenly as `loose` allows.
fn around(dice: &mut Dice, middle: Vec3, count: usize, size: f64, loose: f64) -> Vec<Vec3> {
    let start = dice.between(0.0, TAU);
    let point = |i: usize| {
        let angle = start + (i as f64 + dice.between(-loose, loose)) / count as f64 * TAU;
        middle + v(angle.cos(), angle.sin()) * (size * (1.0 + dice.between(-loose, loose)))
    };
    (0..count).map(point).collect()
}

fn outline(dice: &mut Dice) -> (String, Border) {
    let middle = v(dice.between(-3.0, 3.0), dice.between(-3.0, 3.0));
    let size = dice.between(6.0, 20.0);
    match dice.whole(0, 5) {
        0 => {
            let start = dice.between(0.0, TAU);
            ("circle".into(), border(vec![arc(middle, size, start, start + TAU)]))
        }
        1 | 2 => {
            let count = dice.whole(3, 9);
            (format!("{count} corners"), polygon(&around(dice, middle, count, size, 0.25)))
        }
        3 => {
            let count = dice.whole(5, 11);
            (format!("spline of {count}"), closed_spline(&around(dice, middle, count, size, 0.12)))
        }
        _ => {
            let (wide, deep) = (size, dice.between(0.5, 1.0) * size);
            let round = dice.between(0.05, 0.9) * deep;
            ("rounded".into(), rounded(middle - v(wide, deep), middle + v(wide, deep), round))
        }
    }
}

/// All points of such a skin move on straight lines, so the area at a height is a parabola, and the ends and the middle
/// give the volume.
#[test]
fn any_two_outlines() {
    let mut crossed = 0;
    for seed in 1..=60 {
        let _busy = busy();
        let mut dice = Dice(seed * 0x9e37_79b9_7f4a_7c15 | 1);
        let ((low, one), (high, two)) = (outline(&mut dice), outline(&mut dice));
        let height = dice.between(3.0, 40.0);
        let name = format!("{seed}: {low} to {high}, {height:.3} high");
        let mut shapes = Shapes::default();
        let sections = [(at(0.0), vec![one.clone()]), (at(height), vec![two.clone()])];
        let ways = LoftWays { ruled: seed % 2 == 0, ..LoftWays::default() };
        let body = match with(&mut shapes, &sections, false, &ways) {
            Ok(body) => body,
            Err(fault) if fault.fault == Fault::Refused && fault.text.contains("crosses itself") => {
                println!("{name}: {fault}");
                crossed += 1;
                continue;
            }
            Err(fault) => panic!("{name}: {fault}"),
        };
        sound(&shapes, &body);
        let area = |border: &Border| content(border.iter().map(|(_, piece)| piece));
        let middle = section(&shapes, &body, &at(height / 2.0)).unwrap_or_else(|fault| panic!("{name}: {fault}"));
        let middle: f64 = middle.iter().flat_map(|part| &part.borders).map(area).sum();
        let exact = height / 6.0 * (area(&one) + 4.0 * middle + area(&two));
        let volume = measure(&shapes, &body).unwrap_or_else(|fault| panic!("{name}: {fault}")).volume;
        // The outlines are followed within 0.00001 mm
        assert!((volume - exact).abs() < 2e-6 * exact, "{name}: {volume} instead of {exact}");
    }
    assert_eq!(crossed, 0);
}
