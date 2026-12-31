// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The parts of plastic housings: ribs, webs, screw bosses, snap hooks, lips with their grooves, rests and grilles.
//!
//! `bands` draws strips of equal width around lines, `fill` keeps those parts of a tool that lie between a line and the
//! body; everything else is built from the two and from the other steps of this crate.

mod bands;
mod boss;
mod fill;
mod foot;
mod grille;
mod lip;
mod rest;
mod rib;
mod snap;
mod web;

pub use boss::{Boss, BossRibs, ScrewBoss, Step, boss, screw_boss};
pub use grille::{Grid, Grille, Opening, grille, openings};
pub use lip::{Lip, groove, lip};
pub use rest::{Rest, rest};
pub use rib::{Rib, RoundRib, rib, round_rib, round_slot, slot};
pub use snap::{Beam, Hook, snap_hook, snap_window};
pub use web::{Web, web};
