// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round threads, DIN 405: Rd 40x1/6.
//!
//! Thread angle of 30 degrees, P = 25.4 / n with 10 threads per inch from 8 to 12 mm, 8 from 14 to 38, 6 from 40 to
//! 100 and 4 from 105 to 200. Ridge P/2 at d2 = D2 = d - 0.5 P. Bolt: major d, minor d3 = d - P, both with arcs of
//! R1 = 0.238507 P. Nut: minor D1 = d - 0.9 P with R2 = 0.255967 P at its crest, major D4 = d + 0.1 P with R3 =
//! 0.221047 P at its root. Each arc touches both flanks and so ends at just these diameters. No limits are given here
//! (DIN 405-2 was not to be had).
//!
//! Sources, read as search results of 2026-12: the MMT thread tool catalogue on mmte-mediastore.net (radii, depths),
//! gewindenormen.com, gewindebohrer.de and innodrivesys.eu tables of DIN 405. The list of diameters inside a pitch
//! range is the customary one and is confirmed only at some of them.

use super::Table;
use crate::thread::size::{Family, Limits, Shape, Side, Size, Tip};
use num::{Error, Result};

/// Threads per inch and the diameters that have them, in mm.
static RANGES: [(u32, &[f64]); 4] = [
    (10, &[8.0, 9.0, 10.0, 11.0, 12.0]),
    (8, &[14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 32.0, 34.0, 36.0, 38.0]),
    (6, &[40.0, 44.0, 48.0, 50.0, 52.0, 55.0, 60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0, 92.0, 95.0, 100.0]),
    (4, &[105.0, 110.0, 120.0, 130.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0, 200.0]),
];

fn size(diameter: f64, tpi: u32) -> Size {
    let pitch = 25.4 / f64::from(tpi);
    let middle = diameter - 0.5 * pitch;
    let arc = |radius: f64| Tip::Full(radius * pitch);
    let outside = Shape {
        major: diameter,
        pitch: middle,
        minor: diameter - pitch,
        at_major: arc(0.238_507),
        at_minor: arc(0.238_507),
    };
    let inside = Shape {
        major: diameter + 0.1 * pitch,
        pitch: middle,
        minor: diameter - 0.9 * pitch,
        at_major: arc(0.221_047),
        at_minor: arc(0.255_967),
    };
    Size {
        family: Family::Round,
        standard: "DIN 405",
        name: format!("Rd {diameter}x1/{tpi}"),
        diameter,
        pitch,
        starts: 1,
        flanks: [15.0_f64.to_radians(); 2],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(outside),
        inside: Some(inside),
    }
}

fn sizes() -> Vec<Size> {
    RANGES.iter().flat_map(|(tpi, diameters)| diameters.iter().map(|&diameter| size(diameter, *tpi))).collect()
}

fn named(name: &str) -> Option<Result<Size>> {
    let rest = name.strip_prefix("rd").filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))?;
    let found = || {
        let (diameter, tpi) = rest.split_once("x1/")?;
        let (diameter, tpi) = (diameter.parse::<f64>().ok()?, tpi.parse::<u32>().ok()?);
        let listed = RANGES.iter().any(|(n, diameters)| *n == tpi && diameters.contains(&diameter));
        listed.then(|| size(diameter, tpi))
    };
    Some(found().ok_or_else(|| Error::refused(format!("{name}: there is no such size in the table of DIN 405"))))
}

fn classes(_: &Size, _: Side) -> &'static [&'static str] {
    &[]
}

fn limits(size: &Size, _: Side, _: &str) -> Result<Limits> {
    Err(Error::refused(format!("{}: there are no limits for round threads here", size.name)))
}

pub(super) const TABLE: Table = Table { family: Family::Round, sizes, named, classes, limits };
