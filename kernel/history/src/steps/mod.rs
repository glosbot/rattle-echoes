// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The steps of this crate. Each asks for its settings by their keys and says what it calls the faces that it makes.
//!
//! What is not here a program brings along as a step of its own, see [`custom`](crate::custom): the function of such a step
//! calls the crates of the kernel just as these do.

mod bodies;
mod copies;
mod edges;
mod faces;
mod holes;
mod places;
mod sketches;
mod solids;
mod values;

use crate::Operation;

/// All of them.
pub(crate) fn all() -> Vec<Operation> {
    let mut all = Vec::new();
    all.extend(sketches::all());
    all.extend(solids::all());
    all.extend(bodies::all());
    all.extend(copies::all());
    all.extend(edges::all());
    all.extend(faces::all());
    all.extend(holes::all());
    all.extend(values::all());
    all.extend(crate::linked::all());
    all
}
