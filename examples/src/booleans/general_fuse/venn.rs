// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Three balls as a puzzle: seven pieces, one for each way of lying in the balls.

use crate::draw::at;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec3, measure, moved,
    solid::sphere,
    split::partition::{Part, divide},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "venn",
    name: "Venn puzzle of three balls",
    about: "The diagram of three sets, built as a puzzle in space. The operation divides three balls that lie in each other \
            into all pieces at once: three that belong to one ball, three that belong to two, and one in the middle that \
            belongs to all.",
    look_at: "On the left the puzzle is whole, on the right its seven pieces are pulled apart. Red, yellow and blue belong \
              to one ball, copper, green and steel to two, white to all three. Move the balls closer together.",
    variants: &["every cell between bodies, to pick some of them"],
    settings: &[
        Setting::length("radius", "Radius of the balls", 18.0, 16.0, 21.0),
        Setting::length("distance", "Distance between the middles", 20.0, 17.0, 23.0),
        Setting::length("apart", "How far the pieces are pulled apart", 10.0, 6.0, 16.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, distance) = (values.number("radius")?, values.number("distance")?);
    let apart = values.number("apart")?;
    let out = distance / 3.0_f64.sqrt();
    let middles = [90.0_f64, 210.0, 330.0].map(|turn| at(turn.to_radians().cos(), turn.to_radians().sin()) * out);

    stage.step("Three balls", "Three balls of one radius whose middles make a triangle. They lie in each other.");
    let mut balls = Vec::new();
    for (number, middle) in middles.iter().enumerate() {
        let ball = sphere(&mut stage.shapes, *middle, radius)?;
        stage.tool(format!("Ball {}", number + 1), ball.clone())?;
        balls.push(ball);
    }

    stage.step("All pieces", "The operation divides the three by each other and gives every cell once.");
    let parts = divide(&mut stage.shapes, &[&balls[0], &balls[1], &balls[2]])?.solids;
    proofs(stage, &parts, radius, distance)?;

    stage.step("Pull them apart", "Beside the whole puzzle, each piece moves away from the middle.");
    let aside = Vec3::X * (4.0 * radius + 2.0 * apart);
    for part in &parts {
        let (name, look) = named(&part.from)?;
        show(stage, format!("{name}, in place"), look, &part.body, -aside / 2.0)?;
        let inside = measure(&stage.shapes, &part.body)?.centre;
        // The middle piece stays, the pieces of one ball go twice as far as those of two
        let way = at(inside.x, inside.y).unit().unwrap_or(Vec3::ZERO);
        let steps = [0.0, 2.2, 1.6, 0.0][part.from.len().min(3)];
        show(stage, name.to_owned(), look, &part.body, aside / 2.0 + way * (apart * steps))?;
    }
    Ok(())
}

/// The name and the colour of a piece, by the balls that it lies in.
fn named(from: &[u32]) -> Result<(&'static str, Look)> {
    Ok(match from {
        [0] => ("Only the first", Look::Red),
        [1] => ("Only the second", Look::Yellow),
        [2] => ("Only the third", Look::Blue),
        [0, 1] => ("First and second", Look::Copper),
        [1, 2] => ("Second and third", Look::Green),
        [0, 2] => ("First and third", Look::Steel),
        [0, 1, 2] => ("All three", Look::White),
        _ => return Err(Error::broken("a piece of no ball")),
    })
}

fn show(stage: &mut Stage, name: String, look: Look, body: &Body, by: Vec3) -> Result<()> {
    let body = moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })?;
    stage.show(name, look, body)
}

/// The cells of a ball add up to the ball, and the cells that two balls share to the lens between them.
fn proofs(stage: &mut Stage, parts: &[Part], radius: f64, distance: f64) -> Result<()> {
    let mut volumes = Vec::new();
    for part in parts {
        volumes.push(measure(&stage.shapes, &part.body)?.volume);
    }
    let sum = |balls: &[u32]| {
        let inside = parts.iter().zip(&volumes).filter(|(part, _)| balls.iter().all(|ball| part.from.contains(ball)));
        inside.map(|(_, volume)| volume).sum::<f64>()
    };
    let ball = 4.0 / 3.0 * PI * radius.powi(3);
    let lens = PI / 12.0 * (4.0 * radius + distance) * (2.0 * radius - distance).powi(2);
    for (number, name) in (0..).zip(["Pieces of the first ball", "Pieces of the second", "Pieces of the third"]) {
        stage.proof(name, sum(&[number]), "mm³", ball);
    }
    stage.proof("Pieces that the first and second share", sum(&[0, 1]), "mm³", lens);
    stage.note("Piece of all three", sum(&[0, 1, 2]), "mm³");
    Ok(())
}
