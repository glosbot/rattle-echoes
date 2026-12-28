// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whitworth pipe threads: ISO 228-1 (G, parallel, not sealing) and ISO 7-1 (R, Rc, Rp, sealing).
//!
//! Basic form, both standards: flanks of 27.5 degrees, H = 0.960491 P, h = 0.640327 P, crest and root arcs of
//! r = 0.137329 P. The table holds threads per inch, the major diameter and the rounded height h as published, so
//! pitch = major - h and minor = major - 2 h give the published three decimals. Tolerances of ISO 228-1: the pitch
//! diameter of the nut TD2 (class A of the bolt is -TD2, class B -2 TD2), the major diameter of the bolt -2 TD2, the
//! minor diameter of the nut +TD1. The bolt's minor diameter has no limit. ISO 7-1 has no diameter classes: its
//! tolerances are on the gauge length, which is not held here.
//!
//! Sources, read as search results of 2026-12: engineersedge.com "British ISO Pipe Threads per BS EN ISO 228",
//! machiningdoctor.com "BSPP thread dimensions", protorfq.com "BSP thread chart: G, R, Rc and Rp", emsalvana.com
//! "ISO 7-1". Not confirmed row by row: the majors and gauge lengths of the middle sizes, and TD1 of G 1/16
//! (engineersedge gives 0.273, the column of G 1/8 gives 0.282, which is used).

use super::Table;
use crate::thread::size::{Family, Limits, Shape, Side, Size, Tip};
use num::{Error, Result};

const INCH: f64 = 25.4;
/// Flank angle against the plane across the axis, in degrees: half of 55.
const FLANK: f64 = 27.5;
/// Radius of the arcs, in pitches.
const RADIUS: f64 = 0.137_329;
/// Radius per millimetre of the cone of 1:16.
const TAPER: f64 = 1.0 / 32.0;

/// One row: designation without spaces, as written on a drawing, major diameter, threads per inch.
struct Row {
    plain: &'static str,
    label: &'static str,
    major: f64,
    tpi: f64,
}

macro_rules! rows {
    ($($plain:literal $label:literal $major:literal $tpi:literal,)*) => {
        &[$(Row { plain: $plain, label: $label, major: $major, tpi: $tpi }),*]
    };
}

/// ISO 228-1, G 1/16 to G 6.
static ROWS: &[Row] = rows![
    "1/16" "1/16" 7.723 28.0,
    "1/8" "1/8" 9.728 28.0,
    "1/4" "1/4" 13.157 19.0,
    "3/8" "3/8" 16.662 19.0,
    "1/2" "1/2" 20.955 14.0,
    "5/8" "5/8" 22.911 14.0,
    "3/4" "3/4" 26.441 14.0,
    "7/8" "7/8" 30.201 14.0,
    "1" "1" 33.249 11.0,
    "11/8" "1 1/8" 37.897 11.0,
    "11/4" "1 1/4" 41.910 11.0,
    "11/2" "1 1/2" 47.803 11.0,
    "13/4" "1 3/4" 53.746 11.0,
    "2" "2" 59.614 11.0,
    "21/4" "2 1/4" 65.710 11.0,
    "21/2" "2 1/2" 75.184 11.0,
    "23/4" "2 3/4" 81.534 11.0,
    "3" "3" 87.884 11.0,
    "31/2" "3 1/2" 100.330 11.0,
    "4" "4" 113.030 11.0,
    "41/2" "4 1/2" 125.730 11.0,
    "5" "5" 138.430 11.0,
    "51/2" "5 1/2" 151.130 11.0,
    "6" "6" 163.830 11.0,
];

/// ISO 7-1: designation, gauge length and useful length of the outside thread, in millimetres.
static TAPERED_ROWS: [(&str, f64, f64); 15] = [
    ("1/16", 4.0, 6.5),
    ("1/8", 4.0, 6.5),
    ("1/4", 6.0, 9.7),
    ("3/8", 6.4, 10.1),
    ("1/2", 8.2, 13.2),
    ("3/4", 9.5, 14.5),
    ("1", 10.4, 16.8),
    ("11/4", 12.7, 19.1),
    ("11/2", 12.7, 19.1),
    ("2", 15.9, 23.4),
    ("21/2", 17.5, 26.7),
    ("3", 20.6, 29.8),
    ("4", 25.4, 35.8),
    ("5", 28.6, 40.1),
    ("6", 28.6, 40.1),
];

/// The published height h of the thread for a number of threads per inch.
fn height(tpi: f64) -> f64 {
    match tpi as u32 {
        28 => 0.581,
        19 => 0.856,
        14 => 1.162,
        _ => 1.479,
    }
}

/// Both sides have the same basic shape.
fn shape(row: &Row) -> Shape {
    let tip = Tip::Full(RADIUS * INCH / row.tpi);
    let h = height(row.tpi);
    Shape { major: row.major, pitch: row.major - h, minor: row.major - 2.0 * h, at_major: tip, at_minor: tip }
}

