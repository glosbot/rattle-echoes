// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters raised from the faces of a body or cut into them: pushed straight onto it, or bent around a cylinder or cone.

mod straight;
mod wrapped;

use crate::checks::finite;
use num::{Error, Result, Vec3};
use sketch::Area;

pub use straight::{Ends, letters_straight};
pub use wrapped::{Seat, letters_wrapped};

/// How letters stand on a body or go into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relief {
    /// Material is added: the letters stand out of the faces.
    Raised,
    /// Material is taken away: the letters are cut into the faces.
    Cut,
}

/// The lowest height of letters, in millimetres: below it the two faces of a letter could not be told apart.
const LOWEST: f64 = 1e-5;

/// What both ways of lettering ask of their input.
fn asked(areas: &[Area], height: f64) -> Result<()> {
    if !(height >= LOWEST && height.is_finite()) {
        return Err(Error::refused(format!("letters need a height of at least {LOWEST} mm, not {height}")));
    }
    if areas.is_empty() || areas.iter().any(|area| area.borders.is_empty()) {
        return Err(Error::refused("there are no letters: an area is missing or has no border"));
    }
    let pieces = areas.iter().flat_map(|area| area.borders.iter().flatten());
    let sound = |p: Vec3| finite(p);
    if !pieces.map(|(_, piece)| piece).all(|piece| sound(piece.start_point()) && sound(piece.end_point())) {
        return Err(Error::refused("a border of a letter has a point that is not a number"));
    }
    Ok(())
}
