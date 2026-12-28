// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two gears that stand too close: the places where their teeth run into each other.

use super::{missing, shared, volume};
use crate::draw::{at, block, dots, level, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Matrix, Result, Shapes, Vec3, join, moved, sketch::Border, turn};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gears",
    name: "Gears that stand too close",
    about: "Two gears on a stand. Their teeth fit when the axes stand 96 mm apart. Closer than that, tooth runs into tooth. \
            The operation gives the room that both gears take at once; it stands in red before the gears, exactly at the \
            places where they collide.",
    look_at: "Move the axes to their right distance: the red pieces get smaller and vanish. Turn the gears, and other teeth \
              come into contact.",
    variants: &["common room of two solids, with its volume"],
    settings: &[
        Setting::length("closer", "Axes too close by", 5.0, 0.0, 6.0),
        Setting::angle("turned", "Small gear turned by", 6.0, 0.0, 20.0),
        Setting::count("teeth", "Teeth of the small gear", 13, 12, 16),
        Setting::length("thick", "Thickness of the gears", 12.0, 6.0, 16.0),
    ],
    build,
};

/// The size of a tooth: one tooth and one gap take this many millimetres times pi around the gear.
const MODULE: f64 = 6.0;
/// Both gears together always have so many teeth, so that their right distance stays 96 mm.
const TEETH: u32 = 32;
/// The slope of the teeth where they touch, and the room between two teeth that fit.
const PRESSURE: f64 = 20.0 * PI / 180.0;
const PLAY: f64 = 0.15;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (small, thick) = (values.count("teeth")?, values.number("thick")?);
    let large = TEETH - small;
    let right = MODULE * f64::from(TEETH) / 2.0;
    let distance = right - values.number("closer")?;

    stage.step(
        "Gears",
        format!("{small} and {large} teeth with the usual curved flanks. Their right distance is {right} mm."),
    );
    let turned = values.angle("turned")?;
    let one = gear(&mut stage.shapes, small, turned, thick, 9.0)?;
    // A gap of the large gear faces a tooth of the small one, and it turns the other way, slower.
    let half = PI / f64::from(large);
    let other = PI + half - turned * f64::from(small) / f64::from(large);
    let two = gear(&mut stage.shapes, large, other, thick, 12.0)?;
    let left = Matrix { origin: Vec3::X * -distance / 2.0, ..Matrix::IDENTITY };
    let apart = Matrix { origin: Vec3::X * distance / 2.0, ..Matrix::IDENTITY };
    let one = moved(&mut stage.shapes, &one, &left)?;
    let two = moved(&mut stage.shapes, &two, &apart)?;
    put(stage, "Small gear", Look::Steel, &one)?;
    put(stage, "Large gear", Look::Brass, &two)?;

    stage.step(
        "Do they overlap?",
        format!("The axes stand {distance} mm apart. Both gears are asked for their common room."),
    );
    let room = shared(&stage.shapes, &one, &two)?;
    let found = volume(&stage.shapes, room.as_ref())?;
    stage.proof(
        "Common room, beside what is lost when both are joined",
        found,
        "mm³",
        missing(&stage.shapes, &one, &two)?,
    );
    if let Some(room) = room {
        let above = Matrix { origin: Vec3::Z * (thick + 0.2), ..Matrix::IDENTITY };
        let seen = moved(&mut stage.shapes, &room, &above)?;
        put(stage, "Collisions, drawn before the gears", Look::Red, &seen)?;
        let room = moved(&mut stage.shapes, &room, &upright()?)?;
        stage.tool("Collisions in their place", room)?;
    }

    stage.step("Plate and shafts", "A plate behind the gears with a shaft for each, only to hold them.");
    let reach = right / 2.0 + MODULE * f64::from(large.max(small)) / 2.0 + 14.0;
    let deep = MODULE * f64::from(large.max(small)) / 2.0 + 12.0;
    let outline = rounded_rectangle(at(-reach, -deep), at(reach, deep), 12.0)?;
    let plate = raise(&mut stage.shapes, &level(-14.0), &[outline], 8.0)?;
    put(stage, "Plate", Look::Wood, &plate)?;
    let foot = block(&mut stage.shapes, Vec3::new(-reach, -deep - 10.0, -34.0), Vec3::new(reach, -deep, 30.0))?;
    put(stage, "Foot", Look::Wood, &foot)?;
    for (name, x, radius) in
        [("Shaft of the small gear", left.origin.x, 9.0), ("Shaft of the large gear", apart.origin.x, 12.0)]
    {
        let shaft = rod(&mut stage.shapes, Vec3::new(x, 0.0, -6.0), Vec3::new(x, 0.0, thick + 5.0), radius - 0.1)?;
        let collar = rod(&mut stage.shapes, Vec3::new(x, 0.0, -6.0), Vec3::new(x, 0.0, -0.1), radius + 5.0)?;
        let shaft = join(&stage.shapes, &[&shaft, &collar])?;
        put(stage, name, Look::Black, &shaft)?;
    }
    let ends: Vec<Vec3> = [(left.origin.x, turned), (apart.origin.x, other)]
        .map(|(x, angle)| Vec3::new(x + 21.0 * angle.cos(), 21.0 * angle.sin(), thick))
        .to_vec();
    let marks = dots(&mut stage.shapes, &ends, 4.0)?;
    let marks = moved(&mut stage.shapes, &marks, &upright()?)?;
    stage.mark("How far the gears are turned", marks)
}

