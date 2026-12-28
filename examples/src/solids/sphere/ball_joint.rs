// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball joint as at the end of a steering rod: a ball on a stud, held in a socket with a plastic liner.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone, sphere, torus},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "ball_joint",
    name: "Ball joint of a steering rod",
    about: "The ball on the stud can swing and turn in its socket, and nothing else. The socket is a ball taken out of \
            a housing, and the plastic liner is the room between two balls.",
    look_at: "The front half of housing and liner is cut away. Swing the stud: the ball stays in its seat, and the stud \
              does not touch the rim.",
    variants: &["whole"],
    settings: &[
        Setting::length("size", "Diameter of the ball", 30.0, 24.0, 36.0),
        Setting::angle("swing", "Swing of the stud", 14.0, -20.0, 20.0),
        Setting::length("play", "Room between ball and liner", 0.1, 0.05, 0.5),
        Setting::switch("open", "Cut the socket open", true),
    ],
    build,
};

/// The thickness of the liner.
const LINER: f64 = 2.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, swing) = (values.number("size")? / 2.0, values.angle("swing")?);
    let (play, open) = (values.number("play")?, values.is_on("open")?);
    // The socket ends at this height: a little above the middle of the ball, so that the ball cannot leave.
    let rim = 0.55 * radius;
    let low = -0.85 * radius;

    stage.step("Stud", "A ball, a neck, a collar and a cone that fits into the steering arm, all joined.");
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, radius)?;
    stage.before("The ball before the stud", ball.clone())?;
    let shapes = &mut stage.shapes;
    let neck = up(shapes, 0.0, 1.95 * radius, 0.45 * radius, 0.4 * radius)?;
    let collar = up(shapes, 1.9 * radius, 2.25 * radius, 0.8 * radius, 0.8 * radius)?;
    let taper = up(shapes, 2.2 * radius, 3.5 * radius, 0.46 * radius, 0.33 * radius)?;
    let thread = up(shapes, 3.45 * radius, 4.3 * radius, 0.28 * radius, 0.28 * radius)?;
    let stud = join(shapes, &[&ball, &neck, &collar, &taper, &thread])?;
    // It swings around the middle of the ball, in the plane that one sees from the front.
    let (sin, cos) = swing.sin_cos();
    let turn = Matrix { x: Vec3::new(cos, 0.0, -sin), y: Vec3::Y, z: Vec3::new(sin, 0.0, cos), origin: Vec3::ZERO };
    let stud = moved(shapes, &stud, &turn)?;
    stage.show("Ball stud", Look::Steel, stud)?;

    stage.step("Liner", "A ball of plastic with a ball of the size of the stud taken out, open at the top.");
    let outside = sphere(&mut stage.shapes, Vec3::ZERO, radius + LINER)?;
    let inside = sphere(&mut stage.shapes, Vec3::ZERO, radius + play)?;
    stage.tool("Ball that hollows the liner", inside.clone())?;
    let above = block(&mut stage.shapes, Vec3::new(-99.0, -99.0, rim), Vec3::new(99.0, 99.0, 99.0))?;
    let below = block(&mut stage.shapes, Vec3::new(-99.0, -99.0, -99.0), Vec3::new(99.0, 99.0, low))?;
    let liner = cut(&stage.shapes, &outside, &[&inside, &above, &below])?;
    let zone = |r: f64| PI * (r * r * (rim - low) - (rim.powi(3) - low.powi(3)) / 3.0);
    let expected = zone(radius + LINER) - zone(radius + play);
    let volume = measure(&stage.shapes, &liner)?.volume;
    stage.proof("Plastic in the liner", volume, "mm³", expected);

    stage.step("Housing", "A round body with a rod. The ball of the liner is taken out of it.");
    let shapes = &mut stage.shapes;
    let body = up(shapes, -1.45 * radius, rim, 1.65 * radius, 1.65 * radius)?;
    // The rod lies a little below the middle of the ball.
    let below = -0.45 * radius;
    let arm = along(shapes, -5.4 * radius, -1.2 * radius, below, 0.62 * radius)?;
    let flat = along(shapes, -3.3 * radius, -2.7 * radius, below, 0.85 * radius)?;
    let whole = join(shapes, &[&body, &arm, &flat])?;
    // Round grooves near the end stand for the thread into which the rod is screwed.
    let mut grooves = Vec::new();
    for number in 0..6 {
        let origin = Vec3::new((-5.1 + 0.25 * f64::from(number)) * radius, 0.0, below);
        let axis = Axis { origin, direction: Vec3::X };
        grooves.push(torus(shapes, &axis, 0.62 * radius, 0.07 * radius)?);
    }
    let whole = cut(shapes, &whole, &grooves.iter().collect::<Vec<_>>())?;
    stage.before("Housing without its seat", whole.clone())?;
    let seat = sphere(&mut stage.shapes, Vec3::ZERO, radius + LINER)?;
    let top = block(&mut stage.shapes, Vec3::new(-99.0, -99.0, rim), Vec3::new(99.0, 99.0, 99.0))?;
    let housing = cut(&stage.shapes, &whole, &[&seat, &top])?;

    let (liner, housing) = if open {
        stage.step("Cut open", "The front half of the housing and the liner is taken away.");
        let front = block(&mut stage.shapes, Vec3::new(-200.0, -200.0, -100.0), Vec3::new(200.0, 0.0, 100.0))?;
        (cut(&stage.shapes, &liner, &[&front])?, cut(&stage.shapes, &housing, &[&front])?)
    } else {
        (liner, housing)
    };
    stage.show("Liner", Look::Yellow, liner)?;
    stage.show("Housing", Look::Blue, housing)
}

/// A cylinder or cone that stands on the axis of the stud.
fn up(shapes: &mut Shapes, from: f64, to: f64, low: f64, high: f64) -> Result<Body> {
    cone(shapes, End { centre: Vec3::Z * from, radius: low }, End { centre: Vec3::Z * to, radius: high })
}

/// A cylinder of the rod, lying along the x axis at this height.
fn along(shapes: &mut Shapes, from: f64, to: f64, height: f64, radius: f64) -> Result<Body> {
    let ends = [from, to].map(|x| End { centre: Vec3::new(x, 0.0, height), radius });
    cone(shapes, ends[0], ends[1])
}
