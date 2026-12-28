// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points, vectors, matrices, signs without rounding errors, and the error type of the kernel. Lengths are in
//! millimetres, angles in radians.

mod digits;
mod error;
pub mod functions;
mod matrix;
mod sign;
mod solve;
mod vector;

pub use digits::{add, sum_of_products};
pub use error::{Error, Fault, Result};
pub use matrix::Matrix;
pub use sign::{side_of_line, side_of_plane, sign_of_sum};
pub use solve::{root, root_of_system, solve};
pub use vector::{Vec2, Vec3};
