// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A fork joint: two cheeks on a fork, an eye between them, and one pin through all three.

use crate::draw::{arc, at, block, border, line, rod};
use crate::{Example, Kind, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3,
    curve::Segment,
    cut_each, join, join_near, measure, moved, pieces,
    solid::{Extrude, extrude},
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "clevis",
    name: "Fork joint with its pin",
    about: "A joint of a linkage. The fork is put together from a foot and two cheeks that miss it by less than a \
            thousandth of a millimetre, as parts from another program often do. Joined with a nearness, they are one \
            body. Then one drill goes through fork and eye at once, and the same drill becomes the pin.",
    look_at: "Behind, the joint is closed. In front it is pulled apart. Switch the nearness off: then the fork stays \
              three bodies, shown in three colours, although one cannot see the gap. Change the pin.",
    variants: &[
        "nearness given by the user",
        "cut, several bodies at once",
        "tool that is kept",
        "slivers thinner than about 0.00001 mm in single places",
        "join, flat faces",
        "cut, flat faces",
        "cut, round faces",
    ],
    settings: &[
        Setting::length("pin", "Diameter of the pin", 12.0, 8.0, 18.0),
        Setting {
            key: "gap",
            name: "Gap of the cheeks, in thousandths of a mm",
            kind: Kind::Number { default: 0.4, low: 0.1, high: 0.9, step: 0.1, unit: "" },
        },
        Setting::switch("near", "Join with a nearness of 0.001 mm", true),
    ],
    build,
};

/// Half the height of the joint and the radius of its round ends.
const HALF: f64 = 18.0;
/// Where the foot of the fork ends, and the inner and outer face of a cheek.
const FOOT: f64 = -42.0;
const INNER: f64 = 9.0;
const OUTER: f64 = 19.0;
/// How far the drill stops before the far face.
const SHORT: f64 = 0.0000005;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let radius = values.number("pin")? / 2.0;
    let gap = values.number("gap")? / 1000.0;
    let near = values.is_on("near")?;

    stage.step("Fork", "A foot with its rod and two cheeks with round ends. The cheeks stop just before the foot.");
    let foot = block(&mut stage.shapes, Vec3::new(FOOT - 24.0, -OUTER, -HALF), Vec3::new(FOOT, OUTER, HALF))?;
    let stem = rod(&mut stage.shapes, Vec3::X * (FOOT - 55.0), Vec3::X * (FOOT - 12.0), 10.0)?;
    let foot = join(&stage.shapes, &[&foot, &stem])?;
    let start = FOOT + gap;
    let outline = border([
        line(at(start, -HALF), at(0.0, -HALF))?,
        arc(at(0.0, 0.0), HALF, -FRAC_PI_2, FRAC_PI_2),
        line(at(0.0, HALF), at(start, HALF))?,
        line(at(start, HALF), at(start, -HALF))?,
    ]);
    let near_cheek = side(stage, &outline, INNER, OUTER)?;
    let far_cheek = side(stage, &outline, -OUTER, -INNER)?;
    let parts = [&foot, &near_cheek, &far_cheek];
    let fork = if near { join_near(&stage.shapes, &parts, 0.001)? } else { join(&stage.shapes, &parts)? };
    let count = pieces(&fork)?.len() as f64;
    stage.proof("Bodies that the fork is made of", count, "", if near { 1.0 } else { 3.0 });

    stage.step("Eye", "A tongue with a round end and its rod. It is 0.4 mm thinner than the room between the cheeks.");
    let tongue = border([
        arc(at(0.0, 0.0), HALF, FRAC_PI_2, 3.0 * FRAC_PI_2),
        line(at(0.0, -HALF), at(40.0, -HALF))?,
        line(at(40.0, -HALF), at(40.0, HALF))?,
        line(at(40.0, HALF), at(0.0, HALF))?,
    ]);
    let tongue = side(stage, &tongue, -(INNER - 0.2), INNER - 0.2)?;
    let stem = rod(&mut stage.shapes, Vec3::X * 30.0, Vec3::X * 85.0, 11.0)?;
    let eye = join(&stage.shapes, &[&tongue, &stem])?;

    stage.step(
        "One drill through both",
        "The drill is cut out of fork and eye in one step, and they stay two bodies. It stops half a millionth of a mm before \
         the far face: a skin that thin vanishes.",
    );
    let drill = rod(&mut stage.shapes, Vec3::Y * -(OUTER + 4.0), Vec3::Y * (OUTER - SHORT), radius)?;
    stage.tool("Drill", drill.clone())?;
    let before = [measure(&stage.shapes, &fork)?.volume, measure(&stage.shapes, &eye)?.volume];
    let mut drilled = cut_each(&stage.shapes, &[&fork, &eye], &[&drill])?;
    let eye = drilled.remove(1);
    let fork_before = fork;
    let fork = drilled.remove(0);
    // The same as with a drill that goes well through: no face is left where the short one stops.
    let long = rod(&mut stage.shapes, Vec3::Y * -(OUTER + 4.0), Vec3::Y * (OUTER + 4.0), radius)?;
    let through = cut_each(&stage.shapes, &[&fork_before], &[&long])?;
    let faces = topology(&stage.shapes, &fork)?.faces.len() as f64;
    stage.proof("Faces of the drilled fork", faces, "", topology(&stage.shapes, &through[0])?.faces.len() as f64);
    let round = PI * radius * radius;
    let lost = before[0] - measure(&stage.shapes, &fork)?.volume;
    stage.proof("Drilled out of the two cheeks", lost, "mm³", 2.0 * (OUTER - INNER) * round);
    let lost = before[1] - measure(&stage.shapes, &eye)?.volume;
    stage.proof("Drilled out of the eye", lost, "mm³", 2.0 * (INNER - 0.2) * round);

    stage.step("Pin", "The drill is still there after the cut. With a head it is the pin.");
    let head = rod(&mut stage.shapes, Vec3::Y * -(OUTER + 4.0), Vec3::Y * -OUTER, radius + 4.0)?;
    let pin = join(&stage.shapes, &[&drill, &head])?;

    stage.step("Closed and apart", "The joint behind as it works, and in front with its pin and its eye pulled out.");
    let back = Vec3::new(0.0, 80.0, 0.0);
    let looks = [Look::Blue, Look::Yellow, Look::Green];
    let forks = if near { vec![fork] } else { pieces(&fork)? };
    for (place, apart) in [("closed", false), ("apart", true)] {
        let (by_eye, by_pin) = if apart { (Vec3::X * 45.0, Vec3::Y * -60.0) } else { (back, back) };
        let by_fork = if apart { Vec3::ZERO } else { back };
        for (number, (piece, look)) in forks.iter().zip(looks).enumerate() {
            let piece = shifted(stage, piece, by_fork)?;
            stage.show(format!("Fork {place}, body {}", number + 1), look, piece)?;
        }
        let eye = shifted(stage, &eye, by_eye)?;
        stage.show(format!("Eye, {place}"), Look::Brass, eye)?;
        let pin = shifted(stage, &pin, by_pin)?;
        stage.show(format!("Pin, {place}"), Look::Steel, pin)?;
    }
    Ok(())
}

/// The outline, drawn in the x-z plane, as a plate from one y to another.
fn side(stage: &mut Stage, outline: &[(u32, Segment)], from: f64, to: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let borders = [outline.to_vec()];
    let step = Extrude { place, borders: &borders, start: -to, end: -from, taper: [0.0; 2], solid: true };
    extrude(&mut stage.shapes, &step)
}

fn shifted(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
