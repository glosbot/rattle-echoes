// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The tree of a design: the rules one by one, and the example.

#[path = "../../examples/hinged_box.rs"]
mod hinged_box;
mod joint_list;
mod marker;
mod pictures;
mod rules;
mod sketch_rules;
mod snapshots;
mod suppress;
mod temporary;

#[test]
fn the_example_works() {
    hinged_box::main().unwrap();
}
