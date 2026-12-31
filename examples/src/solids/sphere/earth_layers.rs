// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A globe that is cut open and shows what lies inside. Its skin consists of the climate zones, each a zone of a ball.

use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, cut, join, measure,
    solid::{End, cone, sphere, sphere_part},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "earth_layers",
    name: "Globe cut open",
    about: "A model of the earth with a slice left out. Mantle and outer core are slices of a ball by an angle, each \
            hollowed out by the next. The skin is made of five zones between parallel planes: two of them are caps.",
    look_at: "The opening runs from pole to pole and shows the inner core as a whole ball. Make it wider, or move the \
              polar circle and the tropic and watch the zones.",
    variants: &["a slice or a zone of it"],
    settings: &[
        Setting::angle("opening", "Angle of the opening", 100.0, 30.0, 180.0),
        Setting::angle("tropic", "Latitude of the tropic", 23.4, 10.0, 40.0),
        Setting::angle("polar", "Latitude of the polar circle", 66.6, 50.0, 80.0),
        Setting::angle("tilt", "Tilt of the axis", 23.4, 0.0, 30.0),
    ],
    build,
};

/// Radii: the skin (drawn thicker than it is), the mantle, the outer and the inner core.
const SKIN: f64 = 40.0;
const MANTLE: f64 = 37.6;
const CORE: f64 = 21.8;
const HEART: f64 = 7.7;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let angle = TAU - values.angle("opening")?;
    let (tropic, polar) = (values.angle("tropic")?, values.angle("polar")?);
    let tilt = values.angle("tilt")?;
    // The axis leans to the right. The slices begin and end beside the direction from which one looks.
    let axis = Vec3::new(tilt.sin(), 0.0, tilt.cos());
    let ahead = -62f64.to_radians() + (TAU - angle) / 2.0;
    let place = Frame::new(Vec3::ZERO, axis, Vec3::new(ahead.cos(), ahead.sin(), 0.0));
    let place = place.ok_or_else(|| Error::argument("no axis"))?;

    stage.step(
        "Balls inside",
        format!("Slices over {:.0} degrees; each one is hollowed out by the next.", angle.to_degrees()),
    );
    let heart = sphere(&mut stage.shapes, Vec3::ZERO, HEART)?;
    let core = sphere_part(&mut stage.shapes, &place, CORE, [-CORE, CORE], angle)?;
    let mantle = sphere_part(&mut stage.shapes, &place, MANTLE, [-MANTLE, MANTLE], angle)?;
    stage.before("Slice for the mantle, still solid", mantle.clone())?;
    let hollow = cut(&stage.shapes, &mantle, &[&core])?;
    let volume = measure(&stage.shapes, &hollow)?.volume;
    stage.proof("Mantle", volume, "mm³", angle * 2.0 / 3.0 * (MANTLE.powi(3) - CORE.powi(3)));
    stage.show("Mantle", Look::Red, hollow)?;
    let outer = cut(&stage.shapes, &core, &[&heart])?;
    stage.show("Outer core", Look::Yellow, outer)?;
    stage.show("Inner core", Look::White, heart)?;

    stage.step("Zones", "The skin between the parallel circles, from the south pole to the north pole.");
    let (low, high) = (SKIN * tropic.sin(), SKIN * polar.sin());
    let zones = [
        ("Southern ice", Look::White, -SKIN, -high),
        ("Southern temperate zone", Look::Blue, -high, -low),
        ("Tropics", Look::Green, -low, low),
        ("Northern temperate zone", Look::Blue, low, high),
        ("Northern ice", Look::White, high, SKIN),
    ];
    for (name, look, from, to) in zones {
        let zone = sphere_part(&mut stage.shapes, &place, SKIN, [from, to], angle)?;
        let zone = cut(&stage.shapes, &zone, &[&mantle])?;
        if name == "Tropics" {
            // Within the heights of the ball inside, a zone of a hollow ball has the same cross-section everywhere.
            let formula = angle / 2.0 * (SKIN * SKIN - MANTLE * MANTLE) * (to - from);
            let volume = measure(&stage.shapes, &zone)?.volume;
            stage.proof("Skin of the tropics", volume, "mm³", formula);
        }
        stage.show(name, look, zone)?;
    }
    stage.step("Stand", "A cup that the ball lies in, on a foot that is a cap of a ball.");
    let ground = Frame { origin: Vec3::Z * -108.0, ..Frame::WORLD };
    let cap = sphere_part(&mut stage.shapes, &ground, 76.0, [54.4, 76.0], TAU)?;
    let low = End { centre: Vec3::Z * -43.0, radius: 4.0 };
    let cup = cone(&mut stage.shapes, low, End { centre: Vec3::Z * -35.0, radius: 17.0 })?;
    let post = rod(&mut stage.shapes, Vec3::Z * -38.0, Vec3::Z * -52.0, 4.0)?;
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, SKIN)?;
    let stand = join(&stage.shapes, &[&cap, &cup, &post])?;
    let stand = cut(&stage.shapes, &stand, &[&ball])?;
    stage.show("Stand", Look::Wood, stand)
}
