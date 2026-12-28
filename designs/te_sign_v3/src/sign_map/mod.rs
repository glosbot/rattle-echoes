// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The map of the sign: its 73 strokes as sketches in the plane XY, for cutting and for review. It has no bodies.
//!
//! - `drawing`: the strokes in full size, and in a second sketch the size of the sign with its two dimensions. The two are
//!   apart, so that the first can be exported clean.
//! - `sheet`: the page of the build book, with the number of each stroke, dimensions, scale and title block
//! - `labels`: where on that page the numbers stand
//! - `feet`: lengths as they are written in feet and inches

mod drawing;
mod feet;
mod labels;
mod sheet;

pub use drawing::{Notes, draw};
