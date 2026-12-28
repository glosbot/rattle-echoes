// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drawing of the butterfly: its right half as it is meant, its left half crooked.

use echoes_kernel::{
    Vec2,
    sketch::solver::{Shape, Sketch},
};

/// The right half and the left one of everything that has a mirror image.
pub(super) struct Wings {
    pub(super) sketch: Sketch,
    /// Upper edge and outer edge of the upper wing, lower wing, eye spot, hole and feeler; right and left.
    pub(super) curves: [[usize; 2]; 6],
    /// The bead on the upper wing, the joint of the two edges and the bead on the feeler.
    pub(super) beads: [usize; 3],
    pub(super) dots: Vec<usize>,
}

/// The upper edge, the outer edge and the lower wing of the right half, and the feeler.
pub(super) const RIGHT: [[(f64, f64); 4]; 4] = [
    [(4.5, 6.0), (10.0, 34.0), (30.0, 46.0), (40.0, 30.0)],
    [(40.0, 30.0), (46.0, 20.0), (32.0, 1.5), (4.5, 2.0)],
    [(4.5, 0.5), (34.0, 4.0), (34.0, -38.0), (4.5, -12.0)],
    [(2.3, 17.0), (7.0, 24.0), (13.0, 36.0), (21.0, 34.0)],
];

/// The right half as it is meant and the left half as it was drawn: a crooked mirror image.
pub(super) fn rough() -> Wings {
    let mut sketch = Sketch::default();
    let off = |i: usize, k: usize| Vec2::new(((i * 7 + k * 3) % 5) as f64 - 2.0, ((i * 3 + k * 5) % 7) as f64 - 3.0);
    let mut curves = [[0; 2]; 6];
    for (i, places) in RIGHT.iter().enumerate() {
        let index = [0, 1, 2, 5][i];
        for (side, slot) in curves[index].iter_mut().enumerate() {
            let points = places.iter().enumerate().map(|(k, &(x, y))| {
                let place = if side == 0 { Vec2::new(x, y) } else { Vec2::new(-x, y) + off(i, k) * 1.7 };
                sketch.point(place.x, place.y)
            });
            let points = points.collect::<Vec<_>>();
            *slot = sketch.curve(Shape::Control { points, degree: 3, closed: false });
        }
    }
    for (side, x, turn) in [(0, 25.0, 0.6), (1, -21.0, 2.0)] {
        let spot = sketch.point(x, 23.0 + 2.0 * side as f64);
        curves[3][side] =
            sketch.curve(Shape::Ellipse { centre: spot, direction: turn, first: 8.0, second: 5.0, ends: None });
        let hole = sketch.point(x * 0.55, -10.0 + 2.0 * side as f64);
        curves[4][side] = sketch.circle(hole, 4.5 + side as f64);
    }
    let bead = sketch.point(38.0, 10.0);
    let joint = match sketch.curves[curves[0][0]].shape {
        Shape::Control { ref points, .. } => points[3],
        _ => 0,
    };
    let half = sketch.point(10.0, 32.0);
    let dots = [(18.0, -4.5), (21.0, -9.0), (22.0, -13.5), (21.0, -17.0), (17.0, -18.0), (12.0, -16.0)]
        .map(|(x, y)| sketch.point(x, y));
    Wings { sketch, curves, beads: [bead, joint, half], dots: dots.to_vec() }
}
