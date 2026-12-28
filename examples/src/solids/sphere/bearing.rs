// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A deep groove ball bearing: balls between two rings, held apart by a crown cage.

use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, measure, moved,
    solid::{End, cone, sphere, torus},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing",
    name: "Deep groove ball bearing with cage",
    about: "Balls run in a groove between an inner and an outer ring. A cage keeps them apart. Its pockets are made by \
            taking balls out of a ring, a little larger than the balls that sit in them.",
    look_at: "A quarter of both rings is cut away, so you see the balls in their groove and the cradles of the cage \
              below them. Lift the cage out to see its round pockets.",
    variants: &["whole"],
    settings: &[
        Setting::count("balls", "Balls", 9, 6, 11),
        Setting::length("size", "Diameter of a ball", 16.0, 12.0, 18.0),
        Setting::length("play", "Room between ball and groove", 0.1, 0.0, 0.5),
        Setting::length("lift", "Lift the cage and balls out", 0.0, 0.0, 60.0),
        Setting::switch("open", "Cut a quarter out of the rings", true),
    ],
    build,
};

/// The radius of the circle on which the balls run.
const PITCH: f64 = 40.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, ball) = (values.count("balls")?, values.number("size")? / 2.0);
    let (play, lift) = (values.number("play")?, values.number("lift")?);
    let groove = ball + play.max(0.01);
    // How far the faces of the rings stay from the middle of the balls, and half their width.
    let (side, width) = (0.6 * ball, 1.7 * ball);
    let up = Vec3::Z * lift;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

    stage.step("Rings", "Two tubes, one inside the other, both of them 27 mm wide with balls of 16 mm.");
    let inner = tube(&mut stage.shapes, -width, width, PITCH - 2.0 * ball, PITCH - side)?;
    let outer = tube(&mut stage.shapes, -width, width, PITCH + side, PITCH + 2.0 * ball)?;
    stage.before("Inner ring without groove", inner.clone())?;
    stage.before("Outer ring without groove", outer.clone())?;

    stage.step("Grooves", "A ring shaped tool cuts a round groove into both, just a little wider than a ball.");
    let race = torus(&mut stage.shapes, &axis, PITCH, groove)?;
    stage.tool("Tool for the grooves", race.clone())?;
    let inner = cut(&stage.shapes, &inner, &[&race])?;
    let outer = cut(&stage.shapes, &outer, &[&race])?;

    stage.step("Balls", format!("{count} balls of {} mm on a circle of {} mm.", 2.0 * ball, 2.0 * PITCH));
    let places: Vec<Vec3> = (0..count)
        .map(|number| {
            // No pocket lies on the seam of the ring of the cage, which is at the x axis.
            let angle = TAU * (f64::from(number) + 0.5) / f64::from(count);
            Vec3::new(PITCH * angle.cos(), PITCH * angle.sin(), 0.0)
        })
        .collect();
    let mut balls = Vec::new();
    for place in &places {
        balls.push(sphere(&mut stage.shapes, *place + up, ball)?);
    }
    let volume = measure(&stage.shapes, &balls[0])?.volume;
    stage.proof("Volume of one ball", volume, "mm³", 4.0 * PI * ball.powi(3) / 3.0);
    for (number, one) in balls.into_iter().enumerate() {
        stage.show(format!("Ball {}", number + 1), Look::Steel, one)?;
    }

    stage.step("Cage", "A thin ring below the balls, and a ball shaped pocket taken out of it for each of them.");
    let ring = tube(&mut stage.shapes, -1.4 * ball, -0.2 * ball, PITCH - 0.45 * ball, PITCH + 0.45 * ball)?;
    let ring = moved(&mut stage.shapes, &ring, &Matrix { origin: up, ..Matrix::IDENTITY })?;
    stage.before("Cage without pockets", ring.clone())?;
    let mut pockets = Vec::new();
    for place in &places {
        // The poles of the ball point to the axis and away from it, where the cage has no material.
        let out = *place * (1.0 / PITCH);
        let turn = Matrix { x: Vec3::Z, y: out.cross(Vec3::Z), z: out, origin: *place + up };
        let pocket = sphere(&mut stage.shapes, Vec3::ZERO, ball + 0.4)?;
        pockets.push(moved(&mut stage.shapes, &pocket, &turn)?);
    }
    stage.tool("Balls that make the pockets", together(&pockets)?)?;
    let cage = cut(&stage.shapes, &ring, &pockets.iter().collect::<Vec<_>>())?;
    stage.show("Cage", Look::Brass, cage)?;

    stage.step("Finished", "The rings, with a quarter cut away to look inside.");
    let rings = [("Inner ring", Look::Blue, inner, PITCH - 2.0 * ball), ("Outer ring", Look::Aluminium, outer, 0.0)];
    let open = values.is_on("open")?;
    for (name, look, ring, bore) in rings {
        let ring = if open {
            let quarter = block(&mut stage.shapes, Vec3::new(0.0, -200.0, -100.0), Vec3::new(200.0, 0.0, 100.0))?;
            cut(&stage.shapes, &ring, &[&quarter])?
        } else {
            ring
        };
        // Of the groove one half of a circle is missing in each ring: the part beyond the face of the ring.
        let (from, to) = if bore > 0.0 { (bore, PITCH - side) } else { (PITCH + side, PITCH + 2.0 * ball) };
        let outward = if bore > 0.0 { -1.0 } else { 1.0 };
        let area = groove * groove * (side / groove).acos() - side * (groove * groove - side * side).sqrt();
        let moment = 2.0 * (groove * groove - side * side).powf(1.5) / 3.0;
        let missing = TAU * (PITCH * area + outward * moment);
        let share = if open { 0.75 } else { 1.0 };
        let expected = share * (PI * (to * to - from * from) * 2.0 * width - missing);
        let volume = measure(&stage.shapes, &ring)?.volume;
        stage.proof(format!("Steel in the {}", name.to_lowercase()), volume, "mm³", expected);
        stage.show(name, look, ring)?;
    }
    Ok(())
}

/// A tube around the z axis, between two heights and two radii.
fn tube(shapes: &mut Shapes, from: f64, to: f64, inside: f64, outside: f64) -> Result<Body> {
    let at = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let whole = cone(shapes, at(from, outside), at(to, outside))?;
    let bore = cone(shapes, at(from - 1.0, inside), at(to + 1.0, inside))?;
    cut(shapes, &whole, &[&bore])
}
