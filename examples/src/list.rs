// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The whole catalog.

use crate::{Example, Group, Operation};

static GROUPS: [Group; 18] = [
    crate::sketch_curves::GROUP,
    crate::sketch_changes::GROUP,
    crate::sketch_rules::GROUP,
    crate::flat_areas::GROUP,
    crate::solids::GROUP,
    crate::edges::GROUP,
    crate::booleans::GROUP,
    crate::faces::GROUP,
    crate::surfaces::GROUP,
    crate::patterns::GROUP,
    crate::curves::GROUP,
    crate::measuring::GROUP,
    crate::views::GROUP,
    crate::meshes::GROUP,
    crate::files::GROUP,
    crate::sheet_metal::GROUP,
    crate::free_forms::GROUP,
    crate::document::GROUP,
];

/// All groups in the order of the list of operations, also operations that nobody has written yet.
pub fn groups() -> &'static [Group] {
    &GROUPS
}

/// All examples, each with its group and its operation.
pub fn examples() -> impl Iterator<Item = (&'static Group, &'static Operation, &'static Example)> {
    let operations = GROUPS.iter().flat_map(|group| group.operations.iter().map(move |operation| (group, operation)));
    operations.flat_map(|(group, operation)| operation.examples.iter().map(move |example| (group, operation, example)))
}

/// The example with this id, as `Operation::id_of` gives it.
pub fn find(id: &str) -> Option<(&'static Group, &'static Operation, &'static Example)> {
    examples().find(|(_, operation, example)| operation.id_of(example) == id)
}
