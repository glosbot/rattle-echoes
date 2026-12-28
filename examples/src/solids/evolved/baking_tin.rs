// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A baking tin with rounded corners: its wall and rolled rim are one cross-section carried around the floor.

use super::{Section, To, sample, section};
use crate::draw::{at, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, cut, join, measure,
    solid::{Evolved, Extrude, PathCorners, evolved, extrude},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "baking_tin",
    name: "Baking tin",
    about: "A tin of thin sheet. The floor is the outline with its round corners; the leaning wall and the rolled rim \
            are one cross-section carried around that outline. Nothing has to be drawn for the corners: the section \
            turns with the arcs.",
    look_at: "The red plate beside the tin is the cross-section of wall and rim. Change the size and the roundness of \
              the corners; take the cake out to see the floor.",
    variants: &["frame of one cross-section around any flat outline, corners closed"],
    settings: &[
        Setting::length("width", "Width of the floor", 160.0, 110.0, 220.0),
        Setting::length("depth", "Depth of the floor", 100.0, 70.0, 140.0),
        Setting::length("radius", "Radius of the corners", 24.0, 8.0, 34.0),
        Setting::switch("cake", "A cake in the tin", true),
    ],
    build,
};

/// Thickness of the sheet.
const SHEET: f64 = 1.6;

/// The wall from the floor outwards and up, and the rim rolled over at its top.
fn profile() -> Result<Section> {
    use To::{Arc, Line};
    // The inner face leans 8 mm over a height of 36 mm.
    let way = [
        Line(SHEET, 0.0),
        Line(8.0 + SHEET, 36.0),
        Arc(12.6, 39.0, [12.6, 36.0]),
        Line(15.0, 39.0),
        Line(15.0, 42.0),
        Line(10.6, 42.0),
        Arc(8.0, 39.4, [10.6, 39.4]),
        Line(8.0, 36.0),
        Line(8.0 / 36.0 * SHEET, SHEET),
        Line(0.0, SHEET),
    ];
    section([0.0, 0.0], &way, 1.0)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, deep, round) = (values.number("width")?, values.number("depth")?, values.number("radius")?);

    stage.step("Floor", "A flat sheet with round corners.");
    let outline = rounded_rectangle(at(-wide / 2.0, -deep / 2.0), at(wide / 2.0, deep / 2.0), round)?;
    let floor = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&outline), SHEET)?;
    stage.before("Floor alone", floor.clone())?;

    stage.step("Wall and rim", "One cross-section carried around the outline of the floor.");
    let profile = profile()?;
    let step = Evolved {
        place: level(0.0),
        outline: &outline,
        section: std::slice::from_ref(&profile.border),
        corners: PathCorners::Cut,
    };
    let wall = evolved(&mut stage.shapes, &step)?;
    let length = 2.0 * (wide + deep - 4.0 * round) + 2.0 * PI * round;
    let volume = measure(&stage.shapes, &wall)?.volume;
    // The way of the centre of gravity: the outline, and a full circle of its distance in the four corners.
    stage.proof("Volume of wall and rim", volume, "mm³", profile.area * length + 2.0 * PI * profile.moment);
    let tin = join(&stage.shapes, &[&floor, &wall])?;
    let area = wide * deep - (4.0 - PI) * round * round;
    let volume = measure(&stage.shapes, &tin)?.volume;
    stage.proof("Volume of the tin", volume, "mm³", area * SHEET + profile.area * length + 2.0 * PI * profile.moment);
    stage.show("Tin", Look::Steel, tin)?;
    sample(stage, &profile, Vec3::new(wide / 2.0 + 32.0, -deep / 2.0, 0.0))?;

    if values.is_on("cake")? {
        stage.step("Cake", "A cake with a piece cut out, so that one sees the floor and the lean of the wall.");
        let less = |by: f64| {
            let (low, high) = (at(-wide / 2.0 + by, -deep / 2.0 + by), at(wide / 2.0 - by, deep / 2.0 - by));
            rounded_rectangle(low, high, round - by)
        };
        let borders = [less(0.6)?];
        let dough = Extrude {
            place: level(SHEET + 0.05),
            borders: &borders,
            start: 0.0,
            end: 30.0,
            taper: [0.0; 2],
            solid: true,
        };
        let cake = extrude(&mut stage.shapes, &dough)?;
        let icing = raise(&mut stage.shapes, &level(SHEET + 30.1), &[less(2.0)?], 4.0)?;
        let piece = crate::draw::block(
            &mut stage.shapes,
            Vec3::new(wide / 2.0 - 55.0, -deep, 0.0),
            Vec3::new(wide, -deep / 2.0 + 40.0, 60.0),
        )?;
        let cake = cut(&stage.shapes, &cake, &[&piece])?;
        let icing = cut(&stage.shapes, &icing, &[&piece])?;
        stage.show("Cake", Look::Wood, cake)?;
        stage.show("Icing", Look::White, icing)?;
    }
    Ok(())
}
