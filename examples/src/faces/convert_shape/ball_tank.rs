// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball tank for gas, laid out in the plates of which it is welded.

use super::plate;
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    convert::{Division, divided, exact},
    cut,
    solid::sphere,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "ball_tank",
    name: "Ball tank in plates",
    about: "A tank for gas is a ball, welded from bent plates. A press takes plates up to a size, so the one face of the \
            ball is divided: by the angle that a plate may bend, by its area, or in rows. The parts lie exactly on the \
            ball.",
    look_at: "Each plate is one part of the single face of the ball, moved outwards so that the joints open. Choose how \
              the face is divided, and set the opening to its lowest value to close the ball.",
    variants: &["faces divided by angle, area, at a seam or at a kink"],
    settings: &[
        Setting::choice("by", "Divided by", &["area", "angle", "rows"]),
        Setting::factor("area", "Largest plate by area, in 1000 mm²", 0.45, 0.3, 1.2),
        Setting::angle("angle", "Largest bend of a plate by angle", 45.0, 36.0, 90.0),
        Setting::count("rows", "Rows from pole to pole", 5, 2, 6),
        Setting::length("open", "Opened by", 4.0, 1.0, 8.0),
    ],
    build,
};

/// Radius of the ball, thickness of its plates, and how deep the skirt reaches around it, in millimetres of a model in 1:250.
const RADIUS: f64 = 30.0;
const WALL: f64 = 1.0;
const SKIRT: f64 = 17.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Ball", "One face without a border: radius 7.5 m, drawn 1:250.");
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, RADIUS)?;
    stage.before("Ball with one face", ball.clone())?;

    let (most, bend) = (values.number("area")? * 1000.0, values.angle("angle")?);
    let rows = values.count("rows")? as usize;
    let by = values.choice("by")?;
    let (division, expected) = match by {
        "angle" => {
            let across = |turn: f64| (turn / bend - 1e-9).ceil();
            (Division::Angle(bend), across(TAU) * across(PI))
        }
        "rows" => (Division::Parts([8, rows]), 8.0 * rows as f64),
        _ => (Division::Area(most), 0.0),
    };
    let parts = divided(&exact(&stage.shapes, &ball)?, division)?;

    stage.step("Plates", "Each part of the face becomes a plate, moved away from the middle.");
    let open = values.number("open")?;
    let looks = [Look::White, Look::Blue, Look::Aluminium];
    let mut groups = [Vec::new(), Vec::new(), Vec::new()];
    let (mut largest, mut area) = (0.0f64, 0.0);
    for face in 0..parts.body.faces.len() {
        let shapes = &mut stage.shapes;
        let one = super::alone(shapes, &parts.body, &[face])?;
        let size = echoes_kernel::measure(shapes, &one)?;
        (largest, area) = (largest.max(size.area), area + size.area);
        // Neighbours around and across get another colour
        let (turn, tilt) = (size.centre.y.atan2(size.centre.x), (size.centre.z / size.centre.length()).acos());
        let step = |angle: f64, whole: f64, count: f64| (angle / whole * count).floor() as i64;
        let count = (parts.body.faces.len() as f64).sqrt();
        let number = (step(turn + PI, TAU, count) + step(tilt, PI, count)).rem_euclid(2) as usize;
        let group = if tilt.min(PI - tilt) < FRAC_PI_2 / count { 2 } else { number };
        groups[group].push(plate(shapes, &parts.body, face, WALL, Vec3::ZERO, open)?);
    }
    for ((plates, look), name) in
        groups.iter().zip(looks).zip(["Plates, first half", "Plates, other half", "Plates at the poles"])
    {
        if !plates.is_empty() {
            stage.show(name, look, together(plates)?)?;
        }
    }

    stage.step("Skirt", "A round skirt carries the tank.");
    let floor = -RADIUS - open - 5.0;
    let outer = rod(&mut stage.shapes, Vec3::Z * floor, Vec3::Z * (floor + SKIRT), 23.0)?;
    let inner = rod(&mut stage.shapes, Vec3::Z * (floor - 1.0), Vec3::Z * (floor + SKIRT + 1.0), 21.5)?;
    let room = sphere(&mut stage.shapes, Vec3::ZERO, RADIUS + open + 0.5)?;
    let skirt = cut(&stage.shapes, &outer, &[&inner, &room])?;
    stage.show("Skirt", Look::Grey, skirt)?;

    stage.note("Plates", parts.body.faces.len() as f64, "");
    stage.note("Largest plate", largest, "mm²");
    stage.proof("All plates together", area, "mm²", 4.0 * PI * RADIUS * RADIUS);
    if by == "area" {
        stage.proof("Plates above the largest area", f64::from(u8::from(largest > most * 1.000_01)), "", 0.0);
    } else {
        stage.proof("Plates by the formula", parts.body.faces.len() as f64, "", expected);
    }
    Ok(())
}
