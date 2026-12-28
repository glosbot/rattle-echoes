// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Unified inch threads of ASME B1.1: UNC, UNF and UNEF, classes 1A, 2A, 3A and 1B, 2B, 3B.
//!
//! Where the numbers come from:
//! - Profile: the metric one (ISO 68-1 has the same 60 degrees), diameters in inches times 25.4.
//! - Sizes: the standard series of ASME B1.1, typed from memory. Constant pitch series (UN) and UNS are not written.
//! - Limits: computed by the formulae of ASME B1.1, not typed. Allowance `0.3 Td2(2A)` for 1A and 2A;
//!   `Td2(2A) = 0.0015 D^(1/3) + 0.0015 sqrt(LE) + 0.015 P^(2/3)` with `LE = D`, `9 P` for UNEF; `Td` of the major
//!   diameter `0.060 P^(2/3)`, 1A `0.090 P^(2/3)`; `TD1` of 1B and 2B `0.25 P - 0.4 P^2` from 1/4 in on, else
//!   `0.05 P^(2/3) + 0.03 P/D - 0.002` kept within `0.25 P - 0.4 P^2` and `0.394 P`; `TD1` of 3B that second formula
//!   for all sizes, at least `0.23 P - 1.5 P^2` for 13 threads per inch and finer, else `0.120 P`.
//! - Rounding: the terms of `Td2` to 0.000001 in; basic sizes, allowance and tolerances to 0.0001 in before they are
//!   added; minor diameters of the nut
//!   from 0.138 in on to 0.001 in, a half up (3B: only its smallest one).

use super::super::size::{Family, Limits, Shape, Side, Size, Tip};
use super::Table;
use num::{Error, Result};
use std::f64::consts::FRAC_PI_6;

pub(super) const TABLE: Table = Table { family: Family::Unified, sizes, named, classes, limits };

const MM_PER_INCH: f64 = 25.4;
/// `H` of the profile over the pitch: `sqrt(3)/2`.
const HEIGHT: f64 = 0.866_025_403_784_438_6;

#[derive(Clone, Copy, PartialEq)]
enum Series {
    Coarse,
    Fine,
    ExtraFine,
}

/// The size as it is written, its diameter in inches, threads per inch and series.
type Row = (&'static str, f64, f64, Series);

use Series::{Coarse as C, ExtraFine as E, Fine as F};

static ROWS: [Row; 82] = [
    ("#0", 0.060, 80.0, F),
    ("#1", 0.073, 64.0, C),
    ("#1", 0.073, 72.0, F),
    ("#2", 0.086, 56.0, C),
    ("#2", 0.086, 64.0, F),
    ("#3", 0.099, 48.0, C),
    ("#3", 0.099, 56.0, F),
    ("#4", 0.112, 40.0, C),
    ("#4", 0.112, 48.0, F),
    ("#5", 0.125, 40.0, C),
    ("#5", 0.125, 44.0, F),
    ("#6", 0.138, 32.0, C),
    ("#6", 0.138, 40.0, F),
    ("#8", 0.164, 32.0, C),
    ("#8", 0.164, 36.0, F),
    ("#10", 0.190, 24.0, C),
    ("#10", 0.190, 32.0, F),
    ("#12", 0.216, 24.0, C),
    ("#12", 0.216, 28.0, F),
    ("#12", 0.216, 32.0, E),
    ("1/4", 0.25, 20.0, C),
    ("1/4", 0.25, 28.0, F),
    ("1/4", 0.25, 32.0, E),
    ("5/16", 0.3125, 18.0, C),
    ("5/16", 0.3125, 24.0, F),
    ("5/16", 0.3125, 32.0, E),
    ("3/8", 0.375, 16.0, C),
    ("3/8", 0.375, 24.0, F),
    ("3/8", 0.375, 32.0, E),
    ("7/16", 0.4375, 14.0, C),
    ("7/16", 0.4375, 20.0, F),
    ("7/16", 0.4375, 28.0, E),
    ("1/2", 0.5, 13.0, C),
    ("1/2", 0.5, 20.0, F),
    ("1/2", 0.5, 28.0, E),
    ("9/16", 0.5625, 12.0, C),
    ("9/16", 0.5625, 18.0, F),
    ("9/16", 0.5625, 24.0, E),
    ("5/8", 0.625, 11.0, C),
    ("5/8", 0.625, 18.0, F),
    ("5/8", 0.625, 24.0, E),
    ("11/16", 0.6875, 24.0, E),
    ("3/4", 0.75, 10.0, C),
    ("3/4", 0.75, 16.0, F),
    ("3/4", 0.75, 20.0, E),
    ("13/16", 0.8125, 20.0, E),
    ("7/8", 0.875, 9.0, C),
    ("7/8", 0.875, 14.0, F),
    ("7/8", 0.875, 20.0, E),
    ("15/16", 0.9375, 20.0, E),
    ("1", 1.0, 8.0, C),
    ("1", 1.0, 12.0, F),
    ("1", 1.0, 20.0, E),
    ("1 1/16", 1.0625, 18.0, E),
    ("1 1/8", 1.125, 7.0, C),
    ("1 1/8", 1.125, 12.0, F),
    ("1 1/8", 1.125, 18.0, E),
    ("1 3/16", 1.1875, 18.0, E),
    ("1 1/4", 1.25, 7.0, C),
    ("1 1/4", 1.25, 12.0, F),
    ("1 1/4", 1.25, 18.0, E),
    ("1 5/16", 1.3125, 18.0, E),
    ("1 3/8", 1.375, 6.0, C),
    ("1 3/8", 1.375, 12.0, F),
    ("1 3/8", 1.375, 18.0, E),
    ("1 7/16", 1.4375, 18.0, E),
    ("1 1/2", 1.5, 6.0, C),
    ("1 1/2", 1.5, 12.0, F),
    ("1 1/2", 1.5, 18.0, E),
    ("1 9/16", 1.5625, 18.0, E),
    ("1 5/8", 1.625, 18.0, E),
    ("1 11/16", 1.6875, 18.0, E),
    ("1 3/4", 1.75, 5.0, C),
    ("2", 2.0, 4.5, C),
    ("2 1/4", 2.25, 4.5, C),
    ("2 1/2", 2.5, 4.0, C),
    ("2 3/4", 2.75, 4.0, C),
    ("3", 3.0, 4.0, C),
    ("3 1/4", 3.25, 4.0, C),
    ("3 1/2", 3.5, 4.0, C),
    ("3 3/4", 3.75, 4.0, C),
    ("4", 4.0, 4.0, C),
];

fn word(series: Series) -> &'static str {
    match series {
        Series::Coarse => "UNC",
        Series::Fine => "UNF",
        Series::ExtraFine => "UNEF",
    }
}

