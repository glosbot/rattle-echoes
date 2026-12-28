// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A picture frame: one moulded cross-section carried around the opening of the picture.

use super::{Section, To, sample, section};
use crate::draw::{at, circle, polygon, raise, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, cut, measure,
    solid::{Evolved, PathCorners, evolved},
};

pub(super) const EXAMPLE: Example = Example {
    key: "picture_frame",
    name: "Picture frame",
    about: "A wooden frame with a moulded profile: a rounded back, a step, a hollow and a lip that holds the picture. \
            The profile is drawn once and carried around the rectangle of the opening; the four corners come out \
            mitred, as a framer would cut them.",
    look_at: "The red plate beside the frame is the profile, drawn twice as large. Make the opening wider or higher, or the moulding broader: \
              the corners stay closed.",
    variants: &["frame of one cross-section around any flat outline, corners closed"],
    settings: &[
        Setting::length("width", "Width of the opening", 180.0, 120.0, 260.0),
        Setting::length("height", "Height of the opening", 130.0, 90.0, 200.0),
        Setting::factor("size", "Size of the moulding", 1.0, 0.6, 1.4),
    ],
    build,
};

fn profile(size: f64) -> Result<Section> {
    use To::{Arc, Line};
    let way = [
        Line(34.0, 0.0),
        Line(34.0, 16.0),
        Arc(24.0, 26.0, [24.0, 16.0]),
        Line(20.0, 26.0),
        Line(20.0, 22.0),
        Line(16.0, 22.0),
        Arc(4.0, 10.0, [4.0, 22.0]),
        Line(4.0, 14.0),
        Line(-7.0, 14.0),
        Line(-7.0, 8.0),
        Line(0.0, 8.0),
    ];
    section([0.0, 0.0], &way, size)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, high) = (values.number("width")?, values.number("height")?);
    let size = values.number("size")?;
    // The wall is upright and faces the front: up in the profile comes towards you.
    let wall = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };

    stage.step("Profile", "The cross-section: x leads outwards from the opening, y towards the viewer.");
    let profile = profile(size)?;
    let opening = rectangle(at(-wide / 2.0, -high / 2.0), at(wide / 2.0, high / 2.0))?;

    stage.step("Frame", format!("The profile goes around the opening of {wide} x {high} mm."));
    let step = Evolved {
        place: wall,
        outline: &opening,
        section: std::slice::from_ref(&profile.border),
        corners: PathCorners::Cut,
    };
    let frame = evolved(&mut stage.shapes, &step)?;
    let volume = measure(&stage.shapes, &frame)?.volume;
    // Mitred corners: the length of the way through the centre of gravity, times the area.
    let expected = profile.area * 2.0 * (wide + high) + 8.0 * profile.moment;
    stage.proof("Volume of the frame", volume, "mm³", expected);
    stage.note("Area of the profile", profile.area, "mm²");
    stage.show("Frame", Look::Wood, frame)?;
    // Twice as large, so that it can be read.
    sample(stage, &self::profile(2.0 * size)?, Vec3::new(wide / 2.0 + 60.0 * size, 0.0, -high / 2.0))?;

    stage.step("Picture", "A canvas behind the lip with a sun, hills and a little house painted on it.");
    // The canvas reaches behind the lip.
    let reach = 6.0 * size;
    let (x, y) = (wide / 2.0 + reach, high / 2.0 + reach);
    let level = |deep: f64| Frame { origin: -Vec3::Y * deep, ..wall };
    let canvas = raise(&mut stage.shapes, &level(2.0 * size), &[rectangle(at(-x, -y), at(x, y))?], 4.0 * size)?;
    stage.show("Sky", Look::Blue, canvas)?;
    let front = level(6.0 * size + 0.05);
    let part = |dx: f64, dy: f64| at(dx * wide, dy * high);
    let sun = circle(part(0.24, 0.22), 0.11 * high);
    let sun = raise(&mut stage.shapes, &front, &[sun], 0.6 * size)?;
    stage.show("Sun", Look::Yellow, sun)?;
    let hills = [
        part(-0.5, -0.5),
        part(0.5, -0.5),
        part(0.5, -0.08),
        part(0.3, 0.02),
        part(0.1, -0.16),
        part(-0.18, 0.08),
        part(-0.5, -0.14),
    ];
    let hills = raise(&mut stage.shapes, &front, &[polygon(&hills)?], 0.8 * size)?;
    let walls = [part(-0.3, -0.34), part(-0.12, -0.34), part(-0.12, -0.2), part(-0.3, -0.2)];
    let walls = raise(&mut stage.shapes, &front, &[polygon(&walls)?], 1.6 * size)?;
    let roof = [part(-0.33, -0.2), part(-0.09, -0.2), part(-0.21, -0.08)];
    let roof = raise(&mut stage.shapes, &front, &[polygon(&roof)?], 1.7 * size)?;
    let hills = cut(&stage.shapes, &hills, &[&walls, &roof])?;
    stage.show("Hills", Look::Green, hills)?;
    stage.show("House", Look::White, walls)?;
    stage.show("Roof", Look::Red, roof)
}
