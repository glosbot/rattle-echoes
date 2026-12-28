// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A swim ring on water: its crosses show that the outside bends like a ball and the inside like a saddle.

use super::cross::{arms, reach};
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Result, Vec3,
    solid::{sphere, torus},
    surface::{Surface, patches::bend},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "swim_ring",
    name: "Swim ring with its bends marked",
    about: "A swim ring floats on water. The operation is asked at places all over it how it bends. Red arms run round \
            the tube, which bends the same everywhere. The other arms run along the ring: blue where it bends the same \
            way as the tube, yellow on the inner side, where it bends the other way, like a saddle.",
    look_at: "On top the arms along the ring are straight and long: the ring does not bend there in that direction. \
              Outside they are blue, inside yellow. Make the tube thicker, or the whole ring wider, and watch the arms.",
    variants: &["curvature at a point"],
    settings: &[
        Setting::length("tube", "Radius of the tube", 32.0, 22.0, 40.0),
        Setting::length("ring", "Radius of the ring, to the middle of the tube", 95.0, 80.0, 125.0),
        Setting::count("around", "Places around the ring", 10, 6, 12),
    ],
    build,
};

/// Where the crosses stand around the tube, in degrees from its outer side.
const TILTS: [f64; 4] = [0.0, 50.0, 90.0, 140.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tube, ring, around) = (values.number("tube")?, values.number("ring")?, values.count("around")?);

    stage.step("Ring", format!("A ring of {ring} mm radius with a tube of {tube} mm radius."));
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let body = torus(&mut stage.shapes, &axis, ring, tube)?;
    stage.show("Swim ring", Look::White, body)?;
    let water = rod(&mut stage.shapes, Vec3::Z * (-tube - 12.0), Vec3::Z * (-tube - 0.5), 185.0)?;
    stage.show("Water", Look::Clear, water)?;

    stage.step("How it bends", "At each place the two main curvatures and their directions are asked for.");
    let surface = Surface::Torus { frame: Frame::WORLD, major: ring, minor: tube };
    let (mut round, mut same, mut other, mut dots) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..around {
        for (row, degrees) in TILTS.into_iter().enumerate() {
            let tilt = degrees.to_radians();
            // Every second row stands half a step on, so that the crosses do not crowd each other.
            let turn = TAU * (f64::from(k) + 0.5 * (row % 2) as f64) / f64::from(around);
            let here = bend(&surface, turn, tilt)?;
            // Round the tube the radius is that of the tube; along the ring, the way to the axis along the normal.
            let along = -tilt.cos() / (ring + tube * tilt.cos());
            if k == 0 {
                let pair = [-1.0 / tube, along];
                let (low, high) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                stage.proof(format!("Smallest curvature at {degrees} degrees"), here.least, "1/mm", low);
                stage.proof(format!("Largest curvature at {degrees} degrees"), here.most, "1/mm", high);
            }
            for (number, curvature) in [here.least, here.most].into_iter().enumerate() {
                let long = reach(curvature, 8.0, 17.0, 32.0);
                let pair = arms(&mut stage.shapes, &here, number, 1.0, 3.0, long, 2.2)?;
                if (curvature + 1.0 / tube).abs() < 1e-9 {
                    round.extend(pair)
                } else if curvature > 1e-9 {
                    other.extend(pair)
                } else {
                    same.extend(pair)
                }
            }
            dots.push(sphere(&mut stage.shapes, here.point + here.normal, 3.4)?);
        }
    }
    stage.show("Arms round the tube", Look::Red, together(&round)?)?;
    stage.show("Arms along the ring", Look::Blue, together(&same)?)?;
    stage.show("Arms that bend the other way", Look::Yellow, together(&other)?)?;
    stage.show("Places asked", Look::Black, together(&dots)?)?;
    Ok(())
}
