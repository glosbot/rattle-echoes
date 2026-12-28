// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A swivel caster: an assembly with names and colours that goes through a STEP file and comes back.

use super::{Named, Placing, count, file_of, read_back, turned, volume};
use crate::draw::{arc, at, border, circle, level, line, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Frame, Matrix, Result, Shapes, Vec3, cut, join, moved, turn};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "caster",
    name: "Swivel caster",
    about: "A wheel that turns under a trolley. Its parts have names and colours, and the four screws are one part in \
            four places. The whole assembly is written to a STEP file and read again, and the second caster is what \
            came out of the file.",
    look_at: "The caster on the left is what was drawn, the one on the right was read from the file and built anew \
              from its exact faces. Pull the read parts apart to see that each kept its name and colour.",
    variants: &["read bodies with exact faces, names, colours, parts", "write the same"],
    settings: &[
        Setting::length("wheel", "Radius of the wheel", 40.0, 32.0, 55.0),
        Setting::length("width", "Width of the wheel", 30.0, 22.0, 40.0),
        Setting::angle("swivel", "Swivel of the fork", 40.0, -90.0, 90.0),
        Setting::length("apart", "Read parts pulled apart", 14.0, 0.0, 30.0),
    ],
    build,
};

/// Where the axle lies behind the swivel axis, and the thickness of the fork and of the top plate.
const TRAIL: f64 = 18.0;
const LEG: f64 = 4.0;
const PLATE: f64 = 4.0;

