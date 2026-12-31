// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lattices of bars: which bars a cell has, and many cells beside each other.

use crate::Bar;
use num::{Error, Result, Vec3};
use std::collections::HashSet;

/// Which points of a cell the bars join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struts {
    /// The twelve edges of the cell.
    Cubic,
    /// The middle of the cell with its eight corners.
    BodyCentred,
    /// The middle of each side of the cell with the four corners of that side.
    FaceCentred,
    /// The bars of `FaceCentred`, and those between the middles of neighbouring sides: the stiffest for its weight.
    Octet,
}

/// The bars of one cell with a corner in the origin, all with one radius. Bars on the sides of the cell belong to its
/// neighbours as well; [`repeat`] gives each of them once, and for [`bars_everywhere`](crate::bars_everywhere) it does not
/// matter.
///
/// `Argument` for a cell without a size and a radius that is not above 0.
pub fn struts(kind: Struts, cell: Vec3, radius: f64) -> Result<Vec<Bar>> {
    if !(cell.is_finite() && cell.x > 0.0 && cell.y > 0.0 && cell.z > 0.0 && radius.is_finite() && radius > 0.0) {
        return Err(Error::argument("struts: the cell and the radius have to be larger than 0"));
    }
    // Places are counted in half cells. Those of one kind of lattice are told by which of the three numbers are odd.
    let places = || (0..27).map(|i| [i % 3, i / 3 % 3, i / 9]);
    let odd = |place: &[i32; 3]| place.iter().filter(|k| *k % 2 == 1).count();
    let corners = || places().filter(|place| odd(place) == 0);
    let sides = || places().filter(|place| odd(place) == 2);
    let apart = |a: &[i32; 3], b: &[i32; 3]| (0..3).map(|k| (a[k] - b[k]).pow(2)).sum::<i32>();
    let mut pairs: Vec<[[i32; 3]; 2]> = Vec::new();
    match kind {
        Struts::Cubic => {
            pairs.extend(corners().flat_map(|a| corners().filter(move |b| a < *b).map(move |b| [a, b])));
            pairs.retain(|[a, b]| apart(a, b) == 4);
        }
        Struts::BodyCentred => pairs.extend(corners().map(|a| [a, [1, 1, 1]])),
        Struts::FaceCentred | Struts::Octet => {
            pairs.extend(sides().flat_map(|a| corners().map(move |b| [b, a])));
            if kind == Struts::Octet {
                pairs.extend(sides().flat_map(|a| sides().filter(move |b| a < *b).map(move |b| [a, b])));
            }
            pairs.retain(|[a, b]| apart(a, b) == 2);
        }
    }
    let at = |[x, y, z]: [i32; 3]| {
        Vec3::new(f64::from(x) * cell.x / 2.0, f64::from(y) * cell.y / 2.0, f64::from(z) * cell.z / 2.0)
    };
    Ok(pairs.into_iter().map(|[a, b]| Bar { from: at(a), to: at(b), radius: [radius; 2] }).collect())
}

/// The bars of a cell and of its copies, `count` along each axis, beside each other from the origin on. A bar that several
/// cells share comes once. As a list the bars can be changed one by one before they go into [`bars`](crate::bars()): other
/// radii by the place, other ends, some left out.
///
/// `Argument` for a cell without a size, a count of 0 and a bar that is no number; `Limit` for more than ten million
/// bars. No bars give no bars.
pub fn repeat(bars: &[Bar], cell: Vec3, count: [u32; 3]) -> Result<Vec<Bar>> {
    if !(cell.is_finite() && cell.x > 0.0 && cell.y > 0.0 && cell.z > 0.0) || count.contains(&0) {
        return Err(Error::argument("bars again and again: the cell and the counts have to be larger than 0"));
    }
    if bars.iter().any(|bar| !(bar.from.is_finite() && bar.to.is_finite() && bar.radius.iter().all(|r| r.is_finite())))
    {
        return Err(Error::argument("bars again and again: a bar whose ends or radii are no numbers"));
    }
    if bars.is_empty() {
        return Ok(Vec::new());
    }
    if count.iter().map(|count| f64::from(*count)).product::<f64>() * bars.len() as f64 > 1e7 {
        return Err(Error::limit("bars again and again: more than ten million"));
    }
    // The same place comes out with other last digits from another cell.
    let close = 1e-7 * cell.x.min(cell.y).min(cell.z);
    let key = |p: Vec3| [p.x, p.y, p.z].map(|k| (k / close).round() as i64);
    let mut seen = HashSet::new();
    let mut made = Vec::new();
    for number in (0..count[2]).flat_map(|z| (0..count[1]).flat_map(move |y| (0..count[0]).map(move |x| [x, y, z]))) {
        let [x, y, z] = number.map(f64::from);
        let by = Vec3::new(x * cell.x, y * cell.y, z * cell.z);
        for bar in bars {
            let moved = Bar { from: bar.from + by, to: bar.to + by, ..*bar };
            let mut ends = [(key(moved.from), bar.radius[0].to_bits()), (key(moved.to), bar.radius[1].to_bits())];
            ends.sort_unstable();
            if seen.insert(ends) {
                made.push(moved);
            }
        }
    }
    Ok(made)
}
