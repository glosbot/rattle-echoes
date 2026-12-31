// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Proofs of variants that nobody had judged, against `cases/judged/validate-rest-*.txt`.

#[path = "../curves_near_shapes/mod.rs"]
mod curves_near_shapes;
#[path = "../curves_told/mod.rs"]
mod curves_told;
#[path = "../../../cases/judged.rs"]
mod judged;

mod crossing;
mod nurbs;
