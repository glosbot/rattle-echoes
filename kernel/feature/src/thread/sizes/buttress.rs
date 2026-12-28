// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Metric buttress threads, DIN 513: S 40x7, with two starts S 40x14 P7.
//!
//! The load flank is at 3 degrees to the plane across the axis, the clearing flank at 30. A nut on a bolt in tension
//! presses the bolt's ridge towards the free end, so the load flank is the one that looks to the head: `flanks` is
//! [30, 3] degrees. Ridge P/2 at d2 = d - 0.75 P. Bolt: minor d - 1.735534 P (h3 = 0.867767 P) with the root arc
//! R = 0.12427 P, which the two flanks put exactly at that diameter. Nut: major d, minor D1 = d - 1.5 P, and an axial
//! play a = 0.1 sqrt(P) which sets its pitch diameter to d2 + 2 a / (tan 3 + tan 30) = d2 + 3.1758 a. The crests are
//! flat. No limits are given here (DIN 513-3 was not to be had).
//!
//! Sources, read as search results of 2026-12: bornemann-gewindetechnik.de and micro-components.com charts of DIN
//! 513, plastiform.info "Buttress thread", dajinprecision.com table (ac, R), a text of DIN 513 on scribd.com (a, D2),
//! gewindenormen.com (S 100x12). The list holds the sizes these name.

use super::Table;
use super::trapezoid::{metric_name, written};
use crate::thread::size::{Family, Limits, Shape, Side, Size, Tip};
use num::{Error, Result};

static SIZES: [(f64, f64); 20] = [
    (10.0, 2.0),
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
    (36.0, 6.0),
    (40.0, 7.0),
    (44.0, 7.0),
    (50.0, 8.0),
    (60.0, 9.0),
    (70.0, 10.0),
    (80.0, 10.0),
    (100.0, 12.0),
];

/// The pitches of the standard, in mm.
static PITCHES: [f64; 21] = [
    2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 28.0, 32.0, 36.0, 40.0,
    44.0,
];

fn size(diameter: f64, pitch: f64, starts: u32) -> Size {
    let [load, clearing] = [3.0_f64.to_radians(), 30.0_f64.to_radians()];
    let middle = diameter - 0.75 * pitch;
    let play = 0.1 * pitch.sqrt();
    let outside = Shape {
        major: diameter,
        pitch: middle,
        minor: diameter - 1.735_534 * pitch,
        at_major: Tip::Flat,
        at_minor: Tip::Full(0.124_27 * pitch),
    };
    let inside = Shape {
        major: diameter,
        pitch: middle + 2.0 * play / (load.tan() + clearing.tan()),
        minor: diameter - 1.5 * pitch,
        at_major: Tip::Flat,
        at_minor: Tip::Flat,
    };
    Size {
        family: Family::Buttress,
        standard: "DIN 513",
        name: written("S", diameter, pitch, starts),
        diameter,
        pitch,
        starts,
        flanks: [clearing, load],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(outside),
        inside: Some(inside),
    }
}

fn sizes() -> Vec<Size> {
    SIZES.iter().map(|&(diameter, pitch)| size(diameter, pitch, 1)).collect()
}

fn named(name: &str) -> Option<Result<Size>> {
    let found = metric_name(name, "s")?;
    Some(found.and_then(|(diameter, pitch, starts)| {
        let fits = PITCHES.contains(&pitch) && (10.0..=640.0).contains(&diameter) && diameter > 1.75 * pitch;
        fits.then(|| size(diameter, pitch, starts))
            .ok_or_else(|| Error::refused(format!("{name}: DIN 513 has no buttress thread of this size")))
    }))
}

fn classes(_: &Size, _: Side) -> &'static [&'static str] {
    &[]
}

fn limits(size: &Size, _: Side, _: &str) -> Result<Limits> {
    Err(Error::refused(format!("{}: there are no limits for buttress threads here", size.name)))
}

pub(super) const TABLE: Table = Table { family: Family::Buttress, sizes, named, classes, limits };