/// The gears are drawn lying. This stands them up, with their front to the viewer.
fn upright() -> Result<Matrix> {
    turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, FRAC_PI_2)
}

fn put(stage: &mut Stage, name: &str, look: Look, body: &Body) -> Result<()> {
    let body = moved(&mut stage.shapes, body, &upright()?)?;
    stage.show(name, look, body)
}

/// A gear around the origin with one tooth at this angle, and a hole for its shaft.
fn gear(shapes: &mut Shapes, teeth: u32, angle: f64, thick: f64, hole: f64) -> Result<Body> {
    let mut borders = vec![outline(teeth, angle)?, round_hole(Vec3::ZERO, hole)];
    let middle = (MODULE * f64::from(teeth) / 2.0 - 1.25 * MODULE + hole) / 2.0;
    let wide = (MODULE * f64::from(teeth) / 2.0 - 1.25 * MODULE - hole) * 0.26;
    let around = if wide > 5.0 { 5 } else { 0 };
    for number in 0..around {
        let way = angle + TAU * (f64::from(number) + 0.5) / 5.0;
        borders.push(round_hole(at(way.cos(), way.sin()) * middle, wide.min(middle * 0.45)));
    }
    raise(shapes, &level(0.0), &borders, thick)
}

/// The border of a gear: involute flanks, drawn with short lines, between the feet and the heads of the teeth.
fn outline(teeth: u32, angle: f64) -> Result<Border> {
    let pitch = MODULE * f64::from(teeth) / 2.0;
    let (base, head, foot) = (pitch * PRESSURE.cos(), pitch + 0.8 * MODULE, pitch - 1.25 * MODULE);
    // The angle between the start of an involute and its point at this radius.
    let away = |radius: f64| {
        let slope = (base / radius).min(1.0).acos();
        slope.tan() - slope
    };
    let half = PI / 2.0 / f64::from(teeth) - PLAY / 2.0 / pitch + away(pitch);
    let first = foot.max(base);
    let mut points = Vec::new();
    for tooth in 0..teeth {
        let middle = angle + TAU * f64::from(tooth) / f64::from(teeth);
        let flank = (0..=4).map(|step| first + (head - first) * f64::from(step) / 4.0);
        let flank: Vec<(f64, f64)> = flank.map(|radius| (radius, half - away(radius))).collect();
        let foot = (foot < first).then_some((foot, half));
        let rising = foot.iter().chain(&flank).map(|(radius, side)| (*radius, middle - side));
        let falling = flank.iter().rev().chain(&foot).map(|(radius, side)| (*radius, middle + side));
        points.extend(rising.chain(falling).map(|(radius, way)| at(way.cos(), way.sin()) * radius));
    }
    polygon(&points)
}
