// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A beach ball: one round face, divided by planes into two caps and coloured gores.

use super::edges;
use crate::draw::{at, border, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Matrix, Result, Vec3,
    face::{FaceKnife, split_face},
    moved,
    sketch::Border,
    solid::sphere,
    split::partition::faces_alone,
    topology, turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "beach_ball",
    name: "Beach ball",
    about: "A ball is one single face. To paint it in stripes, lines of a sketch thrown onto it divide that face: \
            two level ones cut off a cap at each pole, and others through the axis share the belt between them into equal gores. The shape of \
            the ball does not change at all.",
    look_at: "Every colour is one part of the old face, shown in its own colour. One gore is peeled off, and the lines \
              on the grey ball are the edges that divide it. Change the number of lines and the size of the caps.",
    variants: &["by a plane, a surface or a sketch thrown onto it"],
    settings: &[
        Setting::count("planes", "Lines through the axis", 3, 2, 4),
        Setting::angle("cap", "Size of the caps", 22.0, 12.0, 40.0),
        Setting::length("peel", "How far one gore is peeled off", 13.0, 6.0, 22.0),
    ],
    build,
};

const RADIUS: f64 = 22.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (planes, cap) = (values.count("planes")?, values.angle("cap")?);
    let peel = values.number("peel")?;
    // The level planes lie at this height and as far below the middle.
    let level = RADIUS * cap.cos();

    stage.step("Ball", format!("A ball of {} mm: one face without any edge.", 2.0 * RADIUS));
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, RADIUS)?;
    stage.before("Plain ball", ball.clone())?;

    stage.step("Caps", "Two level lines, thrown from the front through the ball, cut off a cap at each pole.");
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let reach = 2.0 * RADIUS;
    let lines = [level, -level].map(|z| line(at(-reach, z), at(reach, z)));
    let lines: Vec<Border> =
        lines.into_iter().map(|piece| piece.map(|piece| border([piece]))).collect::<Result<_>>()?;
    let parts = topology(&stage.shapes, &ball)?;
    let ball = split_face(&mut stage.shapes, &ball, &parts, &[], FaceKnife::Sketch(&front, &lines))?;

    stage.step(
        "Gores",
        format!("{planes} lines through the axis, thrown from above, divide the belt into {} gores.", 2 * planes),
    );
    let mut lines = Vec::new();
    for number in 0..planes {
        let angle = PI * f64::from(number) / f64::from(planes) + 0.12;
        let way = at(angle.cos(), angle.sin()) * reach;
        lines.push(border([line(-way, way)?]));
    }
    let parts = topology(&stage.shapes, &ball)?;
    let belt: Vec<u32> =
        (0..).zip(&parts.faces).filter(|(_, f)| f.centre.z.abs() < level / 2.0).map(|(n, _)| n).collect();
    let above = FaceKnife::Sketch(&Frame::WORLD, &lines);
    let ball = split_face(&mut stage.shapes, &ball, &parts, &belt, above)?;
    let parts = topology(&stage.shapes, &ball)?;
    let belt: Vec<f64> = parts.faces.iter().filter(|f| f.centre.z.abs() < level / 2.0).map(|f| f.area).collect();
    let caps = 2.0 * PI * RADIUS * (RADIUS - level);
    let gore = (4.0 * PI * RADIUS * RADIUS - 2.0 * caps) / f64::from(2 * planes);
    stage.proof("Gores", belt.len() as f64, "", f64::from(2 * planes));
    stage.proof("Area of one gore", belt.iter().copied().fold(0.0, f64::max), "mm²", gore);
    stage.proof("Area of the smallest gore", belt.iter().copied().fold(f64::MAX, f64::min), "mm²", gore);

    stage.step("Paint", "Each part gets its colour; one gore that looks to the front is peeled off.");
    // Tipped towards the viewer, so that one sees the upper cap.
    let tip = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, 0.35)?;
    let tipped = moved(&mut stage.shapes, &ball, &tip)?;
    let aside = Matrix { origin: Vec3::X * -(2.0 * RADIUS + 14.0), ..Matrix::IDENTITY };
    let plain = moved(&mut stage.shapes, &tipped, &aside)?;
    let lines = edges(&mut stage.shapes, &plain, 0.6)?;
    stage.show("Ball with divided face", Look::Grey, plain)?;
    stage.mark("Edges on the ball", lines)?;
    let looks = [Look::Red, Look::White, Look::Blue, Look::Yellow, Look::Green, Look::White];
    // Which gore looks the most towards the viewer.
    let sector = PI / f64::from(planes);
    let front = ((1.5 * PI - 0.12) / sector) as u32;
    let parts = topology(&stage.shapes, &ball)?;
    for (number, face) in (0..).zip(&parts.faces) {
        let paint = faces_alone(&mut stage.shapes, &ball, &parts, &[number])?;
        let paint = moved(&mut stage.shapes, &paint, &tip)?;
        if face.centre.z.abs() > level / 2.0 {
            let name = if face.centre.z > 0.0 { "Upper cap" } else { "Lower cap" };
            stage.show(name, Look::Brass, paint)?;
            continue;
        }
        let angle = (face.centre.y.atan2(face.centre.x) - 0.12).rem_euclid(2.0 * PI);
        let place = (angle / sector) as u32;
        let paint = if place == front {
            let way = tip.vector(Vec3::new(face.centre.x, face.centre.y, 0.0));
            let way = way.unit().unwrap_or(-Vec3::Y) * peel;
            moved(&mut stage.shapes, &paint, &Matrix { origin: way, ..Matrix::IDENTITY })?
        } else {
            paint
        };
        stage.show(format!("Gore {}", place + 1), looks[place as usize % looks.len()], paint)?;
    }
    Ok(())
}
