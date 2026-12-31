// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tests of the private parts of the hull.

use super::{BRIDGE, hull};
use num::Vec2;

#[test]
fn a_square_of_points() {
    let points = [(0.0, 0.0), (2.0, 0.0), (1.0, 0.0), (2.0, 2.0), (0.0, 2.0), (1.0, 1.0)];
    let points = points.map(|(x, y)| Vec2::new(x, y));
    let border = hull(&[], &points).expect("a square");
    assert_eq!(border.len(), 4);
    assert!(border.iter().all(|p| p.0 == BRIDGE));
}