/// The caster as parts and their places. The axle of the wheel is at height 0.
fn parts(shapes: &mut Shapes, radius: f64, width: f64, swivel: f64) -> Result<(Vec<Named>, Vec<Placing>)> {
    let axle = Vec3::new(TRAIL, 0.0, 0.0);
    let half = width / 2.0;
    let (rim, hub) = (radius - 9.0, 8.0);
    // Tyre: flat tread with slanted shoulders.
    let tyre = turned(
        shapes,
        axle,
        &[
            (rim, -half),
            (radius - 4.0, -half),
            (radius, -half + 5.0),
            (radius, half - 5.0),
            (radius - 4.0, half),
            (rim, half),
        ],
    )?;
    // Wheel: a rim, a thin web and a hub, with six round windows.
    let wheel = turned(
        shapes,
        axle,
        &[
            (3.0, -half),
            (hub, -half),
            (hub, -3.0),
            (rim - 6.0, -3.0),
            (rim - 6.0, -half + 1.0),
            (rim, -half + 1.0),
            (rim, half - 1.0),
            (rim - 6.0, half - 1.0),
            (rim - 6.0, 3.0),
            (hub, 3.0),
            (hub, half),
            (3.0, half),
        ],
    )?;
    let window = (rim - 6.0 - hub) * 0.36;
    let mut holes = Vec::new();
    for k in 0..6 {
        let angle = TAU * f64::from(k) / 6.0;
        let spot = axle + Vec3::new(angle.cos(), 0.0, angle.sin()) * ((rim - 6.0 + hub) / 2.0);
        holes.push(rod(shapes, spot - Vec3::Y * 6.0, spot + Vec3::Y * 6.0, window)?);
    }
    let wheel = cut(shapes, &wheel, &holes.iter().collect::<Vec<_>>())?;

    // Fork: two legs with a round end around the axle, and a bridge above the tyre.
    let top = radius + 12.0;
    let leg = border([
        line(at(-20.0, top), arc(at(TRAIL, 0.0), 11.0, PI + 0.27, TAU + 0.27).start_point())?,
        arc(at(TRAIL, 0.0), 11.0, PI + 0.27, TAU + 0.27),
        line(arc(at(TRAIL, 0.0), 11.0, PI + 0.27, TAU + 0.27).end_point(), at(20.0, top))?,
        line(at(20.0, top), at(-20.0, top))?,
    ]);
    let leg = [leg, round_hole(at(TRAIL, 0.0), 3.0)];
    let inside = half + 1.0;
    let mut legs = Vec::new();
    for y in [-inside, inside + LEG] {
        let upright = Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        legs.push(raise(shapes, &upright, &leg, LEG)?);
    }
    let corner = Vec3::new(TRAIL + 18.0, inside + LEG, 0.0);
    let bridge = rounded_rectangle(at(-22.0, -corner.y), at(corner.x - 14.0, corner.y), 4.0)?;
    let bridge = raise(shapes, &level(top - 0.5), &[bridge], 5.0)?;
    let fork = join(shapes, &[&legs[0], &legs[1], &bridge])?;

    let pin = rod(shapes, axle - Vec3::Y * (inside + LEG + 3.0), axle + Vec3::Y * (inside + LEG + 3.0), 2.9)?;
    let ring = |shapes: &mut Shapes, y: f64| {
        let corners: Vec<Vec3> = (0..6)
            .map(|k| {
                let angle = TAU * f64::from(k) / 6.0;
                at(TRAIL + 6.0 * angle.cos(), 6.0 * angle.sin())
            })
            .collect();
        let upright = Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        raise(shapes, &upright, &[polygon(&corners)?, round_hole(at(TRAIL, 0.0), 3.0)], 4.0)
    };
    let nut = ring(shapes, 0.0)?;

    // Swivel: a ball race around the upright axis, and the top plate with its four holes.
    let base = top + 4.6;
    let race = raise(shapes, &level(base), &[circle(Vec3::ZERO, 19.0), round_hole(Vec3::ZERO, 7.0)], 7.0)?;
    let mut outline = vec![rounded_rectangle(at(-34.0, -28.0), at(34.0, 28.0), 7.0)?];
    let spots = [at(-25.0, -19.0), at(25.0, -19.0), at(25.0, 19.0), at(-25.0, 19.0)];
    outline.extend(spots.map(|spot| round_hole(spot, 4.0)));
    let plate_low = base + 7.1;
    let plate = raise(shapes, &level(plate_low), &outline, PLATE)?;
    let head = raise(shapes, &level(0.0), &[circle(Vec3::ZERO, 6.5), round_hole(Vec3::ZERO, 2.5)], 3.0)?;
    let shaft = rod(shapes, -Vec3::Z * 7.0, Vec3::Z * 0.0, 3.8)?;
    let screw = join(shapes, &[&shaft, &head])?;

    let swivelled = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, swivel)?;
    let nuts = [-(inside + LEG) - 0.1, inside + LEG + 4.1]
        .map(|y| Matrix { origin: Vec3::new(0.0, y, 0.0), ..Matrix::IDENTITY }.then(&swivelled));
    let named = |name, look, body| Named { name, look, body };
    let all = vec![
        named("Tyre", Look::Black, tyre),
        named("Wheel", Look::Red, wheel),
        named("Fork", Look::Aluminium, fork),
        named("Axle", Look::Steel, pin),
        named("Nut", Look::Brass, nut),
        named("Ball race", Look::Brass, race),
        named("Top plate", Look::Steel, plate),
        named("Screw", Look::Blue, screw),
    ];
    let mut places: Vec<Placing> =
        ["Tyre", "Wheel", "Fork", "Axle"].iter().enumerate().map(|(i, n)| ((*n).into(), i, swivelled)).collect();
    places.extend(nuts.iter().enumerate().map(|(i, place)| (format!("Nut {}", i + 1), 4, *place)));
    places.push(("Ball race".into(), 5, Matrix::IDENTITY));
    places.push(("Top plate".into(), 6, Matrix::IDENTITY));
    for (i, spot) in spots.iter().enumerate() {
        let place = Matrix { origin: *spot + Vec3::Z * (plate_low + PLATE + 0.1), ..Matrix::IDENTITY };
        places.push((format!("Screw {}", i + 1), 7, place));
    }
    Ok((all, places))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, width) = (values.number("wheel")?, values.number("width")?);
    let (swivel, apart) = (values.angle("swivel")?, values.number("apart")?);
    stage.step("Parts", "Tyre, wheel, fork, axle, nuts, ball race, top plate and screws, each with a name and colour.");
    let (parts, places) = parts(&mut stage.shapes, radius, width, swivel)?;
    let mut drawn = Vec::new();
    for (name, part, place) in &places {
        let body = moved(&mut stage.shapes, &parts[*part].body, place)?;
        stage.show(name.clone(), parts[*part].look, body.clone())?;
        drawn.push((name.clone(), parts[*part].name, body));
    }

    stage.step("Write the STEP file", "Each part once with its exact faces, and a list of the places where it stands.");
    let file = file_of(&stage.shapes, &parts, &places)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.proof(
        "Places of parts in the file",
        count(&file, "=NEXT_ASSEMBLY_USAGE_OCCURRENCE("),
        "",
        places.len() as f64,
    );
    stage.note("Round faces in the file", count(&file, "=CYLINDRICAL_SURFACE("), "");

    stage.step("Read it back", "The reader gives the parts with names, colours and exact faces; bodies are made anew.");
    let back = read_back(&mut stage.shapes, &file)?;
    let same = back.iter().zip(&drawn).filter(|(b, d)| b.name == d.0 && b.part == d.1).count();
    stage.proof("Names that came back", same as f64, "", places.len() as f64);
    let before = volume(&stage.shapes, drawn.iter().map(|one| &one.2))?;
    let after = volume(&stage.shapes, back.iter().map(|one| &one.body))?;
    stage.proof("Volume of the read bodies", after, "mm³", before);
    let shift = Vec3::new(2.0 * radius + 62.0, 0.0, 0.0);
    let middle = radius / 2.0 + 10.0;
    for one in back {
        // Away from the middle of the caster, up and down and to the front.
        let centre = echoes_kernel::measure(&stage.shapes, &one.body)?.centre;
        let away = Vec3::new(0.0, centre.y * apart / 12.0, (centre.z - middle) * apart / 30.0);
        let place = Matrix { origin: shift + away, ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &one.body, &place)?;
        stage.show(format!("{} from the file", one.name), one.look, body)?;
    }
    Ok(())
}
