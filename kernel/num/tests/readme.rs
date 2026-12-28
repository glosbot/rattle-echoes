// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The example in README.md.

use num::{Vec2, side_of_line};
use std::cmp::Ordering;

#[test]
fn the_example_is_true() {
    let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0));
    assert_eq!(side_of_line(a, b, Vec2::new(0.3, 0.1 + 0.2)), Ordering::Greater);
}
