// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! ACME threads, general purpose, ASME B1.5: classes 2G, 3G, 4G.
//!
//! Flanks of 14.5 degrees, ridge P/2 at the pitch diameter E = D - P/2, minor diameter of the nut K = D - P. The
//! clearance at the diameters is 0.020 in for 10 threads per inch and coarser, 0.010 in for finer: the nut's major
//! diameter is D + clearance, the bolt's minor diameter K - clearance. Corners are not rounded here: flat tips.
//!
//! Limits in inches, D the nominal diameter, P the pitch. Allowance on the bolt's pitch diameter: 0.008, 0.006,
//! 0.004 times sqrt(D). Pitch diameter tolerance: 0.030 sqrt(P) + 0.006 sqrt(D) for 2G, 0.014 and 0.0028 for 3G,
//! 0.010 and 0.002 for 4G. Major diameter of the bolt and minor diameter of the nut: 0.05 P, at least 0.005. Minor
//! diameter of the bolt: 1.5 times the pitch diameter tolerance. Major diameter of the nut: up to one clearance more.
//! The standard prints the allowance for ranges of sizes, which can differ from the formula by 0.0002 in.
//!
//! Sources, read as search results of 2026-12: machiningdoctor.com "ACME thread dimensions" (1-5, 1 1/2-4, 2-4,
//! 5-2), datumcalc.com (1/2-10), Machinery's Handbook example of 1/4-16, engineersedge.com "internal ACME thread".

use super::Table;
use crate::thread::size::{Family, Limits, Shape, Side, Size, Tip};
use num::{Error, Result};

const INCH: f64 = 25.4;

/// Designation without spaces, as written, major diameter in inches, threads per inch.
static ROWS: [(&str, &str, f64, f64); 23] = [
    ("1/4-16", "1/4-16", 0.25, 16.0),
    ("5/16-14", "5/16-14", 0.3125, 14.0),
    ("3/8-12", "3/8-12", 0.375, 12.0),
    ("7/16-12", "7/16-12", 0.4375, 12.0),
    ("1/2-10", "1/2-10", 0.5, 10.0),
    ("5/8-8", "5/8-8", 0.625, 8.0),
    ("3/4-6", "3/4-6", 0.75, 6.0),
    ("7/8-6", "7/8-6", 0.875, 6.0),
    ("1-5", "1-5", 1.0, 5.0),
    ("11/8-5", "1 1/8-5", 1.125, 5.0),
    ("11/4-5", "1 1/4-5", 1.25, 5.0),
    ("13/8-4", "1 3/8-4", 1.375, 4.0),
    ("11/2-4", "1 1/2-4", 1.5, 4.0),
    ("13/4-4", "1 3/4-4", 1.75, 4.0),
    ("2-4", "2-4", 2.0, 4.0),
    ("21/4-3", "2 1/4-3", 2.25, 3.0),
    ("21/2-3", "2 1/2-3", 2.5, 3.0),
    ("23/4-3", "2 3/4-3", 2.75, 3.0),
    ("3-2", "3-2", 3.0, 2.0),
    ("31/2-2", "3 1/2-2", 3.5, 2.0),
    ("4-2", "4-2", 4.0, 2.0),
    ("41/2-2", "4 1/2-2", 4.5, 2.0),
    ("5-2", "5-2", 5.0, 2.0),
];

/// The clearance at the diameters, in inches.
fn clearance(tpi: f64) -> f64 {
    if tpi <= 10.0 { 0.020 } else { 0.010 }
}

fn size(&(_, label, inches, tpi): &(&str, &str, f64, f64)) -> Size {
    let (diameter, pitch) = (inches * INCH, INCH / tpi);
    let gap = clearance(tpi) * INCH;
    let flat = |major, pitch, minor| Shape { major, pitch, minor, at_major: Tip::Flat, at_minor: Tip::Flat };
    let middle = diameter - pitch / 2.0;
    Size {
        family: Family::Acme,
        standard: "ASME B1.5",
        name: format!("{label} ACME"),
        diameter,
        pitch,
        starts: 1,
        flanks: [14.5_f64.to_radians(); 2],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(flat(diameter, middle, diameter - pitch - gap)),
        inside: Some(flat(diameter + gap, middle, diameter - pitch)),
    }
}

fn sizes() -> Vec<Size> {
    ROWS.iter().map(size).collect()
}

fn named(name: &str) -> Option<Result<Size>> {
    let rest = name.strip_suffix("acme")?;
    let found = ROWS.iter().find(|row| row.0 == rest).map(size);
    Some(found.ok_or_else(|| Error::refused(format!("{name}: there is no such size in the table of ASME B1.5"))))
}

fn classes(_: &Size, _: Side) -> &'static [&'static str] {
    &["2G", "3G", "4G"]
}

fn limits(size: &Size, side: Side, class: &str) -> Result<Limits> {
    let shape = size.shape(side)?;
    let (d, p) = (size.diameter / INCH, size.pitch / INCH);
    let [allowance, by_pitch, by_diameter] = match class {
        "2G" => [0.008, 0.030, 0.006],
        "3G" => [0.006, 0.014, 0.0028],
        _ => [0.004, 0.010, 0.002],
    };
    let allowance = allowance * d.sqrt() * INCH;
    let tolerance = (by_pitch * p.sqrt() + by_diameter * d.sqrt()) * INCH;
    let crest = (0.05 * p).max(0.005) * INCH;
    let Shape { major, pitch, minor, .. } = shape;
    Ok(match side {
        Side::Outside => Limits {
            major: [Some(major - crest), Some(major)],
            pitch: [Some(pitch - allowance - tolerance), Some(pitch - allowance)],
            minor: [Some(minor - 1.5 * tolerance), Some(minor)],
        },
        Side::Inside => Limits {
            major: [Some(major), Some(2.0 * major - size.diameter)],
            pitch: [Some(pitch), Some(pitch + tolerance)],
            minor: [Some(minor), Some(minor + crest)],
        },
    })
}

pub(super) const TABLE: Table = Table { family: Family::Acme, sizes, named, classes, limits };
