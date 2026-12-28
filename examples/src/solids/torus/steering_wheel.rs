// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A steering wheel: the rim is a ring, three spokes lead to it from the hub, and a second ring trims the horn button.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone, torus},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "steering_wheel",
    name: "Steering wheel",
    about: "A wheel with a leather rim, tapered spokes and a horn button. The rim is one ring. The spokes are trimmed \
            where they meet it, and a small brass ring lies on the button.",
    look_at: "Sink the hub below the rim and watch the spokes lean. Make the rim thicker, and add spokes.",
    variants: &["whole"],
    settings: &[
        Setting::length("diameter", "Diameter of the rim", 360.0, 320.0, 420.0),
        Setting::length("grip", "Thickness of the rim", 32.0, 24.0, 40.0),
        Setting::count("spokes", "Spokes", 3, 2, 5),
        Setting::length("dish", "Depth of the hub below the rim", 70.0, 30.0, 100.0),
    ],
    build,
};

/// The radius of the hub and of the button on it.
const HUB: f64 = 52.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, grip) = (values.number("diameter")? / 2.0, values.number("grip")? / 2.0);
    let (spokes, dish) = (values.count("spokes")?, values.number("dish")?);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    // The wheel is made lying flat and then stood up towards the driver, who is in front.
    let lean = 40f64.to_radians();
    let tilt = Matrix {
        x: Vec3::X,
        y: Vec3::new(0.0, lean.cos(), lean.sin()),
        z: Vec3::new(0.0, -lean.sin(), lean.cos()),
        origin: Vec3::ZERO,
    };

    stage.step("Rim", format!("A ring of {} mm with a tube of {} mm, wrapped in leather.", 2.0 * radius, 2.0 * grip));
    let rim = torus(&mut stage.shapes, &axis, radius, grip)?;
    let volume = measure(&stage.shapes, &rim)?.volume;
    stage.proof("Volume of the rim", volume, "mm³", 2.0 * PI * PI * radius * grip * grip);
    let area = measure(&stage.shapes, &rim)?.area;
    stage.proof("Leather around the rim", area, "mm²", 4.0 * PI * PI * radius * grip);
    let leather = moved(&mut stage.shapes, &rim, &tilt)?;
    stage.show("Rim", Look::Black, leather)?;

    stage
        .step("Hub and spokes", format!("{spokes} cones from the hub to the middle of the tube, cut off at its skin."));
    let shapes = &mut stage.shapes;
    let hub = up(shapes, -dish - 30.0, -dish + 6.0, HUB, HUB)?;
    let mut pieces = vec![hub];
    for number in 0..spokes {
        let angle = TAU * f64::from(number) / f64::from(spokes) - PI / 2.0 + if spokes == 2 { PI / 2.0 } else { 0.0 };
        let out = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let from = End { centre: out * (HUB - 14.0) - Vec3::Z * (dish + 20.0), radius: 13.0 };
        let to = End { centre: out * radius, radius: 0.7 * grip };
        pieces.push(cone(shapes, from, to)?);
    }
    let star = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    let whole = moved(&mut stage.shapes, &star, &tilt)?;
    stage.before("Spokes before they are cut off", whole)?;
    let knife = moved(&mut stage.shapes, &rim, &tilt)?;
    stage.tool("The rim as a knife", knife)?;
    let star = cut(&stage.shapes, &star, &[&rim])?;
    let star = moved(&mut stage.shapes, &star, &tilt)?;
    stage.show("Hub and spokes", Look::Aluminium, star)?;

    stage.step("Horn button", "A flat cylinder on the hub, and a brass ring that lies on it.");
    let shapes = &mut stage.shapes;
    let button = up(shapes, -dish + 6.0, -dish + 20.0, HUB - 8.0, HUB - 14.0)?;
    let button = moved(shapes, &button, &tilt)?;
    stage.show("Horn button", Look::Red, button)?;
    let trim = torus(&mut stage.shapes, &Axis { origin: Vec3::Z * (-dish + 23.0), direction: Vec3::Z }, 24.0, 3.0)?;
    let trim = moved(&mut stage.shapes, &trim, &tilt)?;
    stage.show("Brass ring", Look::Brass, trim)?;

    stage.step("Column", "The shaft on which the wheel turns, with a collar below the hub.");
    let shapes = &mut stage.shapes;
    let shaft = up(shapes, -dish - 170.0, -dish - 30.0, 22.0, 22.0)?;
    let collar = up(shapes, -dish - 62.0, -dish - 30.0, 32.0, 40.0)?;
    let column = join(shapes, &[&shaft, &collar])?;
    let column = moved(shapes, &column, &tilt)?;
    stage.show("Column", Look::Steel, column)
}

/// A cylinder or cone on the axis of the wheel.
fn up(shapes: &mut Shapes, from: f64, to: f64, low: f64, high: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::Z * from, radius: low }, End { centre: Vec3::Z * to, radius: high })
}
