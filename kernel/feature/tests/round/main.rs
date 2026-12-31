// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings asked for by faces, by a rule and for whole bodies, against numbers worked out by hand.

mod all;
mod between;
mod chord;
mod faults;
mod full;
mod part;
#[path = "../edges/parts.rs"]
#[allow(dead_code)]
mod parts;
mod rules;
