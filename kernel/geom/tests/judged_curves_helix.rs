// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Helices on a cylinder, against `cases/judged/curves_helix.txt`.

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
    let helix = match case.word("what") {
        "height" => Helix::of_height(frame, radius, case.number("height"), turns)?,
        _ => Helix::cylinder(frame, radius, case.two("pitch")[0], turns)?,
    };
    Ok(if case.word("left") == "1" { helix.other_hand() } else { helix })
}

#[test]
fn curves_helix() {
    judged::compare("curves_helix", |case| {
        let helix = build(case)?;
        let mut ours = told(&helix.segment(1e-7)?, case.number("count") as usize)?;
        // The length that the helix says itself, and the point at the angle of a quarter turn
        ours.values.push(("said".into(), [helix.length(0.0, helix.end())].to_vec()));
        ours.values.push(("quarter".into(), list(helix.point(FRAC_PI_2.min(helix.end() / 2.0)))));
        Ok::<_, num::Error>(ours)
    });
}

// OpenCascade takes a line in the parameters of a cylinder for any of these, so they are no judged cases.
#[test]
fn what_is_no_helix() {
    let cylinder = |radius, pitch, turns| Helix::cylinder(Frame::WORLD, radius, pitch, turns);
    for (radius, pitch, turns) in [(5.0, 2.0, 0.0), (5.0, 2.0, -1.0), (0.0, 2.0, 1.0), (5.0, f64::NAN, 1.0)] {
        assert!(cylinder(radius, pitch, turns).is_err(), "{radius} {pitch} {turns}");
    }
    assert!(Helix::of_height(Frame::WORLD, 5.0, 10.0, 0.0).is_err(), "a height over no turns");
}
