// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Repairs, changes and joins meshes of triangles that come from files, and makes exact bodies of them.

pub mod even;
pub mod outlines;
pub mod reduce;
pub mod repair;
pub mod smooth;
mod sound;
pub mod to_body;
pub mod unclean;
pub mod wall;

pub(crate) use sound::sound;
