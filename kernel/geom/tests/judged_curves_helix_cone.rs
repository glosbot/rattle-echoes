// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Helices on a cone, against `cases/judged/curves_helix_cone.txt`.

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
    let helix = Helix::cone(frame, radius, case.number("half").to_radians(), case.two("pitch"), turns)?;
    Ok(if case.word("left") == "1" { helix.other_hand() } else { helix })
}

#[test]
fn curves_helix_cone() {
    judged::compare("curves_helix_cone", |case| {
        let helix = build(case)?;
        let mut ours = told(&helix.segment(1e-7)?, case.number("count") as usize)?;
        // The length that the helix says itself, and the point at the angle of a quarter turn
        ours.values.push(("said".into(), [helix.length(0.0, helix.end())].to_vec()));
        ours.values.push(("quarter".into(), list(helix.point(FRAC_PI_2.min(helix.end() / 2.0)))));
        Ok::<_, num::Error>(ours)
    });
}

// OpenCascade runs a curve through the tip onto the other half of the cone, lets the pitch turn around and takes no
// turns for a curve without a length, so these are no judged cases.
#[test]
fn what_is_no_helix_on_a_cone() {
    let cone = |radius, half: f64, pitch, turns| Helix::cone(Frame::WORLD, radius, half.to_radians(), pitch, turns);
    assert!(cone(5.0, -45.0, [5.0, 5.0], 2.0).is_err(), "past the tip");
    assert!(cone(5.0, 20.0, [-2.0, 2.0], 2.0).is_err(), "a pitch that changes its sign");
    assert!(cone(5.0, 20.0, [2.0, 2.0], 0.0).is_err(), "no turns");
    assert!(cone(0.0, 0.0, [2.0, 2.0], 1.0).is_err(), "nothing but the axis");
}
