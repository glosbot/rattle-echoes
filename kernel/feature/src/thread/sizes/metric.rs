// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! ISO metric threads: the profile of ISO 68-1, the sizes of ISO 261 up to M100, the tolerances of ISO 965-1.
//!
//! Where the numbers come from:
//! - Profile: `H = sqrt(3)/2 P`, pitch diameter `d - 0.75 H`, minor diameter of the nut `d - 1.25 H`, design root of
//!   the bolt an arc of radius `H/6` (ISO 68-1 and ISO 965-1).
//! - Deviations of G, g, e and f, `Td` of grade 6, `TD1`, `TD2` and `Td2`: the tables of ISO 965-1, typed from
//!   memory, not from a copy of the standard. The grade 6 values of the coarse sizes M1.6 to M64 that the tests name
//!   agree with published limit tables. The rest is unconfirmed, only kept near the formulae by a test.
//! - For a pitch and diameter that no table holds: the formulae of ISO 965-1, rounded to the R40 series.
//! - `Td` of grades 4 and 8: 0.63 and 1.6 times grade 6, rounded to R40.

use super::super::size::{Family, Limits, Shape, Side, Size, Tip};
use super::Table;
use num::{Error, Result};
use std::f64::consts::FRAC_PI_6;

pub(super) const TABLE: Table = Table { family: Family::Metric, sizes, named, classes, limits };

