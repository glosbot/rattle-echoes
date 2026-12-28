// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The places of the screws that hold the top design.

use super::{APART, FROM_LIGHT, FROM_SEAM, KeepOut, Site, TOP_INSET, clear_of};
use crate::plane::Point;
use crate::rings::{length, longest, ring, spread};
use crate::walls::HALVES;
use cad::python::{round, text};
use cad::{Result, Stop};

/// How many there are in each half.
const COUNT: usize = 6;

/// Spreads the screws along the ring, clear of the places where the base screws will stand.
pub(super) fn places(site: &Site, keep_out: &KeepOut, nodes: &[Vec<Point>; 2]) -> Result<[Vec<Point>; 2]> {
    let lines = ring(site.outline, site.seam, site.halves, TOP_INSET)?;
    let half = |half: usize| {
        let line = longest(&lines[half])
            .ok_or_else(|| Stop::value(format!("place_fasteners: half {} has no centerline", HALVES[half])))?;
        let apart = f64::max(APART, length(line) / (COUNT as f64 * 2.0));
        let mut places: Vec<Point> = Vec::new();
        for place in spread(line, candidates(COUNT))? {
            let free = keep_out.reason(half, place).is_none()
                && nodes.iter().all(|nodes| clear_of(place, nodes, APART))
                && clear_of(place, &places, apart);
            if free {
                places.push(place);
            }
            if places.len() == COUNT {
                return Ok(rounded(&places));
            }
        }
        Err(Stop::value(format!(
            "place_fasteners: half {} could only seat {} of {COUNT} fasteners without violating a keep-out (seam>={}, \
             led>={}, dowel>={}, outside panels) — relax a keep-out or reduce the count",
            HALVES[half],
            places.len(),
            text(FROM_SEAM),
            text(FROM_LIGHT),
            text(APART)
        )))
    };
    Ok([half(0)?, half(1)?])
}

/// How many places along the ring are tried for some screws.
pub(super) fn candidates(count: usize) -> usize {
    (count * 8).max(40)
}

/// To a thousandth of a millimetre.
pub(super) fn rounded(places: &[Point]) -> Vec<Point> {
    places.iter().map(|(x, y)| (round(*x, 3), round(*y, 3))).collect()
}
