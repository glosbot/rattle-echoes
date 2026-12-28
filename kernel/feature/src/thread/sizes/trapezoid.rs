// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! ISO metric trapezoidal threads, Tr: profile ISO 2901 (DIN 103), sizes ISO 2902, tolerances ISO 2903.
//!
//! Flanks of 15 degrees, ridge P/2 at d2 = D2 = d - 0.5 P, d3 = d - P - 2 ac, D4 = d + 2 ac, D1 = d - P; ac by the
//! pitch: 0.15 at 1.5, 0.25 from 2 to 5, 0.5 from 6 to 12, 1 from 14 on. The standard gives R1 = 0.5 ac at the crest
//! and R2 = ac at the root only as maxima, so the tips are flat.
//!
//! Sizes: the preferred pitches up to Tr 100, then 110x12, 120x14, 130x14, 150x16, 160x16, 200x18, 300x24. Other
//! diameters of the general plan are left out of the list for want of a source; `named` takes any diameter from 8 to
//! 300 with a pitch of the ac table.
//!
//! Limits, for one start and diameters to 90: fundamental deviations c and e, and the tolerances of major (grade 4)
//! and nut minor diameter by the pitch, from the tables of ISO 2903 / GOST 9562. Pitch diameter: grade 6 of the bolt
//! is 90 P^0.4 d^0.1 micrometres (d the geometric mean of the diameter range), rounded to the R40 series; bolt grades
//! 7, 8, 9 are 1.25, 1.6, 2 times that and nut grades 7, 8, 9 are 1.7, 2.12, 2.65 times, rounded again; the bolt's
//! minor diameter has 1.25 Td2 + |es|. This gives the published limits of Tr 10x2 (7e, 8c), 20x4, 24x5, 40x7, 60x9,
//! 50x8 and 90x12; 8H and 9H are checked at one value only. Above 90 mm the printed tables leave the formula (Tr
//! 100x12), and the factor for several starts has no source: neither has classes here.
//!
//! Sources, read as search results of 2026-12: ISO 2901:2016 preview, torqbolt.com and eicac.co.uk charts of ISO
//! 2904, engineersedge.com "ISO metric trapezoidal screw threads", GOST 9562-81 on docs.cntd.ru and ruscable.ru,
//! obliczenia.icad.pl example of 8c, bornemann-gewindetechnik.de DIN 103.

use super::Table;
use crate::thread::size::{Family, Limits, Shape, Side, Size, Tip};
use num::{Error, Result};

/// The preferred sizes: diameter and pitch.
static SIZES: [(f64, f64); 50] = [
    (8.0, 1.5),
    (9.0, 2.0),
    (10.0, 2.0),
    (11.0, 3.0),
    (12.0, 3.0),
    (14.0, 3.0),
    (16.0, 4.0),
    (18.0, 4.0),
    (20.0, 4.0),
    (22.0, 5.0),
    (24.0, 5.0),
    (26.0, 5.0),
    (28.0, 5.0),
    (30.0, 6.0),
    (32.0, 6.0),
    (34.0, 6.0),
    (36.0, 6.0),
    (38.0, 7.0),
    (40.0, 7.0),
    (42.0, 7.0),
    (44.0, 7.0),
    (46.0, 8.0),
    (48.0, 8.0),
    (50.0, 8.0),
    (52.0, 8.0),
    (55.0, 9.0),
    (60.0, 9.0),
    (65.0, 10.0),
    (70.0, 10.0),
    (75.0, 10.0),
    (80.0, 10.0),
    (85.0, 12.0),
    (90.0, 12.0),
    (95.0, 12.0),
    (100.0, 12.0),
    (110.0, 12.0),
    (120.0, 14.0),
    (130.0, 14.0),
    (150.0, 16.0),
    (160.0, 16.0),
    (200.0, 18.0),
    (300.0, 24.0),
    // Finer and coarser pitches of the smaller sizes that the sources list.
    (10.0, 1.5),
    (12.0, 2.0),
    (16.0, 2.0),
    (20.0, 2.0),
    (24.0, 3.0),
    (32.0, 3.0),
    (40.0, 3.0),
    (40.0, 10.0),
];

