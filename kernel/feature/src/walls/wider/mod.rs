// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lets a surface body go on beyond free edges of its border.
//!
//! Every place of such an edge goes ahead, square to the edge: `front` knows from where and in which direction. Then
//! there are two ways:
//! - `grow` stays on the surfaces: the place walks on the surface of its face without turning (`walk`), and the face
//!   becomes larger. The edges that end at the growing one go on as well, and new corners are where they meet.
//! - `ahead` goes straight: beside each edge comes a new face of straight lines (`ribbon`).

mod ahead;
mod front;
mod grow;
mod until;
mod walk;

pub(crate) use ahead::ahead;
pub(crate) use grow::grow;
pub(crate) use until::Reach;

/// A step, in millimetres, that tells the direction of a curve.
const STEP: f64 = 1e-3;
