// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which points of an edge stay.

use super::Coarse;
use crate::measure::{nearest_on_line, square};
use num::Vec3;

/// Pieces of an edge that are shorter than this part of the allowed distance say nothing about its direction.
const SHORT: f64 = 0.05;

/// The places in `line` that are needed to draw it, with both ends: so few that no point left out is farther from the
/// line between its neighbours than `coarse` allows, and that no piece bends more.
pub(super) fn needed(line: &[Vec3], coarse: &Coarse) -> Vec<usize> {
    let mut needed = vec![0];
    let mut from = 0;
    // The way of the last piece that is long enough to have one. A closed line comes from its end.
    let is_closed = line.len() > 2 && line[0] == line[line.len() - 1];
    let mut before = if is_closed { way(line, line.len() - 2, coarse) } else { None };
    while from + 1 < line.len() {
        let mut to = from + 1;
        let mut last = way(line, from, coarse).or(before);
        // The bend where this piece begins counts for it, so that the next one does not bend more either.
        let mut bend = turn(before, last);
        while to + 1 < line.len() {
            let next = way(line, to, coarse).or(last);
            bend += turn(last, next);
            if bend > coarse.angle || is_off(&line[from..to + 2], coarse.distance) {
                break;
            }
            last = next;
            to += 1;
        }
        needed.push(to);
        (from, before) = (to, last);
    }
    needed
}

/// The direction of the piece that begins at this point, `None` for one that is too short to tell.
fn way(line: &[Vec3], from: usize, coarse: &Coarse) -> Option<Vec3> {
    let piece = line[from + 1] - line[from];
    if piece.length() > SHORT * coarse.distance { piece.unit() } else { None }
}

/// The angle between two directions, 0 when one is not known.
fn turn(from: Option<Vec3>, to: Option<Vec3>) -> f64 {
    from.zip(to).map_or(0.0, |(from, to)| from.cross(to).length().atan2(from.dot(to)))
}

/// Whether a point of the line is farther from the straight way between its ends than this.
fn is_off(line: &[Vec3], distance: f64) -> bool {
    let (from, to) = (line[0], line[line.len() - 1]);
    line.iter().any(|&point| square(point - nearest_on_line(point, from, to)) > distance * distance)
}
