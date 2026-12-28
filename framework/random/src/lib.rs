// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Random numbers that are the same as those of Python and of numpy for the same seed.
//!
//! A program that was moved from Python to Rust, and that draws the places of its holes or the tilt of its lenses from
//! `random.Random(seed)`, needs exactly the numbers it had. [`Random`] gives them: the generator, the seed and every
//! function draw as often and in the same order as in CPython 3.11. [`Pcg64`] does the same for
//! `numpy.random.default_rng(seed)`, compared with numpy 2.4.6.
//!
//! They are not for secrets: whoever sees 624 numbers of `Random` in a row can work out all that follow.

mod draw;
mod pcg64;
mod twister;

pub use draw::Random;
pub use pcg64::Pcg64;