/// Nominal diameter, coarse pitch (0 where ISO 261 has none) and fine pitches, in millimetres.
type Series = (f64, f64, &'static [f64]);

static SERIES: [Series; 66] = [
    (1.0, 0.25, &[0.2]),
    (1.1, 0.25, &[0.2]),
    (1.2, 0.25, &[0.2]),
    (1.4, 0.3, &[0.2]),
    (1.6, 0.35, &[0.2]),
    (1.8, 0.35, &[0.2]),
    (2.0, 0.4, &[0.25]),
    (2.2, 0.45, &[0.25]),
    (2.5, 0.45, &[0.35]),
    (3.0, 0.5, &[0.35]),
    (3.5, 0.6, &[0.35]),
    (4.0, 0.7, &[0.5]),
    (4.5, 0.75, &[0.5]),
    (5.0, 0.8, &[0.5]),
    (5.5, 0.0, &[0.5]),
    (6.0, 1.0, &[0.75]),
    (7.0, 1.0, &[0.75]),
    (8.0, 1.25, &[1.0, 0.75]),
    (9.0, 1.25, &[1.0, 0.75]),
    (10.0, 1.5, &[1.25, 1.0, 0.75]),
    (11.0, 1.5, &[1.0, 0.75]),
    (12.0, 1.75, &[1.5, 1.25, 1.0]),
    (14.0, 2.0, &[1.5, 1.25, 1.0]),
    (15.0, 0.0, &[1.5, 1.0]),
    (16.0, 2.0, &[1.5, 1.0]),
    (17.0, 0.0, &[1.5, 1.0]),
    (18.0, 2.5, &[2.0, 1.5, 1.0]),
    (20.0, 2.5, &[2.0, 1.5, 1.0]),
    (22.0, 2.5, &[2.0, 1.5, 1.0]),
    (24.0, 3.0, &[2.0, 1.5, 1.0]),
    (25.0, 0.0, &[2.0, 1.5, 1.0]),
    (26.0, 0.0, &[1.5]),
    (27.0, 3.0, &[2.0, 1.5, 1.0]),
    (28.0, 0.0, &[2.0, 1.5, 1.0]),
    (30.0, 3.5, &[3.0, 2.0, 1.5, 1.0]),
    (32.0, 0.0, &[2.0, 1.5]),
    (33.0, 3.5, &[3.0, 2.0, 1.5]),
    (35.0, 0.0, &[1.5]),
    (36.0, 4.0, &[3.0, 2.0, 1.5]),
    (38.0, 0.0, &[1.5]),
    (39.0, 4.0, &[3.0, 2.0, 1.5]),
    (40.0, 0.0, &[3.0, 2.0, 1.5]),
    (42.0, 4.5, &[4.0, 3.0, 2.0, 1.5]),
    (45.0, 4.5, &[4.0, 3.0, 2.0, 1.5]),
    (48.0, 5.0, &[4.0, 3.0, 2.0, 1.5]),
    (50.0, 0.0, &[3.0, 2.0, 1.5]),
    (52.0, 5.0, &[4.0, 3.0, 2.0, 1.5]),
    (55.0, 0.0, &[4.0, 3.0, 2.0, 1.5]),
    (56.0, 5.5, &[4.0, 3.0, 2.0, 1.5]),
    (58.0, 0.0, &[4.0, 3.0, 2.0, 1.5]),
    (60.0, 5.5, &[4.0, 3.0, 2.0, 1.5]),
    (62.0, 0.0, &[4.0, 3.0, 2.0, 1.5]),
    (64.0, 6.0, &[4.0, 3.0, 2.0, 1.5]),
    (65.0, 0.0, &[4.0, 3.0, 2.0, 1.5]),
    (68.0, 6.0, &[4.0, 3.0, 2.0, 1.5]),
    (70.0, 0.0, &[6.0, 4.0, 3.0, 2.0, 1.5]),
    (72.0, 0.0, &[6.0, 4.0, 3.0, 2.0, 1.5]),
    (75.0, 0.0, &[4.0, 3.0, 2.0, 1.5]),
    (76.0, 0.0, &[6.0, 4.0, 3.0, 2.0, 1.5]),
    (78.0, 0.0, &[2.0]),
    (80.0, 0.0, &[6.0, 4.0, 3.0, 2.0, 1.5]),
    (82.0, 0.0, &[2.0]),
    (85.0, 0.0, &[6.0, 4.0, 3.0, 2.0]),
    (90.0, 0.0, &[6.0, 4.0, 3.0, 2.0]),
    (95.0, 0.0, &[6.0, 4.0, 3.0, 2.0]),
    (100.0, 0.0, &[6.0, 4.0, 3.0, 2.0]),
];

fn size(diameter: f64, pitch: f64, starts: u32) -> Size {
    let height = 3f64.sqrt() / 2.0 * pitch;
    let pitch_diameter = diameter - 0.75 * height;
    let outside = Shape {
        major: diameter,
        pitch: pitch_diameter,
        minor: pitch_diameter - 2.0 * (height / 2.0 - height / 6.0),
        at_major: Tip::Flat,
        at_minor: Tip::Full(height / 6.0),
    };
    let inside = Shape { minor: diameter - 1.25 * height, at_minor: Tip::Flat, ..outside };
    let name = if starts == 1 {
        format!("M{diameter}x{pitch}")
    } else {
        format!("M{diameter}xPh{}P{pitch}", pitch * f64::from(starts))
    };
    Size {
        family: Family::Metric,
        standard: "ISO 68-1, ISO 261, ISO 965-1",
        name,
        diameter,
        pitch,
        starts,
        flanks: [FRAC_PI_6, FRAC_PI_6],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(outside),
        inside: Some(inside),
    }
}

fn sizes() -> Vec<Size> {
    let mut all = Vec::new();
    for &(diameter, coarse, fine) in &SERIES {
        if coarse > 0.0 {
            all.push(size(diameter, coarse, 1));
        }
        for &pitch in fine {
            all.push(size(diameter, pitch, 1));
        }
    }
    all
}

/// A number of digits and at most one point; nothing else that `f64` would read.
fn number(text: &str) -> Option<f64> {
    let plain = text.chars().all(|c| c.is_ascii_digit() || c == '.');
    text.parse().ok().filter(|&value: &f64| plain && value > 0.0 && value.is_finite())
}

/// `m10`, `m10x1` or `m10xph3p1.5`, the last with the lead after `ph`.
fn named(name: &str) -> Option<Result<Size>> {
    let rest = name.strip_prefix('m')?;
    if !rest.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    Some(read(rest).ok_or_else(|| Error::refused(format!("{name}: there is no metric thread of this name"))))
}

fn read(rest: &str) -> Option<Size> {
    let Some((diameter, pitch)) = rest.split_once('x') else {
        let diameter = number(rest)?;
        let &(_, coarse, _) = SERIES.iter().find(|series| series.0 == diameter && series.1 > 0.0)?;
        return Some(size(diameter, coarse, 1));
    };
    let diameter = number(diameter)?;
    let (pitch, starts) = match pitch.strip_prefix("ph") {
        None => (number(pitch)?, 1.0),
        Some(both) => {
            let (lead, pitch) = both.split_once('p')?;
            let (lead, pitch) = (number(lead)?, number(pitch)?);
            let starts = (lead / pitch).round();
            // A lead is a whole number of pitches, as far as decimal fractions can say it.
            if starts < 1.0 || starts > f64::from(u16::MAX) || (starts * pitch - lead).abs() > 1e-9 {
                return None;
            }
            (pitch, starts)
        }
    };
    let found = size(diameter, pitch, starts as u32);
    // A thread as coarse as this has no core.
    found.outside.filter(|shape| shape.minor > 0.0).map(|_| found)
}

/// Pitch, then the deviations of g, e and f below the basic size, in micrometres. 0: the standard has none.
static DEVIATIONS: [[f64; 4]; 25] = [
    [0.2, 17.0, 0.0, 0.0],
    [0.25, 18.0, 0.0, 0.0],
    [0.3, 18.0, 0.0, 0.0],
    [0.35, 19.0, 0.0, 34.0],
    [0.4, 19.0, 0.0, 34.0],
    [0.45, 20.0, 0.0, 35.0],
    [0.5, 20.0, 50.0, 36.0],
    [0.6, 21.0, 53.0, 36.0],
    [0.7, 22.0, 56.0, 38.0],
    [0.75, 22.0, 56.0, 38.0],
    [0.8, 24.0, 60.0, 38.0],
    [1.0, 26.0, 60.0, 40.0],
    [1.25, 28.0, 63.0, 42.0],
    [1.5, 32.0, 67.0, 45.0],
    [1.75, 34.0, 71.0, 48.0],
    [2.0, 38.0, 71.0, 52.0],
    [2.5, 42.0, 80.0, 58.0],
    [3.0, 48.0, 85.0, 63.0],
    [3.5, 53.0, 90.0, 70.0],
    [4.0, 60.0, 95.0, 75.0],
    [4.5, 63.0, 100.0, 80.0],
    [5.0, 71.0, 106.0, 85.0],
    [5.5, 75.0, 112.0, 90.0],
    [6.0, 80.0, 118.0, 95.0],
    [8.0, 100.0, 140.0, 118.0],
];

/// The deviation of a position, away from the material, in millimetres.
fn deviation(pitch: f64, position: char) -> f64 {
    let (column, base) = match position {
        'g' | 'G' => (1, 15.0),
        'e' => (2, 50.0),
        'f' => (3, 30.0),
        _ => return 0.0,
    };
    let listed = DEVIATIONS.iter().find(|row| row[0] == pitch).map(|row| row[column]);
    listed.filter(|&value| value > 0.0).unwrap_or_else(|| (base + 11.0 * pitch).round()) / 1000.0
}

/// Pitch and `Td` of grade 6 in micrometres.
static CREST: [[f64; 2]; 25] = [
    [0.2, 56.0],
    [0.25, 67.0],
    [0.3, 75.0],
    [0.35, 85.0],
    [0.4, 95.0],
    [0.45, 100.0],
    [0.5, 106.0],
    [0.6, 125.0],
    [0.7, 140.0],
    [0.75, 140.0],
    [0.8, 150.0],
    [1.0, 180.0],
    [1.25, 212.0],
    [1.5, 236.0],
    [1.75, 265.0],
    [2.0, 280.0],
    [2.5, 335.0],
    [3.0, 375.0],
    [3.5, 425.0],
    [4.0, 475.0],
    [4.5, 500.0],
    [5.0, 530.0],
    [5.5, 560.0],
    [6.0, 600.0],
    [8.0, 710.0],
];

/// Pitch and `TD1` of grades 4 to 8 in micrometres. 0: the standard has none.
static BORE: [(f64, [f64; 5]); 25] = [
    (0.2, [38.0, 0.0, 0.0, 0.0, 0.0]),
    (0.25, [45.0, 56.0, 0.0, 0.0, 0.0]),
    (0.3, [53.0, 67.0, 85.0, 0.0, 0.0]),
    (0.35, [63.0, 80.0, 100.0, 0.0, 0.0]),
    (0.4, [71.0, 90.0, 112.0, 0.0, 0.0]),
    (0.45, [80.0, 100.0, 125.0, 0.0, 0.0]),
    (0.5, [90.0, 112.0, 140.0, 180.0, 0.0]),
    (0.6, [100.0, 125.0, 160.0, 200.0, 0.0]),
    (0.7, [112.0, 140.0, 180.0, 224.0, 0.0]),
    (0.75, [118.0, 150.0, 190.0, 236.0, 0.0]),
    (0.8, [125.0, 160.0, 200.0, 250.0, 315.0]),
    (1.0, [150.0, 190.0, 236.0, 300.0, 375.0]),
    (1.25, [170.0, 212.0, 265.0, 335.0, 425.0]),
    (1.5, [190.0, 236.0, 300.0, 375.0, 475.0]),
    (1.75, [212.0, 265.0, 335.0, 425.0, 530.0]),
    (2.0, [236.0, 300.0, 375.0, 475.0, 600.0]),
    (2.5, [280.0, 355.0, 450.0, 560.0, 710.0]),
    (3.0, [315.0, 400.0, 500.0, 630.0, 800.0]),
    (3.5, [355.0, 450.0, 560.0, 710.0, 900.0]),
    (4.0, [375.0, 475.0, 600.0, 750.0, 950.0]),
    (4.5, [425.0, 530.0, 670.0, 850.0, 1060.0]),
    (5.0, [450.0, 560.0, 710.0, 900.0, 1120.0]),
    (5.5, [475.0, 600.0, 750.0, 950.0, 1180.0]),
    (6.0, [500.0, 630.0, 800.0, 1000.0, 1250.0]),
    (8.0, [630.0, 800.0, 1000.0, 1250.0, 1600.0]),
];

/// The R40 series of preferred numbers, one decade.
static R40: [f64; 41] = [
    100.0, 106.0, 112.0, 118.0, 125.0, 132.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0, 200.0, 212.0, 224.0, 236.0,
    250.0, 265.0, 280.0, 300.0, 315.0, 335.0, 355.0, 375.0, 400.0, 425.0, 450.0, 475.0, 500.0, 530.0, 560.0, 600.0,
    630.0, 670.0, 710.0, 750.0, 800.0, 850.0, 900.0, 950.0, 1000.0,
];

/// The nearest preferred number, for a positive value.
fn preferred(value: f64) -> f64 {
    let decade = 10f64.powf(value.log10().floor() - 2.0);
    let scaled = value / decade;
    let nearest =
        R40.iter().fold(R40[0], |best, &next| if (next - scaled).abs() < (best - scaled).abs() { next } else { best });
    nearest * decade
}

/// The highest grade from 4 to 8 that the standard gives a pitch.
fn highest(pitch: f64) -> u32 {
    match pitch {
        p if p >= 0.8 => 8,
        p if p >= 0.5 => 7,
        p if p >= 0.3 => 6,
        p if p >= 0.25 => 5,
        _ => 4,
    }
}

/// `Td` in micrometres.
fn crest(pitch: f64, grade: u32) -> f64 {
    let listed = CREST.iter().find(|row| row[0] == pitch).map(|row| row[1]);
    let six = listed.unwrap_or_else(|| preferred(180.0 * pitch.cbrt().powi(2) - 3.15 / pitch.sqrt()));
    match grade {
        4 => preferred(0.63 * six),
        8 => preferred(1.6 * six),
        _ => six,
    }
}

/// `TD1` in micrometres. `None` where the standard has no such grade.
fn bore(pitch: f64, grade: u32) -> Option<f64> {
    let column = grade.checked_sub(4)? as usize;
    if let Some((_, row)) = BORE.iter().find(|row| row.0 == pitch) {
        return row.get(column).copied().filter(|&value| value > 0.0);
    }
    let six = if pitch <= 0.8 { 433.0 * pitch - 190.0 * pitch.powf(1.22) } else { 230.0 * pitch.powf(0.7) };
    let factor = [0.63, 0.8, 1.0, 1.25, 1.6].get(column)?;
    (grade <= highest(pitch)).then(|| preferred(factor * six))
}

/// The limits of the ranges of diameters of ISO 965-1, in millimetres. A range includes its upper end.
static RANGES: [f64; 9] = [0.99, 1.4, 2.8, 5.6, 11.2, 22.4, 45.0, 90.0, 180.0];

/// The number of the range that holds a diameter.
fn range(diameter: f64) -> Option<usize> {
    RANGES.windows(2).position(|ends| diameter > ends[0] && diameter <= ends[1])
}

/// The number of the range of diameters, the pitch, then `Td2` and `TD2` of grades 4 to 8 in micrometres. 0: the
/// standard has none.
type Flank = (usize, f64, [f64; 5], [f64; 5]);

static FLANKS: [Flank; 43] = [
    (0, 0.2, [30.0, 38.0, 48.0, 0.0, 0.0], [40.0, 0.0, 0.0, 0.0, 0.0]),
    (0, 0.25, [34.0, 42.0, 53.0, 0.0, 0.0], [45.0, 56.0, 0.0, 0.0, 0.0]),
    (0, 0.3, [36.0, 45.0, 56.0, 0.0, 0.0], [48.0, 60.0, 75.0, 0.0, 0.0]),
    (1, 0.2, [32.0, 40.0, 50.0, 0.0, 0.0], [42.0, 0.0, 0.0, 0.0, 0.0]),
    (1, 0.25, [36.0, 45.0, 56.0, 0.0, 0.0], [48.0, 60.0, 0.0, 0.0, 0.0]),
    (1, 0.35, [40.0, 50.0, 63.0, 80.0, 0.0], [53.0, 67.0, 85.0, 0.0, 0.0]),
    (1, 0.4, [42.0, 53.0, 67.0, 85.0, 0.0], [56.0, 71.0, 90.0, 0.0, 0.0]),
    (1, 0.45, [45.0, 56.0, 71.0, 90.0, 0.0], [60.0, 75.0, 95.0, 0.0, 0.0]),
    (2, 0.35, [42.0, 53.0, 67.0, 85.0, 0.0], [56.0, 71.0, 90.0, 0.0, 0.0]),
    (2, 0.5, [48.0, 60.0, 75.0, 95.0, 0.0], [63.0, 80.0, 100.0, 125.0, 0.0]),
    (2, 0.6, [53.0, 67.0, 85.0, 106.0, 0.0], [71.0, 90.0, 112.0, 140.0, 0.0]),
    (2, 0.7, [56.0, 71.0, 90.0, 112.0, 0.0], [75.0, 95.0, 118.0, 150.0, 0.0]),
    (2, 0.75, [56.0, 71.0, 90.0, 112.0, 0.0], [75.0, 95.0, 118.0, 150.0, 0.0]),
    (2, 0.8, [60.0, 75.0, 95.0, 118.0, 150.0], [80.0, 100.0, 125.0, 160.0, 200.0]),
    (3, 0.75, [63.0, 80.0, 100.0, 125.0, 0.0], [85.0, 106.0, 132.0, 170.0, 0.0]),
    (3, 1.0, [71.0, 90.0, 112.0, 140.0, 180.0], [95.0, 118.0, 150.0, 190.0, 236.0]),
    (3, 1.25, [75.0, 95.0, 118.0, 150.0, 190.0], [100.0, 125.0, 160.0, 200.0, 250.0]),
    (3, 1.5, [85.0, 106.0, 132.0, 170.0, 212.0], [112.0, 140.0, 180.0, 224.0, 280.0]),
    (4, 1.0, [75.0, 95.0, 118.0, 150.0, 190.0], [100.0, 125.0, 160.0, 200.0, 250.0]),
    (4, 1.25, [85.0, 106.0, 132.0, 170.0, 212.0], [112.0, 140.0, 180.0, 224.0, 280.0]),
    (4, 1.5, [90.0, 112.0, 140.0, 180.0, 224.0], [118.0, 150.0, 190.0, 236.0, 300.0]),
    (4, 1.75, [95.0, 118.0, 150.0, 190.0, 236.0], [125.0, 160.0, 200.0, 250.0, 315.0]),
    (4, 2.0, [100.0, 125.0, 160.0, 200.0, 250.0], [132.0, 170.0, 212.0, 265.0, 335.0]),
    (4, 2.5, [106.0, 132.0, 170.0, 212.0, 265.0], [140.0, 180.0, 224.0, 280.0, 355.0]),
    (5, 1.0, [80.0, 100.0, 125.0, 160.0, 200.0], [106.0, 132.0, 170.0, 212.0, 0.0]),
    (5, 1.5, [95.0, 118.0, 150.0, 190.0, 236.0], [125.0, 160.0, 200.0, 250.0, 315.0]),
    (5, 2.0, [106.0, 132.0, 170.0, 212.0, 265.0], [140.0, 180.0, 224.0, 280.0, 355.0]),
    (5, 3.0, [125.0, 160.0, 200.0, 250.0, 315.0], [170.0, 212.0, 265.0, 335.0, 425.0]),
    (5, 3.5, [132.0, 170.0, 212.0, 265.0, 335.0], [180.0, 224.0, 280.0, 355.0, 450.0]),
    (5, 4.0, [140.0, 180.0, 224.0, 280.0, 355.0], [190.0, 236.0, 300.0, 375.0, 475.0]),
    (5, 4.5, [150.0, 190.0, 236.0, 300.0, 375.0], [200.0, 250.0, 315.0, 400.0, 500.0]),
    (6, 1.5, [100.0, 125.0, 160.0, 200.0, 250.0], [132.0, 170.0, 212.0, 265.0, 335.0]),
    (6, 2.0, [112.0, 140.0, 180.0, 224.0, 280.0], [150.0, 190.0, 236.0, 300.0, 375.0]),
    (6, 3.0, [132.0, 170.0, 212.0, 265.0, 335.0], [180.0, 224.0, 280.0, 355.0, 450.0]),
    (6, 4.0, [150.0, 190.0, 236.0, 300.0, 375.0], [200.0, 250.0, 315.0, 400.0, 500.0]),
    (6, 5.0, [160.0, 200.0, 250.0, 315.0, 400.0], [212.0, 265.0, 335.0, 425.0, 530.0]),
    (6, 5.5, [170.0, 212.0, 265.0, 335.0, 425.0], [224.0, 280.0, 355.0, 450.0, 560.0]),
    (6, 6.0, [180.0, 224.0, 280.0, 355.0, 450.0], [236.0, 300.0, 375.0, 475.0, 600.0]),
    (7, 2.0, [118.0, 150.0, 190.0, 236.0, 300.0], [160.0, 200.0, 250.0, 315.0, 400.0]),
    (7, 3.0, [140.0, 180.0, 224.0, 280.0, 355.0], [190.0, 236.0, 300.0, 375.0, 475.0]),
    (7, 4.0, [160.0, 200.0, 250.0, 315.0, 400.0], [212.0, 265.0, 335.0, 425.0, 530.0]),
    (7, 6.0, [190.0, 236.0, 300.0, 375.0, 475.0], [250.0, 315.0, 400.0, 500.0, 630.0]),
    (7, 8.0, [212.0, 265.0, 335.0, 425.0, 530.0], [280.0, 355.0, 450.0, 560.0, 710.0]),
];

/// `Td2` or `TD2` in micrometres. `None` where the standard has no such grade.
fn flank(diameter: f64, pitch: f64, side: Side, grade: u32) -> Option<f64> {
    let range = range(diameter)?;
    let column = grade.checked_sub(4)? as usize;
    let listed = FLANKS.iter().find(|row: &&Flank| row.0 == range && row.1 == pitch);
    if let Some(row) = listed {
        let values = match side {
            Side::Outside => row.2,
            Side::Inside => row.3,
        };
        return values.get(column).copied().filter(|&value| value > 0.0);
    }
    // The geometric mean of the ends of the range.
    let mean = (RANGES[range] * RANGES[range + 1]).sqrt();
    let six = 90.0 * pitch.powf(0.4) * mean.powf(0.1);
    let factors = match side {
        Side::Outside => [0.63, 0.8, 1.0, 1.25, 1.6],
        Side::Inside => [0.85, 1.06, 1.32, 1.7, 2.12],
    };
    let factor = factors.get(column)?;
    (grade <= highest(pitch)).then(|| preferred(factor * six))
}

/// Whether the tables and formulae reach this size.
fn covered(size: &Size) -> bool {
    range(size.diameter).is_some() && (0.2..=8.0).contains(&size.pitch)
}

static OUTSIDE: [&str; 15] =
    ["6g", "4g", "4h", "5g4g", "5h4h", "5g6g", "5h6h", "6e", "6f", "6h", "7g6g", "7h6h", "7e6e", "8g", "8e"];
static OUTSIDE_TO_7: [&str; 13] =
    ["6g", "4g", "4h", "5g4g", "5h4h", "5g6g", "5h6h", "6e", "6f", "6h", "7g6g", "7h6h", "7e6e"];
static OUTSIDE_TO_6: [&str; 9] = ["6g", "4g", "4h", "5g4g", "5h4h", "5g6g", "5h6h", "6f", "6h"];
static OUTSIDE_FINEST: [&str; 8] = ["6g", "4g", "4h", "5g4g", "5h4h", "5g6g", "5h6h", "6h"];
static INSIDE: [&str; 9] = ["6H", "4H", "5H", "5G", "6G", "7H", "7G", "8H", "8G"];
static INSIDE_TO_7: [&str; 7] = ["6H", "4H", "5H", "5G", "6G", "7H", "7G"];
static INSIDE_TO_6: [&str; 5] = ["6H", "4H", "5H", "5G", "6G"];
static INSIDE_TO_5: [&str; 4] = ["5H", "4H", "4G", "5G"];
static INSIDE_TO_4: [&str; 2] = ["4H", "4G"];

fn classes(size: &Size, side: Side) -> &'static [&'static str] {
    if !covered(size) {
        return &[];
    }
    let pitch = size.pitch;
    let has = |grade| flank(size.diameter, pitch, side, grade).is_some();
    match side {
        Side::Outside if pitch >= 0.8 && has(8) => &OUTSIDE,
        Side::Outside if pitch >= 0.5 && has(7) => &OUTSIDE_TO_7,
        Side::Outside if pitch >= 0.35 => &OUTSIDE_TO_6,
        Side::Outside => &OUTSIDE_FINEST,
        Side::Inside => match (4..=8).rev().find(|&grade| has(grade) && bore(pitch, grade).is_some()) {
            Some(8) => &INSIDE,
            Some(7) => &INSIDE_TO_7,
            Some(6) => &INSIDE_TO_6,
            Some(5) => &INSIDE_TO_5,
            Some(_) => &INSIDE_TO_4,
            None => &[],
        },
    }
}