fn size(&(label, inches, per_inch, series): &Row) -> Size {
    let pitch = MM_PER_INCH / per_inch;
    let diameter = inches * MM_PER_INCH;
    let height = HEIGHT * pitch;
    let pitch_diameter = diameter - 0.75 * height;
    let outside = Shape {
        major: diameter,
        pitch: pitch_diameter,
        minor: pitch_diameter - 2.0 * (height / 2.0 - height / 6.0),
        at_major: Tip::Flat,
        at_minor: Tip::Full(height / 6.0),
    };
    let inside = Shape { minor: diameter - 1.25 * height, at_minor: Tip::Flat, ..outside };
    Size {
        family: Family::Unified,
        standard: "ASME B1.1",
        name: format!("{label}-{per_inch} {}", word(series)),
        diameter,
        pitch,
        starts: 1,
        flanks: [FRAC_PI_6, FRAC_PI_6],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(outside),
        inside: Some(inside),
    }
}

fn sizes() -> Vec<Size> {
    ROWS.iter().map(size).collect()
}

/// Whether `text` names the size of a row: as written without its space, or for a decimal point by its value.
fn means(text: &str, &(label, inches, ..): &Row) -> bool {
    if text.contains('.') {
        // Number sizes have three decimals, the finest fraction here four.
        return text.parse::<f64>().is_ok_and(|value| (value - inches).abs() < 5e-5);
    }
    label.chars().filter(|&c| c != ' ').eq(text.chars())
}

/// `1/4-20unc`, `#10-24unc`, `0.190-24unc`. `11/2` is one and a half: no size is eleven halves. Where the same letters
/// are two sizes (`11/16`), the threads per inch tell them apart.
fn named(name: &str) -> Option<Result<Size>> {
    if ["uns", "un"].iter().any(|&end| name.ends_with(end)) {
        return Some(Err(Error::missing("constant pitch and special unified threads (UN, UNS)", "feature")));
    }
    let (rest, series) = [("unef", Series::ExtraFine), ("unc", Series::Coarse), ("unf", Series::Fine)]
        .iter()
        .find_map(|&(end, series)| Some((name.strip_suffix(end)?, series)))?;
    let found = rest.split_once('-').and_then(|(diameter, per_inch)| {
        let per_inch: f64 = per_inch.parse().ok()?;
        ROWS.iter().find(|row| row.3 == series && row.2 == per_inch && means(diameter, row))
    });
    Some(found.map(size).ok_or_else(|| Error::refused(format!("{name}: the series has no thread of this name"))))
}