/// By the pitch: tip clearance ac in mm; then in micrometres -c, -e, Td of the bolt and TD1 of the nut.
static PITCHES: [(f64, f64, [f64; 4]); 22] = [
    (1.5, 0.15, [140.0, 67.0, 150.0, 190.0]),
    (2.0, 0.25, [150.0, 71.0, 180.0, 236.0]),
    (3.0, 0.25, [170.0, 85.0, 236.0, 315.0]),
    (4.0, 0.25, [190.0, 95.0, 300.0, 375.0]),
    (5.0, 0.25, [212.0, 106.0, 335.0, 450.0]),
    (6.0, 0.5, [236.0, 118.0, 375.0, 500.0]),
    (7.0, 0.5, [250.0, 125.0, 425.0, 560.0]),
    (8.0, 0.5, [265.0, 132.0, 450.0, 630.0]),
    (9.0, 0.5, [280.0, 140.0, 500.0, 670.0]),
    (10.0, 0.5, [300.0, 150.0, 530.0, 710.0]),
    (12.0, 0.5, [335.0, 170.0, 600.0, 800.0]),
    (14.0, 1.0, [355.0, 180.0, 670.0, 900.0]),
    (16.0, 1.0, [375.0, 190.0, 710.0, 1000.0]),
    (18.0, 1.0, [400.0, 200.0, 800.0, 1120.0]),
    (20.0, 1.0, [425.0, 212.0, 850.0, 1180.0]),
    (22.0, 1.0, [450.0, 224.0, 900.0, 1250.0]),
    (24.0, 1.0, [475.0, 236.0, 950.0, 1320.0]),
    (28.0, 1.0, [500.0, 250.0, 1060.0, 1500.0]),
    (32.0, 1.0, [530.0, 265.0, 1120.0, 1600.0]),
    (36.0, 1.0, [560.0, 280.0, 1250.0, 1800.0]),
    (40.0, 1.0, [600.0, 300.0, 1320.0, 1900.0]),
    (44.0, 1.0, [630.0, 315.0, 1400.0, 2000.0]),
];

/// The R40 series of preferred numbers, one decade.
static R40: [f64; 41] = [
    100.0, 106.0, 112.0, 118.0, 125.0, 132.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0, 200.0, 212.0, 224.0, 236.0,
    250.0, 265.0, 280.0, 300.0, 315.0, 335.0, 355.0, 375.0, 400.0, 425.0, 450.0, 475.0, 500.0, 530.0, 560.0, 600.0,
    630.0, 670.0, 710.0, 750.0, 800.0, 850.0, 900.0, 950.0, 1000.0,
];

/// The largest diameter for which limits are given, in mm.
const WITH_LIMITS: f64 = 90.0;

/// The member of the R40 series nearest to a value of at least 10.
fn preferred(value: f64) -> f64 {
    let mut scale = 1.0;
    while value >= 1000.0 * scale {
        scale *= 10.0;
    }
    while value < 100.0 * scale {
        scale /= 10.0;
    }
    let near = R40.iter().copied().min_by(|a, b| (a * scale - value).abs().total_cmp(&(b * scale - value).abs()));
    near.unwrap_or(value / scale) * scale
}

/// A size written as a prefix, diameter and pitch, such as `tr40x7`, or with several starts as diameter, lead and
/// pitch, `tr40x14p7`. Gives diameter, pitch and number of starts. `None` when the name is of another family.
pub(super) fn metric_name(name: &str, prefix: &str) -> Option<Result<(f64, f64, u32)>> {
    let rest = name.strip_prefix(prefix).filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))?;
    let number = |text: &str| text.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0);
    let parts = || {
        let (diameter, rest) = rest.split_once('x')?;
        let (lead, pitch) = match rest.split_once('p') {
            Some((lead, pitch)) => (number(lead)?, number(pitch)?),
            None => (number(rest)?, number(rest)?),
        };
        let starts = (lead / pitch).round();
        let whole = (1.0..=100.0).contains(&starts) && (starts * pitch - lead).abs() < 1e-9;
        whole.then_some((number(diameter)?, pitch, starts as u32))
    };
    Some(parts().ok_or_else(|| {
        Error::refused(format!("{name}: expected diameter x pitch, or diameter x lead P pitch with a whole number"))
    }))
}

