// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The example in README.md, word for word.

use num::Vec3;
use sketch::{Curve, CurveKind, Drawing, areas, offset};

#[test]
fn the_example() {
    let mut drawing = Drawing::default();
    let corners =
        [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]].map(|[x, y]| drawing.point(Vec3::new(x, y, 0.0)));
    for i in 0..4 {
        let kind = CurveKind::Line { start: corners[i], end: corners[(i + 1) % 4] };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    }
    let inner = offset(&mut drawing, &[0, 1, 2, 3], Vec3::new(20.0, 10.0, 0.0), 5.0).unwrap();
    assert_eq!(inner, [4, 5, 6, 7]);
    let sizes: Vec<f64> = areas(&drawing).unwrap().iter().map(|area| area.size).collect();
    assert_eq!(sizes, [600.0, 600.0]); // the hole of 30 x 20 and the frame around it
}