/// Classes 1A and 1B are for UNC and UNF from 1/4 in on.
fn classes(size: &Size, side: Side) -> &'static [&'static str] {
    let loose = size.diameter >= 0.25 * MM_PER_INCH && !size.name.ends_with("UNEF");
    match (side, loose) {
        (Side::Outside, true) => &["2A", "1A", "3A"],
        (Side::Outside, false) => &["2A", "3A"],
        (Side::Inside, true) => &["2B", "1B", "3B"],
        (Side::Inside, false) => &["2B", "3B"],
    }
}

/// To 0.0001 in.
fn four(inches: f64) -> f64 {
    (inches * 1e4).round() / 1e4
}

/// To 0.001 in, from a value that has four places: a half goes up.
fn three(inches: f64) -> f64 {
    ((inches * 1e4).round() / 10.0).round() / 1e3
}

/// `Td2` of class 2A, from which the other tolerances follow. The standard tabulates each term to 0.000001 in and
/// adds them.
fn flank_2a(diameter: f64, pitch: f64, engaged: f64) -> f64 {
    let six = |inches: f64| (inches * 1e6).round() / 1e6;
    six(0.0015 * diameter.cbrt()) + six(0.0015 * engaged.sqrt()) + six(0.015 * pitch.cbrt().powi(2))
}

/// The tolerance on the minor diameter of the nut, all in inches.
fn bore(diameter: f64, pitch: f64, class: &str) -> f64 {
    let flat = 0.25 * pitch - 0.4 * pitch * pitch;
    let small = 0.05 * pitch.cbrt().powi(2) + 0.03 * pitch / diameter - 0.002;
    if class == "3B" {
        // 13 threads per inch and finer.
        let least = if pitch < 1.0 / 12.5 { 0.23 * pitch - 1.5 * pitch * pitch } else { 0.120 * pitch };
        small.min(0.394 * pitch).max(least)
    } else if diameter < 0.25 {
        small.min(0.394 * pitch).max(flat)
    } else {
        flat
    }
}

fn limits(size: &Size, side: Side, class: &str) -> Result<Limits> {
    let diameter = size.diameter / MM_PER_INCH;
    let pitch = size.pitch / MM_PER_INCH;
    let height = HEIGHT * pitch;
    let engaged = if size.name.ends_with("UNEF") { 9.0 * pitch } else { diameter };
    let flank_2a = flank_2a(diameter, pitch, engaged);
    let factor = match class {
        "1A" => 1.5,
        "2A" => 1.0,
        "3A" => 0.75,
        "1B" => 1.95,
        "2B" => 1.3,
        "3B" => 0.975,
        _ => return Err(Error::refused(format!("{}: there is no class {class}", size.name))),
    };
    let flank = four(factor * flank_2a);
    let major = four(diameter);
    let basic = four(diameter - 0.75 * height);
    let millimetres = |ends: [Option<f64>; 2]| ends.map(|end| end.map(|inches| inches * MM_PER_INCH));
    Ok(match side {
        Side::Outside => {
            let allowance = if class == "3A" { 0.0 } else { four(0.3 * flank_2a) };
            let crest = four(if class == "1A" { 0.090 } else { 0.060 } * pitch.cbrt().powi(2));
            let (top, middle) = (major - allowance, basic - allowance);
            // The design root: two thirds of `H` below the pitch diameter.
            let root = four(diameter - 0.75 * height - 2.0 * height / 3.0) - allowance;
            Limits {
                major: millimetres([Some(top - crest), Some(top)]),
                pitch: millimetres([Some(middle - flank), Some(middle)]),
                minor: millimetres([None, Some(root)]),
            }
        }
        Side::Inside => {
            let least = diameter - 1.25 * height;
            // The standard adds the two rounded to four places.
            let most = four(least) + four(bore(diameter, pitch, class));
            let small = diameter < 0.138;
            let low = if small { four(least) } else { three(four(least)) };
            let high = if small || class == "3B" { four(most) } else { three(four(most)) };
            Limits {
                major: millimetres([Some(major), None]),
                pitch: millimetres([Some(basic), Some(basic + flank)]),
                minor: millimetres([Some(low), Some(high)]),
            }
        }
    })
}
