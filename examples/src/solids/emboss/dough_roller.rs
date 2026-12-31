// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rolling pin whose pattern goes all around the barrel and prints itself into the dough.

use super::face_on;
use crate::draw::{arc, at, border, polygon, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    deform::{Emboss, Stamp, emboss},
    join, measure,
    relief::{Relief, Seat},
    sketch::{Area, Border},
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "dough_roller",
    name: "Embossing rolling pin",
    about: "A wooden rolling pin for biscuits. Stars, diamonds or leaves go all around the barrel, without a seam and \
            without stretching: the flat drawing is wrapped around the cylinder. Raised motifs press hollows into the \
            dough, sunk ones leave raised shapes on it.",
    look_at: "Turn the pin around its axis: the pattern goes on with the same pitch everywhere. Change the number of motifs \
              around, or lean the walls so that the dough lets go.",
    variants: &["wrapped around a cylinder or a cone"],
    settings: &[
        Setting::choice("motif", "Motif", &["Stars", "Diamonds", "Leaves"]),
        Setting::count("around", "Motifs around the barrel", 6, 5, 8),
        Setting::choice("relief", "Motifs", &["Raised", "Sunk"]),
        Setting::length("height", "Height or depth", 1.5, 1.0, 2.5),
        Setting::angle("lean", "Lean of the walls", 15.0, 0.0, 25.0),
    ],
    build,
};

/// The radius of the barrel, its length, and how many rows of motifs lie along it.
const RADIUS: f64 = 24.0;
const LONG: f64 = 100.0;
const ROWS: u32 = 4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (around, height) = (values.count("around")?, values.number("height")?);
    let (motif, lean) = (values.choice("motif")?, values.number("lean")?.to_radians());
    let relief = if values.choice("relief")? == "Raised" { Relief::Raised } else { Relief::Cut };

    stage.step("Barrel", "A cylinder of 48 mm across and 100 mm long.");
    let end = Vec3::X * (LONG / 2.0);
    let barrel = rod(&mut stage.shapes, -end, end, RADIUS)?;
    stage.before("Plain barrel", barrel.clone())?;

    stage.step(
        "Pattern",
        format!("Four rows of {around} motifs, drawn flat. Every second row is moved by half a step."),
    );
    let pitch = TAU * RADIUS / f64::from(around);
    let row = LONG / f64::from(ROWS);
    let size = (0.42 * pitch).min(0.46 * row);
    // Two sets of rows, each drawn on a plane that reaches once around: from -half a turn to +half a turn.
    let mut sets = [Vec::new(), Vec::new()];
    for i in 0..ROWS {
        let along = (f64::from(i) - f64::from(ROWS - 1) / 2.0) * row;
        for k in 0..around {
            let middle = at(along, (f64::from(k) + 0.5) * pitch - PI * RADIUS);
            let (border, size) = shape(motif, middle, size)?;
            sets[i as usize % 2].push(Area { place: Frame::WORLD, borders: vec![border], size, centre: middle });
        }
    }
    let flat: f64 = sets.iter().flatten().map(|area: &Area| area.size).sum();

    let mut done = barrel.clone();
    for (number, areas) in sets.iter().enumerate() {
        stage.step(
            ["Emboss rows 1 and 3", "Emboss rows 2 and 4"][number],
            format!(
                "The drawing is wrapped around the barrel, {height} mm high or deep. Around, every length stays true."
            ),
        );
        // The second set is moved by half a step around, by turning its seat.
        let turn = number as f64 * pitch / (2.0 * RADIUS);
        let seat = Seat { point: Vec3::new(0.0, -turn.sin(), turn.cos()) * RADIUS, direction: Vec3::X };
        let bare =
            |surface: &Surface| matches!(surface, Surface::Cylinder { radius, .. } if (radius - RADIUS).abs() < 1e-6);
        let face = face_on(&stage.shapes, &done, bare)?;
        let stamp = Stamp::Areas { areas, height, slope: lean };
        done = emboss(&mut stage.shapes, &done, &Emboss { face, seat, stamp, relief }, 0.002)?.body;
    }
    let changed = measure(&stage.shapes, &done)?.volume - measure(&stage.shapes, &barrel)?.volume;
    if lean == 0.0 {
        // With upright walls the area grows with the radius: the volume is the area times the middle radius.
        let way = if relief == Relief::Raised { 1.0 } else { -1.0 };
        let expected = flat * height * (RADIUS + way * height / 2.0) / RADIUS;
        stage.proof("Wood of the motifs", changed.abs(), "mm³", expected);
    } else {
        stage.note("Wood of the motifs", changed.abs(), "mm³");
    }
    stage.note("Area of the motifs", flat, "mm²");
    stage.show("Barrel", Look::Wood, done)?;

    stage.step("Handles", "A collar and a knobbed handle at each end.");
    for (name, side) in [("Left handle", -1.0), ("Right handle", 1.0)] {
        let point = |x: f64| Vec3::X * (side * x);
        let collar = rod(&mut stage.shapes, point(LONG / 2.0), point(LONG / 2.0 + 4.0), 14.0)?;
        let grip = rod(&mut stage.shapes, point(LONG / 2.0 + 3.0), point(LONG / 2.0 + 40.0), 9.0)?;
        let knob = rod(&mut stage.shapes, point(LONG / 2.0 + 38.0), point(LONG / 2.0 + 48.0), 12.0)?;
        let handle = join(&stage.shapes, &[&collar, &grip, &knob])?;
        stage.show(name, Look::Red, handle)?;
    }
    Ok(())
}

/// One motif around this middle, of this radius, with the area that it covers.
fn shape(motif: &str, middle: Vec3, size: f64) -> Result<(Border, f64)> {
    let corner = |angle: f64, radius: f64| middle + at(angle.cos(), angle.sin()) * radius;
    match motif {
        "Stars" => {
            let points: Vec<Vec3> =
                (0..12).map(|i| corner(f64::from(i) * PI / 6.0, size * if i % 2 == 0 { 1.0 } else { 0.55 })).collect();
            Ok((polygon(&points)?, 1.65 * size * size))
        }
        "Diamonds" => {
            let tips =
                [corner(0.0, size), corner(FRAC_PI_2, 0.75 * size), corner(PI, size), corner(-FRAC_PI_2, 0.75 * size)];
            Ok((polygon(&tips)?, 1.5 * size * size))
        }
        // A leaf that lies askew: two arcs that meet in its two tips.
        _ => {
            let (radius, half) = (1.25 * size, 0.9f64);
            let turn = 0.6;
            let back = radius * half.cos();
            let first = middle - at((turn + FRAC_PI_2).cos(), (turn + FRAC_PI_2).sin()) * back;
            let second = middle + at((turn + FRAC_PI_2).cos(), (turn + FRAC_PI_2).sin()) * back;
            let leaf = border([
                arc(first, radius, turn + FRAC_PI_2 - half, turn + FRAC_PI_2 + half),
                arc(second, radius, turn - FRAC_PI_2 - half, turn - FRAC_PI_2 + half),
            ]);
            Ok((leaf, 2.0 * radius * radius * (half - half.sin() * half.cos())))
        }
    }
}
