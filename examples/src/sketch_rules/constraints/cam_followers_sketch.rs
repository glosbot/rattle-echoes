// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drawing of the cam and its followers as made by eye.

use echoes_kernel::sketch::solver::{Shape, Sketch};

pub(super) struct Cam {
    pub(super) sketch: Sketch,
    pub(super) cam: usize,
    /// The flat tappet, the pin and the tape as lines, and the roller.
    pub(super) tappet: usize,
    pub(super) pin: usize,
    pub(super) tape: usize,
    pub(super) roller: usize,
}

pub(super) fn rough() -> Cam {
    let mut sketch = Sketch::default();
    let shaft = sketch.fixed_point(0.0, 0.0);
    let middle = sketch.point(2.0, 6.0);
    let cam = sketch.curve(Shape::Ellipse { centre: middle, direction: 0.8, first: 18.0, second: 14.0, ends: None });
    sketch.line(shaft, middle);
    let ends = [(-17.0, 31.0), (15.0, 27.0), (-28.0, -28.0), (-13.0, -9.0), (-52.0, -44.0), (45.0, -41.0)];
    let [a, b, q, p, s, t] = ends.map(|(x, y)| sketch.point(x, y));
    let tappet = sketch.line(a, b);
    let pin = sketch.line(q, p);
    let tape = sketch.line(s, t);
    let hub = sketch.point(31.0, 3.0);
    let roller = sketch.circle(hub, 5.0);
    Cam { sketch, cam, tappet, pin, tape, roller }
}
