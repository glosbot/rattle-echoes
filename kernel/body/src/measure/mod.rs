// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Measuring a body beyond `body::measure` and `body::topology`: boxes along any axes, inertia, whether a point is in
//! it, distances and overlaps. These are computed on the triangles, which lie up to 0.002 mm beside a curved surface.
//! `Patch`, `point_on_face`, `apart`, `exact_place`, `values` and `values_between` alone look at the exact surface:
//! places on a face by u and v, the way it looks, the box around it, the smallest distance, whether a point is inside,
//! and what a person reads off one or two things.

mod apart;
mod approach;
mod around;
mod axes;
mod borders;
mod bounds;
mod chain;
mod check;
mod clash;
mod deviation;
mod distance;
mod facet;
mod farthest;
mod ground;
mod guess;
mod near;
mod nearest;
mod net;
mod order;
mod overlap;
mod patch;
mod place;
mod place_in;
mod reach;
mod settle;
mod size;
mod smallest;
mod smooth;
mod spot;
mod stored;
mod trace;
mod tree;
mod values;
mod warranted;
mod within;

pub use apart::{Thing, apart};
pub use bounds::{Bounds, bounds};
pub use clash::{Clash, ClashKind, ClashOptions, clashes};
pub use deviation::{Deviation, deviation};
pub use distance::Gap;
pub use farthest::farthest;
pub use near::{FaceGap, faces_within};
pub use nearest::Nearest;
pub use overlap::Overlap;
pub use patch::Patch;
pub use place::Place;
pub use size::{Inertia, exact_inertia, inertia};
pub use smallest::{
    Ball, Cylinder, Extreme, Least, LeastRound, Proof, Reach, TurnedBox, box_along, smallest_ball, smallest_box,
    smallest_cylinder,
};
pub use spot::point_on_face;
pub use tree::Tree;
pub use values::{Quantity, Value, values, values_between};
pub use warranted::{MainAxis, Mass, Sure, Warranted, warranted, warranted_curves, warranted_faces};
pub use within::exact_place;

pub(crate) use borders::{Borders, borders};
pub(crate) use check::NONE;
pub(crate) use facet::{Amount, sheets};
pub(crate) use ground::Ground;
pub(crate) use nearest::{nearest_on_line, nearest_on_triangle, square};
pub(crate) use net::Net;
pub(crate) use settle::settle;
pub(crate) use size::{base, enclosed};

/// Lengths up to this count as none, in millimetres: the distance at which two surfaces are the same one.
pub const SAME: f64 = 1e-6;
