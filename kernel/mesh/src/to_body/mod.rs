// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Exact bodies from meshes.
//!
//! | wanted | function |
//! | --- | --- |
//! | a flat face for each triangle, neighbours in one plane as one | `flat` |
//! | planes, cylinders, cones, balls and rings with their sizes, exact edges between them | `body` |
//! | the same, and smooth free surfaces over what is left | `body` with `Rest::Laid` |
//! | smooth free surfaces over the whole mesh | `free` |

mod borders;
mod build;
mod charts;
mod curves;
mod field;
mod find;
mod flat;
mod groups;
mod guess;
mod jets;
mod laid;
mod net;
mod parts;
mod planes;
mod recognise;
mod round;
mod settle;
mod small;
mod tidy;

pub use flat::flat;
pub use recognise::{Made, Rest, ToBody, body, free};
