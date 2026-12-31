// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Hems: the edge of a sheet turned over, so that it is stiff and not sharp.

use crate::flange::{Chain, Edge, Extent, Leg, Position};
use crate::flat::NEAR;
use crate::part::Sheet;
use crate::rule::Relief;
use num::{Error, Result};
use std::f64::consts::{FRAC_PI_2, PI};

/// The form of a hem. Lengths and gaps in millimetres; a gap lies between the hem and the face over which it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hem {
    /// Turned back by half a turn and pressed down to a gap. With a gap of 0 the two layers become one solid.
    Flat {
        /// Of the flat leg.
        length: f64,
        /// Between the layers.
        gap: f64,
    },
    /// Turned back by half a turn around a radius, so that a gap of twice the radius stays open.
    Open {
        /// On the inner side.
        radius: f64,
        /// Of the flat leg.
        length: f64,
    },
    /// Rolled up, without a flat leg.
    Rolled {
        /// On the inner side.
        radius: f64,
        /// By how much the sheet turns, in radians: up to nearly a whole turn.
        angle: f64,
    },
    /// Turned back by more than half a turn, so that the leg comes back to the sheet like the side of a drop.
    Teardrop {
        /// Of the round part, on the inner side.
        radius: f64,
        /// Of the flat leg.
        length: f64,
        /// Between the end of the leg and the sheet.
        gap: f64,
    },
    /// A round loop, big enough for a wire or a rope, whose end lies flat on the sheet.
    Rope {
        /// Of the loop, on the inner side.
        radius: f64,
        /// Of the leaning leg between the loop and its foot.
        length: f64,
        /// Of the foot that lies along the sheet.
        foot: f64,
        /// Between the foot and the sheet.
        gap: f64,
    },
    /// Turned over twice, so that the raw edge lies inside.
    Double {
        /// Of the outer flat leg.
        length: f64,
        /// Of the inner flat leg.
        inner: f64,
        /// Between the layers.
        gap: f64,
    },
}

/// Where a hem is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HemPlace {
    /// Over the upper side; otherwise over the underside.
    pub up: bool,
    /// Where the bend begins; hems take `Tangent` to keep the size of the part, or `Adjacent`.
    pub position: Position,
    /// How much of the edge it takes.
    pub extent: Extent,
    /// The cut beside it; the one of the rule when there is none.
    pub relief: Option<Relief>,
    /// By how much the sides of the last leg lean inwards, in radians, so that hems at two neighbouring edges fit.
    pub lean: [f64; 2],
}

impl Default for HemPlace {
    /// Over the upper side along the whole edge, and the part keeps its size.
    fn default() -> HemPlace {
        HemPlace { up: true, position: Position::Tangent, extent: Extent::Full, relief: None, lean: [0.0; 2] }
    }
}

impl Sheet {
    /// The sheet with a hem at an edge.
    ///
    /// Refused: a gap below 0, a leg too short to come back to the sheet, a hem that runs into the sheet or into itself (the
    /// folded body says so), one whose flat pattern would lie on another part.
    pub fn hem(&self, edge: &Edge, hem: &Hem, place: &HemPlace) -> Result<Sheet> {
        let mut legs = hem_legs(hem, self.rule.thickness)?;
        if !place.up {
            legs.iter_mut().for_each(|leg| leg.angle = -leg.angle);
        }
        let HemPlace { position, extent, relief, lean, .. } = *place;
        self.chain(edge, &Chain { legs, position, extent, relief, lean })
    }
}

/// The bends of a hem that turns up.
fn hem_legs(hem: &Hem, t: f64) -> Result<Vec<Leg>> {
    let sound = |sizes: &[f64], gap: f64| {
        if sizes.iter().all(|x| *x > NEAR && x.is_finite()) && gap >= 0.0 && gap.is_finite() {
            Ok(())
        } else {
            Err(Error::refused("the lengths and radii of a hem are above 0, and its gap is not below 0"))
        }
    };
    let leg = |angle: f64, radius: f64, length: f64| Leg { angle, radius, length };
    match *hem {
        Hem::Flat { length, gap } => {
            sound(&[length], gap)?;
            Ok(vec![leg(PI, gap / 2.0, length)])
        }
        Hem::Open { radius, length } => {
            sound(&[radius, length], 0.0)?;
            Ok(vec![leg(PI, radius, length)])
        }
        Hem::Rolled { radius, angle } => {
            sound(&[radius, angle], 0.0)?;
            Ok(vec![leg(angle, radius, 0.0)])
        }
        Hem::Teardrop { radius, length, gap } => {
            sound(&[radius, length], gap)?;
            // How high the end of the leg lies when it leans by `a` towards the sheet
            let height = |a: f64| radius * (1.0 + a.cos()) - length * a.sin();
            let lean = lean(height, gap).ok_or_else(|| {
                Error::refused(format!("a teardrop hem whose leg of {length} mm cannot end {gap} mm above the sheet"))
            })?;
            Ok(vec![leg(PI + lean, radius, length)])
        }
        Hem::Rope { radius, length, foot, gap } => {
            sound(&[radius, length, foot], gap)?;
            // The foot is bent the other way, around the same radius. Its lower side is the outer one there
            let height = |a: f64| radius * (1.0 + a.cos()) - length * a.sin() - (radius + t) * (1.0 - a.cos());
            let lean = lean(height, gap).ok_or_else(|| {
                Error::refused(format!("a rope hem whose leg of {length} mm cannot end {gap} mm above the sheet"))
            })?;
            Ok(vec![leg(PI + lean, radius, length), leg(-lean, radius, foot)])
        }
        Hem::Double { length, inner, gap } => {
            sound(&[length, inner], gap)?;
            Ok(vec![leg(PI, t / 2.0 + gap, length), leg(PI, gap / 2.0, inner)])
        }
    }
}

/// The angle between 0 and a quarter turn at which a height that falls comes down to the gap.
fn lean(height: impl Fn(f64) -> f64, gap: f64) -> Option<f64> {
    let (mut low, mut high) = (0.0, FRAC_PI_2);
    if height(low) <= gap || height(high) > gap {
        return None;
    }
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if height(middle) > gap { low = middle } else { high = middle }
    }
    Some(high)
}
