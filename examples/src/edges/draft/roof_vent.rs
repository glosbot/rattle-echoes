// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A round flue that leaves a sloped roof: its wall is drafted around the plane of the roof.

use super::{Lean, lean};
use crate::draw::{at, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    face::{Around, Slant},
    intersect, join, measure, moved,
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "roof_vent",
    name: "Flue through a sloped roof",
    about: "A flue pipe stands upright on a roof that slopes. Its foot widens into a collar that keeps the rain out: \
            the round wall is drafted around the plane of the roof, so it narrows evenly from there, although that plane \
            cuts it at a slant.",
    look_at: "Compare the copper flue with the grey straight one on the left. The wall keeps its size where it meets the \
              roof, along an ellipse, and narrows above it. Change the pitch of the roof and the angle of the wall.",
    variants: &["cylinders and cones", "round walls, with a plane or a pull at a slope"],
    settings: &[
        Setting::angle("angle", "Lean of the wall", 9.0, 4.0, 10.0),
        Setting::angle("pitch", "Pitch of the roof", 25.0, 15.0, 30.0),
        Setting::length("pipe", "Diameter of the pipe at the roof", 38.0, 34.0, 44.0),
    ],
    build,
};

/// Half the roof, its thickness measured upright, and where the pipe begins and ends.
const HALF: f64 = 48.0;
const THICK: f64 = 27.0;
const FOOT: f64 = -11.0;
const TOP: f64 = 46.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, pitch) = (values.angle("angle")?, values.angle("pitch")?);
    let radius = values.number("pipe")? / 2.0;

    stage.step("Roof and pipe", "A thick sloped slab and a straight round pipe that sticks up out of it.");
    let roof = roof(&mut stage.shapes, pitch)?;
    let straight = rod(&mut stage.shapes, Vec3::Z * FOOT, Vec3::Z * TOP, radius)?;
    stage.before("Straight pipe", straight.clone())?;

    stage.step(
        "Draft around the roof",
        format!(
            "The wall leans by {} degrees around the plane of the roof, pulled straight up. It becomes a free surface.",
            angle.to_degrees().round()
        ),
    );
    let normal = Vec3::new(-pitch.sin(), 0.0, pitch.cos());
    let plane = Frame::around(Vec3::ZERO, normal).ok_or_else(|| Error::argument("a roof without a direction"))?;
    let middle = (FOOT + TOP) / 2.0;
    let wall = move |c: Vec3| (c.z - middle).abs() < 8.0;
    let step = Lean { choose: &wall, pull: Vec3::Z, around: Around::Plane(&plane), slant: Slant::Whole(angle) };
    let flue = lean(&mut stage.shapes, &straight, &step)?;

    // What two bodies hold together and what they share add up to what they hold one by one.
    let shapes = &mut stage.shapes;
    let both = join(shapes, &[&roof, &flue])?;
    let shared = intersect(shapes, &roof, &flue)?;
    let volume = |shapes: &Shapes, body: &Body| measure(shapes, body).map(|m| m.volume);
    let apart = volume(shapes, &roof)? + volume(shapes, &flue)?;
    let together = volume(shapes, &both)? + volume(shapes, &shared)?;
    stage.proof("Volume of roof and flue, together and shared", together, "mm³", apart);

    stage.step("Bore and cap", "The pipe is bored through, and a pointed cap on three pins keeps the rain out.");
    let shapes = &mut stage.shapes;
    let bore = rod(shapes, Vec3::Z * -80.0, Vec3::Z * (TOP + 5.0), radius * 0.3)?;
    let flue = cut(shapes, &flue, &[&roof, &bore])?;
    let roof = cut(shapes, &roof, &[&bore])?;
    let brim = End { centre: Vec3::Z * (TOP + 11.0), radius: radius * 0.7 };
    let cap = cone(shapes, brim, End { centre: Vec3::Z * (TOP + 18.0), radius: 0.0 })?;
    // The pins stand on the top of the pipe, which is narrowest where the roof is lowest.
    let rim = radius - (TOP + pitch.tan() * radius) * angle.tan();
    let reach = (rim + radius * 0.3) / 2.0;
    stage.show("Roof", Look::Red, roof)?;
    stage.show("Flue", Look::Copper, flue)?;
    stage.show("Cap", Look::Steel, cap)?;
    for (number, turn) in [(1, 0.5_f64), (2, 2.6), (3, 4.7)] {
        let foot = Vec3::new(reach * turn.cos(), reach * turn.sin(), TOP);
        let pin = rod(&mut stage.shapes, foot, foot + Vec3::Z * 11.0, 0.8)?;
        stage.show(format!("Pin {number}"), Look::Black, pin)?;
    }

    stage.step("Without the draft", "The same roof with the straight pipe, to compare.");
    let shapes = &mut stage.shapes;
    let plain_roof = self::roof(shapes, pitch)?;
    let plain = cut(shapes, &straight, &[&plain_roof, &bore])?;
    let plain = join(shapes, &[&plain_roof, &plain])?;
    let aside = Matrix { origin: Vec3::new(-2.0 * HALF - 14.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let plain = moved(shapes, &plain, &aside)?;
    stage.show("Roof with a straight pipe", Look::Grey, plain)
}

/// A slab whose top runs through the middle with this pitch, rising towards x.
fn roof(shapes: &mut Shapes, pitch: f64) -> Result<Body> {
    let rise = HALF * pitch.tan();
    let outline = polygon(&[at(-HALF, -rise - THICK), at(HALF, rise - THICK), at(HALF, rise), at(-HALF, -rise)])?;
    let front = Frame { origin: Vec3::Y * 40.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &front, &[outline], 80.0)
}
