// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A loudspeaker whose front grille is a plate with holes that grow until the webs between them break.

use super::moved_borders;
use crate::draw::{at, circle, raise, round_hole, rounded_rectangle};
use crate::{Example, Kind, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    sketch::{Border, Corners},
    solid::{End, cone, sphere},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "speaker",
    name: "Loudspeaker with a perforated grille",
    about: "A small loudspeaker cabinet. The front plate is drawn with round holes that are larger in the middle, and \
            then shrunk, which grows every hole by the same distance. Where the holes meet, the webs break and small \
            three-cornered pieces of plate come loose.",
    look_at: "The red pieces that came loose float in front of their places. Set the growth to 0 and the grille is as \
              drawn; raise it and the webs break from the middle outwards.",
    variants: &["sharp, round and bevelled corners; areas that split or vanish; holes"],
    settings: &[
        Setting {
            key: "grow",
            name: "Growth of the holes",
            kind: Kind::Number { default: 2.0, low: 0.0, high: 2.5, step: 0.1, unit: "mm" },
        },
        Setting::length("centre", "Radius of the middle hole as drawn", 9.0, 7.0, 9.0),
        Setting::length("float", "Loose pieces in front of the grille", 40.0, 0.0, 70.0),
    ],
    build,
};

const WIDE: f64 = 196.0;
const HIGH: f64 = 208.0;
const ROUND: f64 = 16.0;
const PITCH: f64 = 20.0;
/// Holes lie within this circle, and are this much smaller at its rim than in the middle.
const FIELD: f64 = 84.0;
const SMALLER: f64 = 4.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (grow, middle, float) = (values.number("grow")?, values.number("centre")?, values.number("float")?);

    stage.step("Cabinet", "A wooden box with a round loudspeaker inside it.");
    let back = rounded_rectangle(at(-104.0, -110.0), at(104.0, 110.0), 22.0)?;
    let window = rounded_rectangle(at(-92.0, -98.0), at(92.0, 98.0), 14.0)?;
    let inner: Border = window.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect();
    let sides = raise(&mut stage.shapes, &upright(70.0), &[back.clone(), inner], 70.0)?;
    let board = raise(&mut stage.shapes, &upright(78.0), &[back], 8.0)?;
    let cabinet = echoes_kernel::join(&stage.shapes, &[&sides, &board])?;
    stage.show("Cabinet", Look::Wood, cabinet)?;
    let surround =
        raise(&mut stage.shapes, &upright(70.0), &[circle(at(0.0, 0.0), 86.0), round_hole(at(0.0, 0.0), 76.0)], 34.0)?;
    stage.show("Surround", Look::Black, surround)?;
    let end = |y: f64, radius: f64| End { centre: Vec3::new(0.0, y, 0.0), radius };
    let cone_shape = cone(&mut stage.shapes, end(69.0, 76.0), end(40.0, 24.0))?;
    stage.show("Cone", Look::Grey, cone_shape)?;
    let cap = sphere(&mut stage.shapes, Vec3::new(0.0, 42.0, 0.0), 20.0)?;
    stage.show("Dust cap", Look::Aluminium, cap)?;

    stage.step("Drawing", "The grille: a rounded rectangle with rows of holes, large in the middle, small at the rim.");
    let mut borders = vec![rounded_rectangle(at(-WIDE / 2.0, -HIGH / 2.0), at(WIDE / 2.0, HIGH / 2.0), ROUND)?];
    let mut holes: Vec<(Vec3, f64)> = Vec::new();
    for row in -5i32..=5 {
        for column in -5i32..=5 {
            let x = PITCH * (f64::from(column) + if row % 2 == 0 { 0.0 } else { 0.5 });
            let centre = at(x, f64::from(row) * PITCH * 3f64.sqrt() / 2.0);
            let away = centre.length();
            if away <= FIELD {
                let radius = middle - SMALLER * (away / 90.0).powi(2);
                holes.push((centre, radius));
                borders.push(round_hole(centre, radius));
            }
        }
    }

    stage.step("Grown holes", format!("The plate shrunk by {grow} mm: each hole is that much larger all around."));
    let areas = moved_borders(&borders, -grow, Corners::Round)?;
    let total: f64 = areas.iter().map(|area| area.size).sum();
    // The smaller plate, less the larger discs, plus what neighbouring discs share, which was taken away twice. Three
    // discs never meet in one place: their radius stays below 20 / √3.
    let corner = ROUND - grow;
    let mut expected = (WIDE - 2.0 * grow) * (HIGH - 2.0 * grow) - (4.0 - PI) * corner * corner;
    for (i, (centre, radius)) in holes.iter().enumerate() {
        let one = radius + grow;
        expected -= PI * one * one;
        for (other, radius) in &holes[i + 1..] {
            expected += shared(one, radius + grow, (*other - *centre).length());
        }
    }
    stage.proof("Area of the grille", total, "mm²", expected);
    stage.note("Pieces of the plate", areas.len() as f64, "");

    stage.step("Grille", "The plate on the cabinet; what came loose floats in front of it.");
    let largest = areas.iter().map(|area| area.size).fold(0.0, f64::max);
    let mut loose = 0;
    for area in &areas {
        if area.size == largest {
            let plate = raise(&mut stage.shapes, &upright(0.0), &area.borders, 4.0)?;
            stage.show("Grille", Look::Steel, plate)?;
        } else {
            loose += 1;
            let piece = raise(&mut stage.shapes, &upright(-float), &area.borders, 4.0)?;
            stage.show(format!("Loose piece {loose}"), Look::Red, piece)?;
        }
    }
    if largest == 0.0 {
        return Err(Error::broken("there is no grille left"));
    }
    Ok(())
}

/// The plane of the front, this far back: its x runs to the right, its y upwards, and it grows towards the front.
fn upright(y: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// The area that two discs share, by the textbook formula for the lens.
fn shared(one: f64, other: f64, apart: f64) -> f64 {
    if apart >= one + other {
        return 0.0;
    }
    let angle = |r: f64, s: f64| ((apart * apart + r * r - s * s) / (2.0 * apart * r)).acos();
    let kite = (-apart + one + other) * (apart + one - other) * (apart - one + other) * (apart + one + other);
    one * one * angle(one, other) + other * other * angle(other, one) - kite.sqrt() / 2.0
}