/// The grades and positions of a class: of the pitch diameter, then of the crest. `6g` means `6g6g`.
fn parts(class: &str) -> Option<[(u32, char); 2]> {
    let mut letters = class.chars();
    let mut pair = || Some((letters.next()?.to_digit(10)?, letters.next()?));
    let first = pair()?;
    Some([first, pair().unwrap_or(first)])
}

fn limits(size: &Size, side: Side, class: &str) -> Result<Limits> {
    let none = || Error::refused(format!("{}: the standard has no tolerance {class} for this size", size.name));
    let [(grade, position), (crest_grade, _)] = parts(class).ok_or_else(none)?;
    // The tables of limits begin with the diameters of ISO 724, which are rounded to 0.001 mm
    let table = |x: f64| (x * 1000.0).round() / 1000.0;
    let shape = size.shape(side)?;
    let shape = Shape { major: table(shape.major), pitch: table(shape.pitch), minor: table(shape.minor), ..shape };
    let apart = deviation(size.pitch, position);
    let flank = flank(size.diameter, size.pitch, side, grade).ok_or_else(none)? / 1000.0;
    Ok(match side {
        Side::Outside => {
            let (major, pitch) = (shape.major - apart, shape.pitch - apart);
            let crest = crest(size.pitch, crest_grade) / 1000.0;
            Limits {
                major: [Some(major - crest), Some(major)],
                pitch: [Some(pitch - flank), Some(pitch)],
                minor: [None, Some(shape.minor - apart)],
            }
        }
        Side::Inside => {
            let (pitch, minor) = (shape.pitch + apart, shape.minor + apart);
            let bore = bore(size.pitch, crest_grade).ok_or_else(none)? / 1000.0;
            Limits {
                major: [Some(shape.major + apart), None],
                pitch: [Some(pitch), Some(pitch + flank)],
                minor: [Some(minor), Some(minor + bore)],
            }
        }
    })
}