/// The name on a drawing, from the same three numbers.
pub(super) fn written(prefix: &str, diameter: f64, pitch: f64, starts: u32) -> String {
    if starts == 1 {
        format!("{prefix} {diameter}x{pitch}")
    } else {
        format!("{prefix} {diameter}x{} P{pitch}", pitch * f64::from(starts))
    }
}

fn row(pitch: f64) -> Option<&'static (f64, f64, [f64; 4])> {
    PITCHES.iter().find(|row| row.0 == pitch)
}

fn size(diameter: f64, pitch: f64, starts: u32, ac: f64) -> Size {
    let flat = |major, pitch, minor| Shape { major, pitch, minor, at_major: Tip::Flat, at_minor: Tip::Flat };
    let middle = diameter - 0.5 * pitch;
    Size {
        family: Family::Trapezoid,
        standard: "ISO 2901, ISO 2902, ISO 2904, DIN 103",
        name: written("Tr", diameter, pitch, starts),
        diameter,
        pitch,
        starts,
        flanks: [15.0_f64.to_radians(); 2],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(flat(diameter, middle, diameter - pitch - 2.0 * ac)),
        inside: Some(flat(diameter + 2.0 * ac, middle, diameter - pitch)),
    }
}

fn sizes() -> Vec<Size> {
    let mut all: Vec<(f64, f64)> = SIZES.to_vec();
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    all.iter().filter_map(|&(d, p)| row(p).map(|row| size(d, p, 1, row.1))).collect()
}

fn named(name: &str) -> Option<Result<Size>> {
    let found = metric_name(name, "tr")?;
    Some(found.and_then(|(diameter, pitch, starts)| {
        let refused = || Error::refused(format!("{name}: ISO 2901 has no trapezoidal thread of this size"));
        let row = row(pitch).ok_or_else(refused)?;
        let fits = (8.0..=300.0).contains(&diameter) && diameter > pitch + 2.0 * row.1;
        fits.then(|| size(diameter, pitch, starts, row.1)).ok_or_else(refused)
    }))
}

fn classes(size: &Size, side: Side) -> &'static [&'static str] {
    if size.starts != 1 || size.diameter > WITH_LIMITS {
        return &[];
    }
    match side {
        Side::Outside => &["7e", "8e", "8c", "9c"],
        Side::Inside => &["7H", "8H", "9H"],
    }
}

/// Grade 6 of the bolt's pitch diameter tolerance, in micrometres.
fn grade_six(diameter: f64, pitch: f64) -> f64 {
    let ranges: [(f64, f64); 4] = [(5.6, 11.2), (11.2, 22.4), (22.4, 45.0), (45.0, 90.0)];
    let (low, high) = ranges.iter().copied().find(|range| diameter <= range.1).unwrap_or((45.0, 90.0));
    preferred(90.0 * pitch.powf(0.4) * (low * high).sqrt().powf(0.1))
}

fn limits(size: &Size, side: Side, class: &str) -> Result<Limits> {
    let shape = size.shape(side)?;
    let row = row(size.pitch).ok_or_else(|| Error::refused(format!("{}: no tolerances for this pitch", size.name)))?;
    let [c, e, major_tolerance, minor_tolerance] = row.2.map(|micrometres| micrometres / 1000.0);
    let factor = match (side, class.chars().next()) {
        (Side::Outside, Some('7')) => 1.25,
        (Side::Outside, Some('8')) => 1.6,
        (Side::Outside, _) => 2.0,
        (Side::Inside, Some('7')) => 1.7,
        (Side::Inside, Some('8')) => 2.12,
        (Side::Inside, _) => 2.65,
    };
    let middle = preferred(factor * grade_six(size.diameter, size.pitch)) / 1000.0;
    let Shape { major, pitch, minor, .. } = shape;
    Ok(match side {
        Side::Outside => {
            let deviation = if class.ends_with('c') { c } else { e };
            Limits {
                major: [Some(major - major_tolerance), Some(major)],
                pitch: [Some(pitch - deviation - middle), Some(pitch - deviation)],
                minor: [Some(minor - 1.25 * middle - deviation), Some(minor)],
            }
        }
        Side::Inside => Limits {
            major: [Some(major), None],
            pitch: [Some(pitch), Some(pitch + middle)],
            minor: [Some(minor), Some(minor + minor_tolerance)],
        },
    })
}

pub(super) const TABLE: Table = Table { family: Family::Trapezoid, sizes, named, classes, limits };
