// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The published sizes of threads and their limits, one file for each family. What a table holds and what is computed,
//! and from which standard, stands in the comment of its file.

mod acme;
mod bottle;
mod buttress;
mod metric;
mod pipe;
mod round;
mod square;
mod trapezoid;
mod unified;

pub use pipe::gauge;

use super::size::{Family, Limits, Side, Size};
use num::{Error, Result};

/// What a file of a family offers.
struct Table {
    family: Family,
    /// All sizes of the table, from the smallest to the largest.
    sizes: fn() -> Vec<Size>,
    /// The size that a name on a drawing means, also one that the table lacks but the standard allows. `None` when the
    /// name belongs to another family. The class is cut off before.
    named: fn(&str) -> Option<Result<Size>>,
    /// The classes, the usual one first. Empty when no standard gives limits.
    classes: fn(&Size, Side) -> &'static [&'static str],
    /// The limits of one of these classes.
    limits: fn(&Size, Side, &str) -> Result<Limits>,
}

static TABLES: [Table; 10] = [
    metric::TABLE,
    unified::TABLE,
    pipe::TABLE,
    pipe::TAPERED,
    trapezoid::TABLE,
    acme::TABLE,
    buttress::TABLE,
    square::TABLE,
    round::TABLE,
    bottle::TABLE,
];

fn table(family: Family) -> Result<&'static Table> {
    TABLES.iter().find(|table| table.family == family).ok_or_else(|| Error::missing("this table of threads", "feature"))
}

/// All sizes of a family, from the smallest to the largest.
pub fn sizes(family: Family) -> Result<Vec<Size>> {
    Ok((table(family)?.sizes)())
}

/// The thread with this name on a drawing, without its class: `M10`, `M10x1`, `1/4-20 UNC`, `G 1/2`, `Tr 40x7`.
/// Spaces and capital letters do not matter.
pub fn find(name: &str) -> Result<Size> {
    let plain: String = name.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    let found = TABLES.iter().find_map(|table| (table.named)(&plain));
    found.unwrap_or_else(|| Err(Error::refused(format!("no table has a thread with the name {name}"))))
}

impl Size {
    /// The classes of tolerance for one side, the usual one first. Empty when no standard gives limits.
    pub fn classes(&self, side: Side) -> &'static [&'static str] {
        table(self.family).map_or(&[], |table| (table.classes)(self, side))
    }

    /// The limits of a class, such as `6g` or `2B`.
    pub fn limits(&self, side: Side, class: &str) -> Result<Limits> {
        if !self.classes(side).contains(&class) {
            return Err(Error::refused(format!("{}: there is no class {class} on that side", self.name)));
        }
        (table(self.family)?.limits)(self, side, class)
    }
}
