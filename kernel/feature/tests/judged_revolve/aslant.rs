// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines in a plane that does not hold the axis.

use crate::{UP, has, judged::compare, ours, outline::outline};
use body::Shapes;
use feature::{Revolve, revolve_aslant};
use geom::Frame;
use num::Vec3;

#[test]
fn aslant() {
    compare("revolve_aslant", |case| {
        let mut shapes = Shapes::default();
        let borders = [outline(&case.rows("outline"))];
        let [origin, x, y] = ["at", "x", "y"].map(|name| case.three(name)).map(|[x, y, z]| Vec3::new(x, y, z));
        let place = Frame { origin, x, y, z: x.cross(y) };
        let [start, end] = case.two("angles").map(f64::to_radians);
        let step = Revolve { place, borders: &borders, axis: UP, start, end, solid: !has(case, "sheet") };
        let body = revolve_aslant(&mut shapes, &step)?;
        ours::body(&shapes, &body)
    });
}
