// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wedges, pyramids, elliptical cones, half spaces, and slices of round bodies: against OpenCascade, OpenSCAD and
//! formulas (the cases `basic-bodies_*` of `kernel/cases/judged`), and by a second way to build the same body.

mod against;
mod joined;
#[path = "../../../cases/judged.rs"]
mod judged;
mod limits;
#[path = "../../../cases/ours.rs"]
mod ours;
