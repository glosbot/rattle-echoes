// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the readers and writers of BREP and IGES have in common.
//!
//! Both formats give a face curves in the u and v of its surface beside those in space, both have surfaces with u and v of
//! their own, and both can hold curves and points that belong to no body.

pub mod base;
pub mod change;
pub mod fit;
pub mod gather;
pub mod lay;
pub mod stitch;
pub mod wave;

use crate::exact::Color;
use geom::Segment;
use num::Vec3;

/// Beyond this nothing is a part any more, and computing with it would give infinite numbers. In millimetres.
pub const FAR: f64 = 1e12;

/// Curves and points that belong to no body.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loose {
    /// In millimetres, in the coordinates of the whole model.
    pub wires: Vec<Wire>,
    /// Single points.
    pub spots: Vec<Spot>,
}

/// Curves that follow each other, or a single one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wire {
    /// Free text, mostly empty.
    pub name: String,
    /// Where the file says one.
    pub color: Option<Color>,
    /// Each begins where the one before ends.
    pub curves: Vec<Segment>,
}

/// A single point.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// Free text, mostly empty.
    pub name: String,
    /// Where the file says one.
    pub color: Option<Color>,
    /// In millimetres.
    pub at: Vec3,
}
