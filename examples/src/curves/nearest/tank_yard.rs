// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tank yard: where the room between the tanks, the chimney and its stay wires is smallest.

use crate::draw::{block, dots, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::curve_tools::{Shape, near},
    solid::{sphere, torus},
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tank_yard",
    name: "Room between tanks, chimney and wire",
    about: "Two ball tanks for gas stand beside a chimney that is held by two wires. Before building, one asks where \
            each pair comes closest and whether a person still fits through: ball to ball, ball to chimney and wire to \
            ball.",
    look_at: "Each orange bar is the shortest way between two things. Move the small tank or the chimney and watch the \
              bars swing. Every length is checked against the distance of the middles.",
    variants: &["two curves, curve and surface, two surfaces: all places, exactly"],
    settings: &[
        Setting::length("place", "Small tank along the yard", 70.0, 55.0, 85.0),
        Setting::length("size", "Radius of the small tank", 45.0, 35.0, 48.0),
        Setting::length("chimney", "Chimney from the front", 85.0, 75.0, 110.0),
    ],
    build,
};

/// The big tank, and the chimney's radius and height.
const BIG: (Vec3, f64) = (Vec3::new(-80.0, 0.0, 85.0), 58.0);
const STACK: (f64, f64) = (16.0, 235.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let small = (Vec3::new(values.number("place")?, -30.0, 70.0), values.number("size")?);
    let foot = Vec3::new(0.0, values.number("chimney")?, 0.0);

    stage.step("Yard", "A concrete slab.");
    let body = block(&mut stage.shapes, Vec3::new(-180.0, -95.0, -10.0), Vec3::new(165.0, 135.0, 0.0))?;
    stage.show("Slab", Look::Grey, body)?;

    stage.step("Tanks", "Two balls on six legs each, with a welded seam around the middle.");
    for (name, (centre, radius)) in [("Big", BIG), ("Small", small)] {
        let body = sphere(&mut stage.shapes, centre, radius)?;
        stage.show(format!("{name} tank"), Look::White, body)?;
        let axis = Axis { origin: centre, direction: Vec3::Z };
        let body = torus(&mut stage.shapes, &axis, radius, 2.0)?;
        stage.show(format!("{name} seam"), Look::Steel, body)?;
        let mut legs = Vec::new();
        for k in 0..6 {
            let turn = TAU * f64::from(k) / 6.0 + 0.2;
            // Up to the ball, 35 degrees below its middle.
            let (sin, cos) = (-0.61f64).sin_cos();
            let top = centre + Vec3::new(cos * turn.cos(), cos * turn.sin(), sin) * radius;
            legs.push(rod(&mut stage.shapes, Vec3::new(top.x, top.y, 0.0), top, 4.0)?);
        }
        stage.show(format!("{name} legs"), Look::Steel, together(&legs)?)?;
    }

    stage.step("Chimney", "A tube of 32 mm, 235 mm high, and two wires from its top down to the ground.");
    let top = foot + Vec3::Z * STACK.1;
    let body = rod(&mut stage.shapes, foot, top, STACK.0)?;
    stage.show("Chimney", Look::Red, body)?;
    let under = top - Vec3::Z * 8.0;
    let left = line(under, Vec3::new(-170.0, 105.0, 0.0))?;
    let right = line(under, Vec3::new(150.0, -10.0, 0.0))?;
    let body = wires(&mut stage.shapes, [&left, &right], 3.0)?;
    stage.show("Stay wires", Look::Black, body)?;

    stage.step("Shortest ways", "For each pair the exact nearest places, also where both sides are curved.");
    let ball = |(origin, radius): (Vec3, f64)| Surface::Sphere { frame: Frame { origin, ..Frame::WORLD }, radius };
    let whole = [-PI, PI, -FRAC_PI_2, FRAC_PI_2];
    let (big, little) = (ball(BIG), ball(small));
    let stack = Surface::Cylinder { frame: Frame { origin: foot, ..Frame::WORLD }, radius: STACK.0 };
    let wall = Shape::Surface(&stack, [-PI, PI, 0.0, STACK.1]);
    let flat = |a: Vec3, b: Vec3| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    let direction = (right.end_point() - under).unit().ok_or_else(|| Error::broken("a wire without length"))?;
    let pairs = [
        (
            "Big tank to small tank",
            Shape::Surface(&big, whole),
            Shape::Surface(&little, whole),
            (BIG.0 - small.0).length() - BIG.1 - small.1,
        ),
        ("Big tank to chimney", Shape::Surface(&big, whole), wall, flat(BIG.0, foot) - BIG.1 - STACK.0),
        ("Small tank to chimney", Shape::Surface(&little, whole), wall, flat(small.0, foot) - small.1 - STACK.0),
        (
            "Wire to small tank",
            Shape::Curve(&right),
            Shape::Surface(&little, whole),
            (small.0 - under).cross(direction).length() - small.1,
        ),
    ];
    let mut ends = Vec::new();
    for (name, one, two, formula) in pairs {
        let found = near(one, two)?;
        let spot = found.nearest().ok_or_else(|| Error::broken("no nearest places"))?;
        stage.proof(name, spot.distance, "mm", formula);
        let [p, q] = spot.points;
        let body = rod(&mut stage.shapes, p, q, 2.8)?;
        stage.mark(format!("Shortest way, {}", name.to_lowercase()), body)?;
        ends.extend([p, q]);
    }
    let body = dots(&mut stage.shapes, &ends, 10.0)?;
    stage.mark("Nearest places", body)
}
