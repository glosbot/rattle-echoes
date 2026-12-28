// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Threads of bottles and caps: GPI/SPI 400 (18-400), PCO 1810 and 1881, German glass threads GL (DIN 168-1).
//!
//! No size is held yet. A `Size` needs the shape of the ridge (its width at the pitch diameter, the flank angles and
//! the radii), and no source for it was to be had; diameters alone would make a wrong body. What the sources do
//! confirm, for whoever adds the ridge (micro-components.com and gewindebohrer.de charts of DIN 168-1, read as search
//! results of 2026-12): bolt major and minor, largest and smallest, then pitch, in mm: GL 14 14.00/13.60,
//! 12.32/11.92, 2.5; GL 18 18.00/17.50, 15.98/15.48, 3; GL 25 25.00/24.50, 22.98/22.48, 3; GL 32 32.00/31.30,
//! 29.30/28.60, 4; GL 45 45.00/44.30, 42.30/41.60, 4. The sources disagree on the flank angles. PCO 1881 has a pitch of
//! 2.7 mm; its root diameter is given differently. Of GPI 400 only single diameters were found.

use super::Table;
use crate::thread::size::{Family, Limits, Side, Size};
use num::{Error, Result};

fn sizes() -> Vec<Size> {
    Vec::new()
}

/// Whether a name is of a bottle thread: `gl45`, `pco1881`, `28-400`, `sp28-400`.
fn is_bottle(name: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let finish = name.strip_prefix("gpi").or_else(|| name.strip_prefix("spi")).unwrap_or(name);
    let finish = finish.strip_prefix("sp").unwrap_or(finish);
    name.strip_prefix("gl").is_some_and(number)
        || name.strip_prefix("pco").map(|rest| rest.trim_start_matches('-')).is_some_and(number)
        || finish.strip_suffix("-400").is_some_and(number)
}

fn named(name: &str) -> Option<Result<Size>> {
    is_bottle(name).then(|| Err(Error::missing(&format!("the ridge of the bottle thread {name}"), "feature")))
}

fn classes(_: &Size, _: Side) -> &'static [&'static str] {
    &[]
}

fn limits(size: &Size, _: Side, _: &str) -> Result<Limits> {
    Err(Error::missing(&format!("the limits of {}", size.name), "feature"))
}

pub(super) const TABLE: Table = Table { family: Family::Bottle, sizes, named, classes, limits };
