// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sine, exponential and the like, with the same bits in every build.
//!
//! The functions of `f64` with these names come from whatever library the compiler takes: with Rust the C library of the
//! system, with Rattle its own. They differ in the last digit, and so would our results. These here use only `+ - * /`,
//! `sqrt` and `mul_add`, which every processor and library must round to the nearest number.
//!
//! They are Rattle's own functions, but for the arithmetic in `pair`. Rattle's library proves that each of its results is the float nearest to a number
//! within one part in 2^56 of the right value; **our copy is compared with it, not proved.** Each file names its origin,
//! `third_party/` holds the licences.
//!
//! Most functions split their argument into a *mark*, whose value is in a *row* of a table, and a small *rest*, for which
//! a polynomial is enough. A number's *size* is its absolute value. Where 53 bits are too few, a `Double` holds a number
//! as two floats.

mod arc;
mod arcs;
mod cube_roots;
mod exp;
mod ln;
mod pair;
mod powers;
mod quarter_turns;
mod reciprocals;
mod roots;
mod shared;
mod sines;
mod trig;

pub use arc::{acos, asin, atan, atan2};
pub use exp::{cosh, exp, sinh};
pub use ln::ln;
pub use roots::{cbrt, hypot};
pub use trig::{cos, sin, sin_cos, tan};
