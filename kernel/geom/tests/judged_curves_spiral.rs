// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat spirals, against `cases/judged/curves_spiral.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, told, vec};
use geom::{Frame, Helix};
use std::f64::consts::FRAC_PI_2;

/// The helix of a case.
fn build(case: &judged::Case) -> num::Result<Helix> {
    let frame = Frame::new(vec(case.three("origin")), vec(case.three("axis")), vec(case.three("along")));
    let frame = frame.expect("the axis and the direction of the start are at right angles enough");
    let (radius, turns) = (case.number("radius"), case.number("turns"));
    let helix = Helix::spiral(frame, radius, case.two("pitch"), turns)?;
    Ok(if case.word("left") == "1" { helix.other_hand() } else { helix })
}

#[test]
fn curves_spiral() {
    judged::compare("curves_spiral", |case| {
        let helix = build(case)?;
        let mut ours = told(&helix.segment(1e-7)?, case.number("count") as usize)?;
        // The length that the helix says itself, and the point at the angle of a quarter turn
        ours.values.push(("said".into(), [helix.length(0.0, helix.end())].to_vec()));
        ours.values.push(("quarter".into(), list(helix.point(FRAC_PI_2.min(helix.end() / 2.0)))));
        Ok::<_, num::Error>(ours)
    });
}

// OpenCascade has no spiral of its own: a spline through points accepts a radius on the far side of the centre and a
// pitch that turns around, so these are no judged cases.
#[test]
fn what_is_no_spiral() {
    let spiral = |radius, pitch, turns| Helix::spiral(Frame::WORLD, radius, pitch, turns);
    assert!(spiral(5.0, [-3.0, -3.0], 2.0).is_err(), "past the centre");
    assert!(spiral(5.0, [-2.0, 2.0], 2.0).is_err(), "a pitch that changes its sign");
    assert!(spiral(5.0, [1.0, 1.0], -1.0).is_err(), "turns below zero");
}
