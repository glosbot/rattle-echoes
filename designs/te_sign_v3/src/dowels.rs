// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The wooden dowels that keep the boards of the wall in place while they are glued.
//!
//! A dowel stands in a blind hole in the back panel and goes through every board, the lip too: along the outline it lies in
//! the middle of the lip. Each piece of the wall gets at most three, whatever its length.

use crate::plane::{Point, along, distance};
use crate::rings::length;
use crate::seam::beside;
use crate::stack::{BACK_PANEL_THICKNESS, SEAM_WALL_WIDTH, WALL_WIDTH};
use crate::walls::{HALVES, Piece, line_along};
use cad::python::text;
use cad::{Result, Stop};

/// 1/4".
pub const DIAMETER: f64 = 6.35;

/// The depth of the holes in the back panel. 6 mm of wood stay behind them.
pub const POCKET: f64 = BACK_PANEL_THICKNESS - 6.0;

/// How far the first and the last dowel are from the ends of their piece, clear of the mitred corner.
const FROM_END: f64 = 40.0;

/// The least wood on both sides of a dowel in the lip.
const IN_LIP: f64 = 2.0;

/// Where the dowels stand in half A and in half B of the sign, for a groove of this width. `insides` are points well inside
/// each half.
pub fn places(
    pieces: &[Piece],
    outline: &[Point],
    seam: &[Point],
    insides: [Point; 2],
    groove: f64,
) -> Result<[Vec<Point>; 2]> {
    let from_outside = middle_of_lip(groove)?;
    let mut places = [Vec::new(), Vec::new()];
    for piece in pieces {
        let (half, line) = match piece {
            Piece::Outside { half, sides } => (*half, line_along(outline, sides, from_outside)?),
            Piece::Seam { half } => (*half, beside(seam, SEAM_WALL_WIDTH / 2.0, insides[*half])?),
        };
        places[half].extend(on_piece(&line)?);
    }
    match places.iter().position(Vec::is_empty) {
        Some(half) => Err(Stop::value(format!("dowel_axes: half {} produced no dowel axes", HALVES[half]))),
        None => Ok(places),
    }
}

/// How far the middle of the lip is from the outline.
fn middle_of_lip(groove: f64) -> Result<f64> {
    let lip = WALL_WIDTH - groove;
    let least = DIAMETER + 2.0 * IN_LIP;
    if lip <= least {
        return Err(Stop::value(format!(
            "_dowel_inset_mm: lip band = wall_thk({}) - groove_w({}) = {} mm too narrow for a {} mm dowel with a {} mm \
             margin each side (need > {} mm)",
            text(WALL_WIDTH),
            text(groove),
            text(lip),
            text(DIAMETER),
            text(IN_LIP),
            text(least)
        )));
    }
    Ok(lip / 2.0)
}

/// Near the start, in the middle and near the end of a piece; a short piece gets two or only one.
fn on_piece(line: &[Point]) -> Result<Vec<Point>> {
    let long = length(line);
    if long <= 1e-6 {
        return Err(Stop::value("_dowels_along: zero-length piece centerline"));
    }
    let places = if long >= 2.0 * FROM_END + 100.0 {
        vec![FROM_END, long / 2.0, long - FROM_END]
    } else if long >= 2.0 * FROM_END {
        vec![FROM_END, long - FROM_END]
    } else {
        vec![long / 2.0]
    };
    Ok(places.into_iter().map(|place| at_length(line, place)).collect())
}

/// The point that is this far along an open line.
fn at_length(line: &[Point], place: f64) -> Point {
    let mut passed = 0.0;
    for (index, part) in line.windows(2).enumerate() {
        let step = distance(part[0], part[1]);
        if passed + step >= place - 1e-9 || index + 2 == line.len() {
            let share = if step <= 1e-9 { 0.0 } else { ((place - passed) / step).clamp(0.0, 1.0) };
            return along((part[0], part[1]), share);
        }
        passed += step;
    }
    line[line.len() - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_gets_at_most_three() {
        let on = |long: f64| on_piece(&[(0.0, 0.0), (long, 0.0)]).unwrap();
        assert_eq!(on(500.0), [(40.0, 0.0), (250.0, 0.0), (460.0, 0.0)]);
        assert_eq!(on(90.0), [(40.0, 0.0), (50.0, 0.0)]);
        assert_eq!(on(40.0), [(20.0, 0.0)]);
        assert!(on_piece(&[(1.0, 1.0), (1.0, 1.0)]).is_err());
    }

    #[test]
    fn a_dowel_goes_around_corners() {
        let line = [(0.0, 0.0), (100.0, 0.0), (100.0, 0.0), (100.0, 100.0)];
        assert_eq!(on_piece(&line).unwrap(), [(40.0, 0.0), (100.0, 0.0), (100.0, 60.0)]);
    }

    #[test]
    fn a_dowel_stands_in_the_middle_of_the_lip() {
        assert!((middle_of_lip(20.5).unwrap() - 8.8).abs() < 1e-9);
        assert!(middle_of_lip(28.0).is_err());
        assert!((POCKET - 13.05).abs() < 1e-9);
    }
}
