// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pipe spool: short pieces of pipe joined end to end, whose outer walls become one.

use crate::draw::rod;
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, join, moved, topology};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pipe_spool",
    name: "Pipe spool welded from short pieces",
    about: "A length of pipe with two flanges is put together from short pieces of the same diameter. Their walls lie on \
            one cylinder, so after joining the whole run has one outer wall and one bore, with no ring where they met.",
    look_at: "In front the loose pieces, each with its own wall. Behind, the joined spool: the red wall between the \
              flanges is one face. Change the number of pieces or the diameter.",
    variants: &["after joining and cutting, by itself"],
    settings: &[
        Setting::count("pieces", "Pieces of pipe", 4, 2, 6),
        Setting::length("piece", "Length of one piece", 34.0, 26.0, 45.0),
        Setting::length("diameter", "Outer diameter", 34.0, 26.0, 44.0),
    ],
    build,
};

const WALL: f64 = 3.0;
const FLANGE: f64 = 7.0;

/// A tube along x.
fn tube(shapes: &mut Shapes, from: f64, to: f64, outer: f64, inner: f64) -> Result<Body> {
    let body = rod(shapes, Vec3::X * from, Vec3::X * to, outer)?;
    let bore = rod(shapes, Vec3::X * (from - 1.0), Vec3::X * (to + 1.0), inner)?;
    cut(shapes, &body, &[&bore])
}

/// A flange with six bolt holes.
fn flange(shapes: &mut Shapes, from: f64, radius: f64, inner: f64) -> Result<Body> {
    let ring = tube(shapes, from, from + FLANGE, radius + 13.0, inner)?;
    let holes = (0..6)
        .map(|i| {
            let angle = TAU * (f64::from(i) + 0.5) / 6.0;
            let way = Vec3::new(0.0, angle.cos(), angle.sin()) * (radius + 7.0);
            rod(shapes, way + Vec3::X * (from - 1.0), way + Vec3::X * (from + FLANGE + 1.0), 3.0)
        })
        .collect::<Result<Vec<_>>>()?;
    cut(shapes, &ring, &holes.iter().collect::<Vec<_>>())
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let count = values.count("pieces")?;
    let (length, radius) = (values.number("piece")?, values.number("diameter")? / 2.0);
    let inner = radius - WALL;
    let total = f64::from(count) * length;
    let start = -total / 2.0;
    stage.step("Pieces", "Short pieces of pipe and two flanges with six holes each, all on one axis.");
    let mut pieces = Vec::new();
    for i in 0..count {
        let from = start + f64::from(i) * length;
        pieces.push(tube(&mut stage.shapes, from, from + length, radius, inner)?);
    }
    let near = flange(&mut stage.shapes, start, radius, inner)?;
    let far = flange(&mut stage.shapes, -start - FLANGE, radius, inner)?;
    let room = radius + 13.0;
    let front = -room - radius - 26.0;
    for (number, piece) in pieces.iter().enumerate() {
        let apart = (number as f64 - f64::from(count - 1) / 2.0) * 9.0;
        let loose = shifted(&mut stage.shapes, piece, Vec3::new(apart, front, 0.0))?;
        let look = if number % 2 == 0 { Look::Yellow } else { Look::Blue };
        stage.show(format!("Loose piece {}", number + 1), look, loose)?;
    }
    let reach = total / 2.0 + f64::from(count - 1) * 4.5 + 30.0;
    for (name, piece, x) in
        [("Loose flange, left", &near, -reach - start), ("Loose flange, right", &far, reach + start)]
    {
        let loose = shifted(&mut stage.shapes, piece, Vec3::new(x, front, 0.0))?;
        stage.show(name, Look::Steel, loose)?;
    }

    stage.step("Join", "Pieces and flanges are joined. Walls on the same cylinder that touch become one face.");
    let mut all: Vec<&Body> = pieces.iter().collect();
    all.extend([&near, &far]);
    let spool = join(&stage.shapes, &all)?;
    let own = topology(&stage.shapes, &spool)?;
    let wall = chosen(&stage.shapes, &own, |face| face.is_wall(radius))?;
    let bore = chosen(&stage.shapes, &own, |face| face.is_wall(inner))?;
    stage.proof("Outer walls of the joined spool", wall.len() as f64, "", 1.0);
    stage.proof("Bores of the joined spool", bore.len() as f64, "", 1.0);
    stage.note("Outer walls of the loose pieces", f64::from(count), "");
    stage.proof("Area of the outer wall", area(&own, &wall), "mm²", TAU * radius * (total - 2.0 * FLANGE));
    let rim = PI * (radius * radius - inner * inner);
    stage.note("Ring faces gone from inside the pipe", 2.0 * f64::from(count - 1), "");
    stage.note("Area of one ring", rim, "mm²");

    stage.step("The one wall", "The single outer wall is painted red, everything else stays steel.");
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !wall.contains(face)).collect();
    let red = only(&spool, &own, &wall)?;
    let steel = only(&spool, &own, &rest)?;
    let red = shifted(&mut stage.shapes, &red, Vec3::Y * room)?;
    let steel = shifted(&mut stage.shapes, &steel, Vec3::Y * room)?;
    stage.show("Outer wall of the spool", Look::Red, red)?;
    stage.show("Flanges and bore", Look::Aluminium, steel)?;
    Ok(())
}

fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
