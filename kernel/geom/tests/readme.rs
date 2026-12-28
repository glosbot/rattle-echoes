// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The example in README.md.

use geom::{DISTANCE, Frame, Surface};
use num::Vec3;
use std::f64::consts::PI;

#[test]
fn the_example_is_true() {
    let pin = Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 };
    let foot = pin.nearest(Vec3::new(8.0, 0.0, 2.0));
    assert_eq!((foot.u, foot.v, foot.distance), (0.0, 2.0, 3.0));

    let half = pin.facets((0.0, PI), (0.0, 10.0), DISTANCE, (&[], &[])).unwrap();
    assert!(half.triangles.len() > 24);
}
