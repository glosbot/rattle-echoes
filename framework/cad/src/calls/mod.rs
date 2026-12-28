// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Fusion's interface as the designs see it: thin types over the names of `fusion::table`. They hold no geometry and
//! decide nothing. Every call goes through one door, `Host`, so that a test can answer in place of Fusion.
//!
//! Lengths are in centimetres and angles in radians, as in Fusion. `mm` turns millimetres into centimetres.

mod application;
mod arrange;
mod body;
mod component;
mod construction;
mod edge;
mod exchange;
mod feature;
mod host;
mod look;
mod measure;
mod parameter;
mod pass;
mod plain;
mod product;
mod sketch;
mod sketch_curve;
mod sketch_rule;
mod sketch_text;
mod skin;
mod solid;
mod temporary;
mod thing;

pub use application::*;
pub use arrange::*;
pub use body::*;
pub use component::*;
pub use construction::*;
pub use edge::*;
pub use exchange::*;
pub use feature::*;
pub use host::{Ask, Host, How, answer};
pub use look::*;
pub use measure::*;
pub use parameter::*;
pub use pass::{Answer, Pass};
pub use plain::*;
pub use product::*;
pub use sketch::*;
pub use sketch_curve::*;
pub use sketch_rule::*;
pub use sketch_text::*;
pub use skin::*;
pub use solid::*;
pub use temporary::*;
pub use thing::{Class, Thing};
pub(crate) use thing::{classes, how, name, names};
