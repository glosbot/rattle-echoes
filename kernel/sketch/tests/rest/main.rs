// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What nobody had proved of sketches: lines and arcs off the plane, control and NURBS curves, open offsets.

mod judged_curves;
mod offsets;
mod planes;

#[path = "../../../cases/judged.rs"]
mod judged;
#[path = "../offset_rows/mod.rs"]
mod offset_rows;
#[path = "../../../cases/ours.rs"]
mod ours;
#[path = "../../../geom/tests/curves_told/mod.rs"]
mod told;
