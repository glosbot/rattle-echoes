// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A fishing float: a drop-shaped solid made hollow without any opening.

use super::{back_half, turned};
use crate::draw::{arc, at, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    face::{Shell, shell},
    measure, moved,
    solid::{cuboid, torus},
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "float",
    name: "Hollow fishing float",
    about: "A float swims because it is full of air. It is turned as a solid drop and then shelled without any face \
            taken away: what is left is a thin skin around a closed room that no water gets into.",
    look_at: "The float on the right is cut open, and only there you see the room inside, which follows the outside at \
              a constant distance: ball, cone and ball. The wall can grow inwards, outwards or to both sides of the first drop, which you can switch on.",
    variants: &["round faces: cylinder, cone, ball, ring", "inwards, outwards, both", "no opening (closed hollow)"],
    settings: &[
        Setting::length("wall", "Thickness of the wall", 1.5, 0.8, 3.0),
        Setting::choice("side", "Where the wall goes", &["to both sides", "inwards", "outwards"]),
        Setting::length("belly", "Radius of the lower ball", 15.0, 11.0, 19.0),
        Setting::length("tip", "Radius of the upper ball", 5.0, 4.0, 7.0),
        Setting::length("length", "Distance between their centres", 32.0, 22.0, 45.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, belly) = (values.number("wall")?, values.number("belly")?);
    let (tip, length) = (values.number("tip")?, values.number("length")?);
    let (inside, outside) = match values.choice("side")? {
        "inwards" => (wall, 0.0),
        "outwards" => (0.0, wall),
        _ => (wall / 2.0, wall / 2.0),
    };

    stage.step("Solid drop", "Two balls and the cone that touches both, turned around the upright axis.");
    let solid = drop_shape(&mut stage.shapes, belly, tip, length)?;
    stage.before("Solid drop", solid.clone())?;

    stage.step(
        "Shell without opening",
        format!("No face is taken away, so a closed room stays. The walls reach {inside} mm in and {outside} mm out."),
    );
    let parts = topology(&stage.shapes, &solid)?;
    let step = Shell { inside, outside, ..Shell::default() };
    let hollow = shell(&mut stage.shapes, &solid, &parts, &step)?;
    // Both skins are the same drop with both balls larger or smaller.
    let room = volume(belly - inside, tip - inside, length);
    let skin = volume(belly + outside, tip + outside, length) - room;
    stage.proof("Volume of the skin", measure(&stage.shapes, &hollow)?.volume, "mm³", skin);
    stage.note("Air inside", room, "mm³");
    let weight = (skin * 0.95 + room * 0.0012) / 1000.0;
    stage.note("Grams that it weighs, made of polypropylene", weight, "");

    stage.step("Two colours", "The skin is divided for painting: white below, red above, with a stem and an eye.");
    let shapes = &mut stage.shapes;
    let line_of_paint = belly * 0.45;
    let (bottom, peak) = (-belly - outside, length + tip + outside);
    let above = slab(shapes, line_of_paint, 200.0)?;
    let below = slab(shapes, -200.0, line_of_paint)?;
    let white = cut(shapes, &hollow, &[&above])?;
    let red = cut(shapes, &hollow, &[&below])?;
    let stem = rod(shapes, Vec3::Z * peak, Vec3::Z * (peak + 16.0), 1.6)?;
    let eye = Axis { origin: Vec3::Z * (bottom - 3.8), direction: Vec3::Y };
    let eye = torus(shapes, &eye, 3.0, 0.8)?;
    let aside = Matrix { origin: Vec3::new(-belly - 9.0, 0.0, 0.0), ..Matrix::IDENTITY };
    for (name, look, body) in [
        ("Lower skin", Look::White, white),
        ("Upper skin", Look::Red, red),
        ("Stem", Look::Yellow, stem),
        ("Eye", Look::Brass, eye),
    ] {
        let body = moved(&mut stage.shapes, &body, &aside)?;
        stage.show(name, look, body)?;
    }

    stage.step("Cut open", "The same skin without its front half, to show the closed room.");
    let half = back_half(&mut stage.shapes, &hollow)?;
    let aside = Matrix { origin: Vec3::new(belly + 9.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Float, cut open", Look::Blue, half)
}

/// All between two heights, to cut it away.
fn slab(shapes: &mut Shapes, low: f64, high: f64) -> Result<Body> {
    let frame = Frame { origin: Vec3::Z * ((low + high) / 2.0), ..Frame::WORLD };
    cuboid(shapes, &frame, Vec3::new(200.0, 200.0, high - low))
}

/// The angle from level at which the cone leaves both balls.
fn slope(belly: f64, tip: f64, length: f64) -> f64 {
    ((belly - tip) / length).asin()
}

/// A ball of radius `belly` at 0 and one of radius `tip` at the height `length`, with the cone that touches both.
fn drop_shape(shapes: &mut Shapes, belly: f64, tip: f64, length: f64) -> Result<Body> {
    let angle = slope(belly, tip, length);
    let lift = Vec3::Y * length;
    let low = at(belly * angle.cos(), belly * angle.sin());
    let high = at(tip * angle.cos(), tip * angle.sin()) + lift;
    let outline = border([
        arc(Vec3::ZERO, belly, -FRAC_PI_2, angle),
        line(low, high)?,
        arc(lift, tip, angle, FRAC_PI_2),
        line(at(0.0, length + tip), at(0.0, -belly))?,
    ]);
    turned(shapes, outline)
}

/// Volume of the drop: a cut-off ball, a frustum of the cone and another cut-off ball.
fn volume(belly: f64, tip: f64, length: f64) -> f64 {
    let sine = (belly - tip) / length;
    let squared = 1.0 - sine * sine;
    let lower = PI * belly.powi(3) * (sine + 1.0 - (sine.powi(3) + 1.0) / 3.0);
    let upper = PI * tip.powi(3) * (1.0 - sine - (1.0 - sine.powi(3)) / 3.0);
    let height = length - (belly - tip) * sine;
    let frustum = PI * height / 3.0 * squared * (belly * belly + belly * tip + tip * tip);
    lower + frustum + upper
}
