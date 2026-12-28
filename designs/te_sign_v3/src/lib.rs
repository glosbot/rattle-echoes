// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lit sign of plywood, 6' 5.7" by 8' 2.8": a back panel with the lights on it, a wall of five boards, a panels base in a
//! groove of the wall, eleven panels of polycarbonate in its rebates, and an opaque top design. What it has to be, and what
//! each setting does, stands in README.md.
//!
//! The sign is made in two halves, A and B, that meet at one seam through all layers, so that each fits on a sheet of 4 by
//! 8 feet. Lengths are in millimetres, with 0,0 at the lower left, x to the right and y up. Z is 0 on the back and grows
//! towards the viewer; `stack` has all heights.
//!
//! The design was first written in Python. Where a comment speaks of the original, it means that version: this one builds the
//! same bodies, and keeps its oddities.
//!
//! - `artwork`, `outline`, `plan`: the drawing, its silhouette, and what was chosen on it
//! - `parameters`, `stack`, `sign`: the settings, the heights, and what all layers of one sign share
//! - `seam`, `trace`, `strokes`, `lattice`, `walls`, `rings`, `dowels`, `screws`: where everything goes, worked out from
//!   numbers alone
//! - `layer`, `body`, `board`, `lumps`, `halving`, `holes`, `labels`: the steps from which every layer is made
//! - `sign_map`, `back_panel`, `ribs`, `outer_wall`, `panels_base`, `front_panel`, `top_design`, `latch_guides`: the layers
//! - `model`, `poses`: the whole sign, and its layers moved apart

mod artwork;
mod back_panel;
mod board;
mod body;
mod dowels;
mod front_panel;
mod halving;
mod holes;
mod labels;
mod latch_guides;
mod lattice;
mod layer;
mod lumps;
mod model;
mod outer_wall;
mod outline;
mod panels_base;
mod parameters;
mod plan;
mod plane;
mod poses;
mod ribs;
mod rings;
mod screws;
mod seam;
mod sign;
mod sign_map;
mod stack;
mod strokes;
mod top_design;
mod trace;
mod walls;

pub use model::TE_SIGN_V3;

/// What was drawn for this sign: its path, as the design asks for it, and its content.
pub const PLAN: (&str, &str) = (plan::FILE, include_str!("../data/te_sign_v3_ribs_panels.json"));
