// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bends flat sheet into flanges, hems and corners, and unfolds it again into its flat pattern.

mod bands;
mod bridge;
mod build;
mod contour;
mod convert;
mod corner;
mod cut;
mod flange;
mod flat;
mod fold;
mod form;
mod hem;
mod loft;
mod part;
mod pattern;
mod punch;
mod rip;
mod roll;
mod rule;

pub use contour::Contour;
pub use convert::wall_thickness;
pub use corner::{Corner, CornerRelief};
pub use flange::{Chain, Datum, Edge, Extent, Flange, Leg, Position};
pub use fold::{Fold, FoldLine, Jog};
pub use form::{Form, FormKind};
pub use hem::{Hem, HemPlace};
pub use loft::{LoftStyle, LoftedFlange};
pub use part::{Bend, Panel, Sheet};
pub use pattern::{BendLine, FlatPattern, Mark};
pub use punch::{Punch, rows};
pub use rip::{rip_between, rip_edge, rip_face};
pub use rule::{Allowance, BendTable, Relief, ReliefShape, Rule, TEAR, TableKind};
