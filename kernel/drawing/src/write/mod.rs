// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes a page as a file, and what the writers share: the page is checked and its curves are brought into the few
//! shapes that the formats know.

pub mod dxf;
mod dxf_frame;
pub mod pdf;
pub mod svg;

mod shape;
