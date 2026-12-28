// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two felt pieces of a ball: its one face divided along a single closed seam.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    face::{FaceKnife, split_face},
    moved,
    solid::sphere,
    split::partition::faces_alone,
    topology, turn,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tennis_ball",
    name: "Tennis ball seam",
    about: "A tennis ball is covered by two pieces of felt of the same shape, joined along one wavy seam. A closed \
            curve that lies on the sphere divides its single face into exactly these two pieces.",
    look_at: "Above on the right is the whole ball in two colours. Below, the same two parts of the face lie apart: \
              each is a band with round ends, and both are alike. Change how deep the seam swings.",
    variants: &["along a curve on the face"],
    settings: &[
        Setting::factor("swing", "Swing of the seam", 0.3, 0.15, 0.4),
        Setting::length("radius", "Radius of the ball", 22.0, 16.0, 26.0),
        Setting::length("gap", "Gap between the pieces", 8.0, 3.0, 16.0),
    ],
    build,
};

/// Points of the seam through which the spline goes.
const POINTS: u32 = 96;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (swing, radius) = (values.number("swing")?, values.number("radius")?);
    let gap = values.number("gap")?;

    stage.step("Ball", "A ball: one face.");
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, radius)?;
    stage.before("Plain ball", ball.clone())?;

    stage.step("Seam", "One closed curve that runs over the sphere, two waves up and two down.");
    // Every point of this curve has the distance a + b from the middle.
    let (a, b) = (radius * (1.0 - swing), radius * swing);
    let c = 2.0 * (a * b).sqrt();
    let point = |number: u32| {
        let t = TAU * f64::from(number) / f64::from(POINTS);
        let x = a * t.cos() + b * (3.0 * t).cos();
        let y = a * t.sin() - b * (3.0 * t).sin();
        Vec3::new(x, y, c * (2.0 * t).sin())
    };
    let spline = Spline::through_closed(&(0..POINTS).map(point).collect::<Vec<_>>()).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    let seam = Segment { curve: Curve::Spline(spline.into()), start, end };
    let parts = topology(&stage.shapes, &ball)?;
    let ball = split_face(&mut stage.shapes, &ball, &parts, &[], FaceKnife::Curves(&[seam]))?;

    let parts = topology(&stage.shapes, &ball)?;
    stage.proof("Parts of the face", parts.faces.len() as f64, "", 2.0);
    // A half turn about a slanted axis brings one piece onto the other, so each has half of the sphere.
    let half = 2.0 * PI * radius * radius;
    for (number, face) in (1..).zip(&parts.faces) {
        stage.proof(format!("Area of piece {number}"), face.area, "mm²", half);
    }

    stage.step("Felt", "The two parts in two colours: whole above on the right, the two pieces apart below.");
    // Tipped so that the seam is seen from the side.
    let tip = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, FRAC_PI_2 * 0.8)?;
    // Two balls above, the two pieces below them.
    let apart = 2.0 * radius + gap;
    let above = Vec3::Z * apart;
    let solid = moved(&mut stage.shapes, &ball, &tip)?;
    let solid = placed(stage, &solid, above)?;
    stage.show("Ball with divided face", Look::Grey, solid)?;
    for (number, look) in (0..2).zip([Look::Yellow, Look::Green]) {
        let piece = faces_alone(&mut stage.shapes, &ball, &parts, &[number])?;
        let piece = moved(&mut stage.shapes, &piece, &tip)?;
        let whole = placed(stage, &piece, above + Vec3::X * apart)?;
        stage.show(format!("Piece {} on the ball", number + 1), look, whole)?;
        let alone = placed(stage, &piece, Vec3::X * (apart * f64::from(number)))?;
        stage.show(format!("Piece {} alone", number + 1), look, alone)?;
    }
    Ok(())
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}
