// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Square threads, by diameter and pitch: Sq 40x7, with two starts Sq 40x14 P7.
//!
//! No international standard. The customary form: major diameter d, ridge and groove P/2, depth P/2, flanks across the
//! axis, no clearance (who makes a pair adds it), no classes. There is no table of sizes, for want of a source.

use super::Table;
use super::trapezoid::{metric_name, written};
use crate::thread::size::{Family, Limits, Shape, Side, Size, Tip};
use num::{Error, Result};

fn size(diameter: f64, pitch: f64, starts: u32) -> Size {
    let shape = Shape {
        major: diameter,
        pitch: diameter - pitch / 2.0,
        minor: diameter - pitch,
        at_major: Tip::Flat,
        at_minor: Tip::Flat,
    };
    Size {
        family: Family::Square,
        standard: "no standard: the customary square form",
        name: written("Sq", diameter, pitch, starts),
        diameter,
        pitch,
        starts,
        flanks: [0.0; 2],
        ridge: pitch / 2.0,
        taper: 0.0,
        outside: Some(shape),
        inside: Some(shape),
    }
}

fn sizes() -> Vec<Size> {
    Vec::new()
}

fn named(name: &str) -> Option<Result<Size>> {
    let found = metric_name(name, "sq")?;
    Some(found.and_then(|(diameter, pitch, starts)| {
        (diameter > pitch)
            .then(|| size(diameter, pitch, starts))
            .ok_or_else(|| Error::refused(format!("{name}: the diameter has to be larger than the pitch")))
    }))
}

fn classes(_: &Size, _: Side) -> &'static [&'static str] {
    &[]
}

fn limits(size: &Size, _: Side, _: &str) -> Result<Limits> {
    Err(Error::refused(format!("{}: no standard gives limits for square threads", size.name)))
}

pub(super) const TABLE: Table = Table { family: Family::Square, sizes, named, classes, limits };
