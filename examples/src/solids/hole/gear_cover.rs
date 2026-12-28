// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bolted cover: clearance holes with room for the heads of screws, from a table of sizes, around a circle.

use crate::draw::{circle, level, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut,
    hole::{self, Depth, Fit, ForScrew, Head, Hole, Mouth, for_screw, for_thread, hole, seat},
    join, moved, solid, topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "gear_cover",
    name: "Bolted gearbox cover",
    about: "A round cover on its housing, held by socket head screws. One hole step makes all screw holes of the cover: \
            the size of the screw gives the clearance and the counterbore from the table of the standard. The housing \
            gets the smaller holes into which the thread is cut.",
    look_at: "The parts float above each other; bring the distance to 0 to put them together. Choose another screw, or a \
              flat head: the holes in both parts follow.",
    variants: &[
        "with a counterbore",
        "with a countersink",
        "clearance and tapped holes from a table of sizes",
        "at points of a sketch, at the centre of a circle, by distances from edges",
    ],
    settings: &[
        Setting::choice("screw", "Screw", &["M6", "M4", "M5", "M8"]),
        Setting::choice("head", "Head", &["Socket head", "Flat head"]),
        Setting::count("screws", "Number of screws", 6, 3, 10),
        Setting::length("shaft", "Hole for the shaft", 24.0, 10.0, 40.0),
        Setting::length("apart", "Distance between the parts", 32.0, 0.0, 60.0),
    ],
    build,
};

/// The radius of the cover, that of the circle of screws, and the thickness of the cover.
const COVER: f64 = 60.0;
const SCREWS: f64 = 49.0;
const THICK: f64 = 12.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let size = values.choice("screw")?;
    let head = if values.choice("head")? == "Flat head" { Head::Flat } else { Head::Socket };
    let places = around(values.count("screws")?);

    stage.step("Cover", "A disc with a raised hub, 60 mm in radius and 12 mm thick.");
    let disc = raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::ZERO, COVER)], THICK)?;
    let hub = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * 26.0, 30.0)?;
    let cover = join(&stage.shapes, &[&disc, &hub])?;
    stage.before("Cover without holes", cover.clone())?;

    stage.step("Hole for the shaft", "Through the hub, with a wider seat for a shaft seal at its mouth.");
    let shaft = values.number("shaft")?;
    let mouth = Mouth::Bore { diameter: shaft + 10.0, depth: 7.0 };
    let middle = Axis { origin: Vec3::Z * 26.0, direction: -Vec3::Z };
    let cover = drilled(&mut stage.shapes, &cover, &[middle], &Hole { mouth, ..Hole::new(shaft, Depth::Through) })?;

    stage.step(
        "Screw holes",
        format!("One step for all: clearance for {size} and the seat of its head, from the standard."),
    );
    let kind = for_screw(&ForScrew { size, fit: Fit::Normal, head: Some(head), depth: Depth::Through })?;
    let cover = drilled(&mut stage.shapes, &cover, &places, &kind)?;
    let up = Matrix { origin: Vec3::Z * values.number("apart")?, ..Matrix::IDENTITY };
    let cover = moved(&mut stage.shapes, &cover, &up)?;
    stage.show("Cover", Look::Aluminium, cover)?;

    stage.step("Housing", "A pot below the cover. Its holes are those of the drill before the thread is cut.");
    let pot = raise(&mut stage.shapes, &level(-40.0), &[circle(Vec3::ZERO, COVER)], 40.0)?;
    let inner = rod(&mut stage.shapes, Vec3::Z * -32.0, Vec3::Z, 38.0)?;
    let pot = cut(&stage.shapes, &pot, &[&inner])?;
    let below: Vec<Axis> = places.iter().map(|p| Axis { origin: p.origin - Vec3::Z * THICK, ..*p }).collect();
    let pot = drilled(&mut stage.shapes, &pot, &below, &for_thread(size, Some(14.0))?)?;
    stage.show("Housing", Look::Blue, pot)?;

    stage.step("Screws", "Simple screws at their places, to show that they fit.");
    let nominal = nominal(size)?;
    let sunk = seat(size, head)?;
    let shank = rod(&mut stage.shapes, Vec3::Z * -14.0, Vec3::Z * THICK, nominal / 2.0)?;
    let height = if sunk.angle > 0.0 { (sunk.diameter - nominal) / 2.0 / (sunk.angle / 2.0).tan() } else { sunk.depth };
    let (low, high) = (Vec3::Z * (THICK - height), Vec3::Z * THICK);
    // A little smaller than its seat, so that the two do not touch.
    let wide = sunk.diameter / 2.0 - 0.3;
    let lower = if sunk.angle > 0.0 { nominal / 2.0 } else { wide };
    let low = solid::End { centre: low, radius: lower };
    let top = solid::cone(&mut stage.shapes, low, solid::End { centre: high, radius: wide })?;
    let screw = join(&stage.shapes, &[&shank, &top])?;
    for (number, place) in places.iter().enumerate() {
        // The screws float twice as high as the cover.
        let way = Matrix { origin: place.origin - Vec3::Z * THICK + up.origin * 2.0, ..Matrix::IDENTITY };
        let one = moved(&mut stage.shapes, &screw, &way)?;
        stage.show(format!("Screw {}", number + 1), Look::Steel, one)?;
    }
    Ok(())
}

/// The places on the circle of screws, seen from above, where the drill enters the disc.
fn around(count: u32) -> Vec<Axis> {
    let place = |number| {
        let angle = TAU * f64::from(number) / f64::from(count);
        Vec3::new(SCREWS * angle.cos(), SCREWS * angle.sin(), THICK)
    };
    (0..count).map(|number| Axis { origin: place(number), direction: -Vec3::Z }).collect()
}

/// The nominal diameter of a screw in millimetres.
fn nominal(size: &str) -> Result<f64> {
    Ok(hole::thread(size)?.diameter)
}

fn drilled(shapes: &mut Shapes, body: &Body, places: &[Axis], kind: &Hole) -> Result<Body> {
    let faces = topology(shapes, body)?;
    hole(shapes, body, &faces, places, kind)
}