fn size(row: &Row, family: Family, standard: &'static str, letter: &str, sides: [bool; 2], taper: f64) -> Size {
    let pitch = INCH / row.tpi;
    Size {
        family,
        standard,
        name: format!("{letter} {}", row.label),
        diameter: row.major,
        pitch,
        starts: 1,
        flanks: [FLANK.to_radians(); 2],
        ridge: pitch / 2.0,
        taper,
        outside: sides[0].then(|| shape(row)),
        inside: sides[1].then(|| shape(row)),
    }
}

fn parallel(row: &Row) -> Size {
    size(row, Family::Pipe, "ISO 228-1", "G", [true, true], 0.0)
}

/// `letter` is R, Rc or Rp.
fn sealing(row: &Row, letter: &str) -> Size {
    let sides = [letter == "R", letter != "R"];
    let taper = if letter == "Rp" { 0.0 } else { TAPER };
    size(row, Family::TaperedPipe, "ISO 7-1", letter, sides, taper)
}

fn row(plain: &str) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.plain == plain)
}

fn sizes() -> Vec<Size> {
    ROWS.iter().map(parallel).collect()
}

fn tapered_sizes() -> Vec<Size> {
    let all = TAPERED_ROWS.iter().filter_map(|(plain, _, _)| row(plain));
    all.flat_map(|row| ["R", "Rc", "Rp"].map(|letter| sealing(row, letter))).collect()
}

fn named(name: &str) -> Option<Result<Size>> {
    let rest = name.strip_prefix('g').filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))?;
    let found = row(rest).map(parallel);
    Some(found.ok_or_else(|| Error::refused(format!("ISO 228-1 has no pipe thread G {rest}"))))
}

fn tapered_named(name: &str) -> Option<Result<Size>> {
    let (letter, rest) = [("rc", "Rc"), ("rp", "Rp"), ("r", "R")]
        .iter()
        .find_map(|(prefix, letter)| name.strip_prefix(prefix).map(|rest| (*letter, rest)))?;
    if !rest.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let found = TAPERED_ROWS.iter().find(|(plain, _, _)| *plain == rest).and_then(|(plain, _, _)| row(plain));
    let size = found.map(|row| sealing(row, letter));
    Some(size.ok_or_else(|| Error::refused(format!("ISO 7-1 has no pipe thread {letter} {rest}"))))
}

/// The gauge length (from the small end of the outside thread to the plane where `Size` states the diameters) and the
/// least useful length of the outside thread, in millimetres, of ISO 7-1. The same for the R, Rc and Rp of one size.
/// `None` for any other family.
pub fn gauge(size: &Size) -> Option<[f64; 2]> {
    if size.family != Family::TaperedPipe {
        return None;
    }
    let found = TAPERED_ROWS.iter().find(|(plain, _, _)| row(plain).is_some_and(|row| row.major == size.diameter));
    found.map(|&(_, length, useful)| [length, useful])
}

fn classes(_: &Size, side: Side) -> &'static [&'static str] {
    match side {
        Side::Outside => &["A", "B"],
        Side::Inside => &["G"],
    }
}

/// TD2 and TD1 of ISO 228-1 for one diameter, in millimetres.
fn tolerances(major: f64) -> [f64; 2] {
    match major {
        d if d < 10.0 => [0.107, 0.282],
        d if d < 17.0 => [0.125, 0.445],
        d if d < 31.0 => [0.142, 0.541],
        d if d < 60.0 => [0.180, 0.640],
        _ => [0.217, 0.640],
    }
}

fn limits(size: &Size, side: Side, class: &str) -> Result<Limits> {
    let shape = size.shape(side)?;
    let [td2, td1] = tolerances(shape.major);
    let Shape { major, pitch, minor, .. } = shape;
    Ok(match side {
        Side::Outside => {
            let low = if class == "B" { 2.0 * td2 } else { td2 };
            Limits {
                major: [Some(major - 2.0 * td2), Some(major)],
                pitch: [Some(pitch - low), Some(pitch)],
                minor: [None, None],
            }
        }
        Side::Inside => Limits {
            major: [Some(major), None],
            pitch: [Some(pitch), Some(pitch + td2)],
            minor: [Some(minor), Some(minor + td1)],
        },
    })
}

fn no_classes(_: &Size, _: Side) -> &'static [&'static str] {
    &[]
}

fn no_limits(size: &Size, _: Side, _: &str) -> Result<Limits> {
    Err(Error::refused(format!("{}: ISO 7-1 gives no limits for diameters", size.name)))
}

pub(super) const TABLE: Table = Table { family: Family::Pipe, sizes, named, classes, limits };

pub(super) const TAPERED: Table = Table {
    family: Family::TaperedPipe,
    sizes: tapered_sizes,
    named: tapered_named,
    classes: no_classes,
    limits: no_limits,
};
