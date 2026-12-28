// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lantern of wire rings: a rivet holds two rings wherever they cross.

use crate::draw::{circle, level, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::{Curve, Segment, crossing::curve_and_curve},
    solid::{sphere, torus},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "wire_lantern",
    name: "Lantern of wire rings",
    about: "Rings of wire, all of the same size and tilted in different directions, make a ball around a lamp. Two such \
            rings always cross in two places. There the rivets go, and nobody has to say where: the crossing is found.",
    look_at: "Count the rivets: two for every pair of rings. Change the number of rings or their tilt, and every rivet \
              moves to the new crossing.",
    variants: &["two curves"],
    settings: &[
        Setting::count("rings", "Rings", 6, 3, 8),
        Setting::angle("tilt", "Tilt of the rings", 55.0, 35.0, 70.0),
        Setting::length("radius", "Radius of the ball", 80.0, 70.0, 95.0),
    ],
    build,
};

/// Thickness of the wire and of a rivet.
const WIRE: f64 = 4.5;
const RIVET: f64 = 11.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rings, tilt) = (values.count("rings")?, values.angle("tilt")?);
    let radius = values.number("radius")?;
    let middle = Vec3::Z * (radius + 45.0);

    stage.step("Rings", "Each ring leans by the same angle, turned on by the same step around the upright axis.");
    let normal = |k: u32| {
        let turn = TAU * f64::from(k) / f64::from(rings);
        Vec3::new(tilt.sin() * turn.cos(), tilt.sin() * turn.sin(), tilt.cos())
    };
    let mut curves = Vec::new();
    for k in 0..rings {
        let frame = Frame::around(middle, normal(k)).ok_or_else(|| Error::broken("a ring without a plane"))?;
        let ring = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
        // A round wire along a circle is a ring of round section.
        let axis = Axis { origin: middle, direction: normal(k) };
        let body = torus(&mut stage.shapes, &axis, radius, WIRE / 2.0)?;
        stage.show(format!("Ring {}", k + 1), Look::Black, body)?;
        curves.push(ring);
    }

    stage.step("Crossings", "Every pair of rings is searched for the places that both have.");
    let mut places: Vec<Vec3> = Vec::new();
    let mut worst = 0.0f64;
    for one in 0..rings {
        for two in one + 1..rings {
            let found = curve_and_curve(&curves[one as usize], &curves[two as usize]).map_err(Error::refused)?;
            // Both rings lie on the ball and in their planes: they meet where the planes cut each other.
            let along = normal(one).cross(normal(two));
            let along = along * (radius / along.length());
            for meeting in &found.places {
                let off = meeting.point - middle;
                worst = worst.max((off - along).length().min((off + along).length()));
                if places.iter().all(|place| (*place - meeting.point).length() > 1e-6) {
                    places.push(meeting.point);
                }
            }
        }
    }
    stage.proof("Crossings found", places.len() as f64, "", f64::from(rings * (rings - 1)));
    stage.proof("Farthest from the place by the formula, plus 1", 1.0 + worst, "mm", 1.0);

    stage.step("Rivets", "A brass ball at every crossing.");
    for (k, place) in places.iter().enumerate() {
        let body = sphere(&mut stage.shapes, *place, RIVET / 2.0)?;
        stage.show(format!("Rivet {}", k + 1), Look::Brass, body)?;
    }

    stage.step("Lamp and foot", "A glowing ball in the middle on a stem, and a heavy ring that it stands on.");
    let body = sphere(&mut stage.shapes, middle, radius * 0.3)?;
    stage.show("Lamp", Look::Yellow, body)?;
    let body = rod(&mut stage.shapes, Vec3::ZERO, middle - Vec3::Z * (radius * 0.3 - 1.0), 5.0)?;
    stage.show("Stem", Look::Steel, body)?;
    let foot = [circle(Vec3::ZERO, radius * 0.6), round_hole(Vec3::ZERO, 5.0)];
    let body = raise(&mut stage.shapes, &level(-10.0), &foot, 10.0)?;
    stage.show("Foot", Look::Wood, body)
}
