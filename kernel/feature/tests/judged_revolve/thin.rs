// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Thin walls along an outline.

use crate::{UP, judged::compare, ours, outline::outline};
use body::Shapes;
use feature::{Revolve, revolve_thin};
use geom::Frame;

#[test]
fn thin() {
    compare("revolve_thin", |case| {
        let mut shapes = Shapes::default();
        let borders = [outline(&case.rows("outline"))];
        let end = case.number("angle").to_radians();
        let step = Revolve { place: Frame::WORLD, borders: &borders, axis: UP, start: 0.0, end, solid: true };
        let body = revolve_thin(&mut shapes, &step, case.two("sides"))?;
        ours::body(&shapes, &body)
    });
}
