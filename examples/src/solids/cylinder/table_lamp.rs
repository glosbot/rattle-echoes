// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lamp: foot, stem, socket, bulb and a shade that is one cone taken out of another.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, join, measure,
    solid::{End, cone, sphere},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "table_lamp",
    name: "Table lamp with a cone shade",
    about: "A lamp in which every part is a cylinder or a cone. The shade is a thin cone: a smaller cone taken out of a \
            larger one. The cord of its switch ends in a cone with a tip.",
    look_at: "A quarter of the shade is cut away, so you see the bulb and the three spokes that carry it. Make the shade \
              steep or flat with its two widths.",
    variants: &["cylinder", "cone, with or without a tip"],
    settings: &[
        Setting::length("stem", "Height of the stem", 150.0, 100.0, 220.0),
        Setting::length("low", "Radius of the shade at the bottom", 100.0, 80.0, 130.0),
        Setting::length("high", "Radius of the shade at the top", 55.0, 35.0, 75.0),
        Setting::length("tall", "Height of the shade", 110.0, 80.0, 140.0),
        Setting::switch("open", "Cut a quarter out of the shade", true),
    ],
    build,
};

/// The thickness of the shade.
const WALL: f64 = 2.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let stem = values.number("stem")?;
    let (low, high, tall) = (values.number("low")?, values.number("high")?, values.number("tall")?);

    stage.step("Foot", "A flat cylinder to stand firmly, and a wide cone on it that leads the eye to the stem.");
    let shapes = &mut stage.shapes;
    let plate = up(shapes, 0.0, 10.0, 68.0, 68.0)?;
    let cup = up(shapes, 10.0, 36.0, 60.0, 20.0)?;
    let foot = join(shapes, &[&plate, &cup])?;
    stage.show("Foot", Look::Blue, foot)?;

    stage.step("Stem", format!("A slim cone of {stem} mm, thicker below, with a collar of two cones halfway."));
    let shapes = &mut stage.shapes;
    let top = 36.0 + stem;
    let rod = up(shapes, 36.0, top, 11.0, 7.0)?;
    let middle = 36.0 + stem * 0.45;
    let under = up(shapes, middle - 9.0, middle, 8.0, 17.0)?;
    let over = up(shapes, middle, middle + 9.0, 17.0, 8.0)?;
    let rod = join(shapes, &[&rod, &under, &over])?;
    stage.show("Stem", Look::Brass, rod)?;

    stage.step("Socket and bulb", "A cylinder holds the bulb, which is a ball on a short neck.");
    let shapes = &mut stage.shapes;
    let socket = up(shapes, top, top + 30.0, 14.0, 14.0)?;
    stage.show("Socket", Look::Brass, socket)?;
    let neck = up(&mut stage.shapes, top + 30.0, top + 48.0, 9.0, 12.0)?;
    let glass = sphere(&mut stage.shapes, Vec3::Z * (top + 66.0), 23.0)?;
    let bulb = join(&stage.shapes, &[&neck, &glass])?;
    stage.show("Bulb", Look::Yellow, bulb)?;

    // The shade begins a little below the socket, so that it hides it.
    let bottom = top - 4.0;
    let radius = |z: f64| low + (high - low) * (z - bottom) / tall;
    stage
        .step("Shade", format!("A cone from {low} down to {high} mm, and a second, 2 mm thinner one taken out of it."));
    let shapes = &mut stage.shapes;
    let outer = up(shapes, bottom, bottom + tall, low, high)?;
    let (under, over) = (bottom - 1.0, bottom + tall + 1.0);
    let inner = up(shapes, under, over, radius(under) - WALL, radius(over) - WALL)?;
    stage.before("Shade as a full cone", outer.clone())?;
    stage.tool("Cone that hollows the shade", inner.clone())?;
    let shade = cut(&stage.shapes, &outer, &[&inner])?;
    let volume = measure(&stage.shapes, &shade)?.volume;
    let expected = frustum(tall, low, high) - frustum(tall, low - WALL, high - WALL);
    stage.proof("Cloth in the shade", volume, "mm³", expected);

    stage.step("Spokes", "Three thin cylinders from a ring on the socket carry the shade.");
    let shapes = &mut stage.shapes;
    let level = top + 8.0;
    let ring = up(shapes, level - 4.0, level + 4.0, 18.0, 18.0)?;
    let bore = up(shapes, level - 5.0, level + 5.0, 14.0, 14.0)?;
    let ring = cut(shapes, &ring, &[&bore])?;
    let mut spider = vec![ring];
    for number in 0..3 {
        let angle = 2.0 * PI / 3.0 * f64::from(number) + 0.5;
        let out = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let from = End { centre: Vec3::Z * level + out * 16.0, radius: 2.0 };
        let to = End { centre: Vec3::Z * level + out * (radius(level) - WALL / 2.0), radius: 2.0 };
        spider.push(cone(shapes, from, to)?);
    }
    spider.push(shade);
    let shade = join(&stage.shapes, &spider.iter().collect::<Vec<_>>())?;
    let shade = if values.is_on("open")? {
        let quarter = block(
            &mut stage.shapes,
            Vec3::new(8.0, -300.0, level + 6.0),
            Vec3::new(300.0, -8.0, bottom + tall + 10.0),
        )?;
        cut(&stage.shapes, &shade, &[&quarter])?
    } else {
        shade
    };
    stage.show("Shade", Look::White, shade)?;

    stage.step(
        "Pull switch",
        "A short arm on the socket, a cord as thin as a string, and a cone with a tip at its end.",
    );
    let shapes = &mut stage.shapes;
    // Beside the stem, so that one sees it, and clear of the ring, the spokes and the collar.
    let from = Vec3::new(-32.0, -4.0, top + 18.0);
    let end = from - Vec3::Z * (0.75 * stem);
    let inner = from + Vec3::new(20.0, 3.2, 0.0);
    let outer = from + Vec3::new(-2.0, -0.32, 0.0);
    let arm = cone(shapes, End { centre: inner, radius: 2.0 }, End { centre: outer, radius: 2.0 })?;
    // What would be inside the socket is taken away, so that the arm only touches it.
    let barrel = up(shapes, top, top + 30.0, 14.0, 14.0)?;
    let arm = cut(shapes, &arm, &[&barrel])?;
    let string = cone(shapes, End { centre: from, radius: 0.8 }, End { centre: end, radius: 0.8 })?;
    let bead = cone(shapes, End { centre: end, radius: 5.0 }, End { centre: end - Vec3::Z * 12.0, radius: 0.0 })?;
    let volume = measure(shapes, &bead)?.volume;
    stage.proof("Brass in the drop at the end of the cord", volume, "mm³", PI * 25.0 * 12.0 / 3.0);
    let pull = join(&stage.shapes, &[&arm, &string, &bead])?;
    stage.show("Pull switch", Look::Steel, pull)
}

/// A cylinder or cone that stands on the axis of the lamp.
fn up(shapes: &mut Shapes, from: f64, to: f64, low: f64, high: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::Z * from, radius: low }, End { centre: Vec3::Z * to, radius: high })
}

/// The volume of a cone that is cut off.
fn frustum(height: f64, low: f64, high: f64) -> f64 {
    PI * height * (low * low + low * high + high * high) / 3.0
}
