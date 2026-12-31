// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A toy sailing boat whose hull, sails and deck come from three programs and three kinds of files.

use super::boat_parts::{DECK, Shape, boom, cabin, fin, flag, hull, mast, sail};
use crate::draw::together;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    file::{Look as Paint, Model, Unit, exact::Color, obj, off, ply},
    join, measure, meshes,
};

pub(super) const EXAMPLE: Example = Example {
    key: "sailing_boat",
    name: "Toy sailing boat out of three files",
    about: "The hull goes out as an OFF file and comes in again, the sails as a PLY file, and everything on deck as an OBJ file \
            with its materials beside it. Only the OBJ file knows names and colours; the other two are one heap of triangles \
            each. What one sees is made from what was read.",
    look_at: "Change the length of the boat and the height of the mast. Choose inches: the numbers in the files get smaller, \
              and the boat stays as large as it was because the reader is told the unit.",
    variants: &["OBJ, PLY, OFF in and out"],
    settings: &[
        Setting::length("length", "Length of the hull", 220.0, 170.0, 280.0),
        Setting::length("mast", "Height of the mast", 230.0, 180.0, 270.0),
        Setting::length("belly", "Belly of the sails", 18.0, 4.0, 28.0),
        Setting::choice("unit", "Numbers in the files", &["millimetres", "inches"]),
        Setting::choice("form", "PLY file as", &["numbers", "text"]),
    ],
    build,
};

/// The colours of the materials, and how they look here.
const PAINTS: [(&str, [u8; 4], Look); 4] = [
    ("varnish", [170, 120, 70, 255], Look::Wood),
    ("red", [190, 40, 40, 255], Look::Red),
    ("white", [240, 240, 236, 255], Look::White),
    ("brass", [200, 160, 60, 255], Look::Brass),
];

/// A model of parts, each with the number of its paint.
fn model(parts: Vec<(Shape, Option<usize>)>) -> Model {
    let mut model = Model { name: "boat".into(), ..Model::default() };
    for (part, look) in parts {
        let mut one = Model::one(part);
        one.items[0].part = model.parts.len();
        one.parts[0].look = look;
        model.items.append(&mut one.items);
        model.parts.append(&mut one.parts);
    }
    model
}

fn volume(model: &Model) -> f64 {
    model.parts.iter().map(Shape::volume).sum()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, high) = (values.number("length")?, values.number("mast")?);
    let unit = if values.choice("unit")? == "inches" { Unit::Inch } else { Unit::Millimeter };
    let form = if values.choice("form")? == "text" { ply::Form::Text } else { ply::Form::Binary };

    stage.step(
        "Hull: OFF",
        "Points, and triangles by the numbers of their points. The fin below is joined to what was read.",
    );
    let ours = model(vec![(hull(length), None)]);
    let data = off::write(&ours, unit)?;
    stage.note("Size of the OFF file", data.len() as f64, "bytes");
    let read = off::read(&data, unit)?.joined()?;
    let body = meshes::to_body::flat(&mut stage.shapes, &read.mesh(), 1e-4)?;
    stage.proof("Volume of the hull", measure(&stage.shapes, &body)?.volume, "mm³", volume(&ours));
    let fin = meshes::to_body::flat(&mut stage.shapes, &fin(length).mesh(), 1e-4)?;
    let body = join(&stage.shapes, &[&body, &fin])?;
    stage.show("Hull", Look::Blue, body)?;

    stage.step(
        "Sails: PLY",
        "Two sails with a belly, 1.6 mm thick, in one file. It counts its points and triangles in its head.",
    );
    let (foot, belly) = (Vec3::new(0.1 * length, 0.0, DECK), values.number("belly")?);
    let main = [
        foot + Vec3::new(-6.0, 0.0, 34.0),
        foot + Vec3::new(-6.0, 0.0, high - 12.0),
        foot + Vec3::new(-0.5 * length, 0.0, 34.0),
    ];
    let fore = [
        Vec3::new(0.46 * length, 0.0, DECK + 8.0),
        foot + Vec3::new(9.0, 0.0, high * 0.8),
        foot + Vec3::new(10.0, 0.0, 26.0),
    ];
    let ours = model(vec![(sail("main sail", main, belly), None), (sail("fore sail", fore, 0.7 * belly), None)]);
    let data = ply::write(&ours, unit, form)?;
    stage.note("Size of the PLY file", data.len() as f64, "bytes");
    let read = ply::read(&data, unit)?.joined()?;
    stage.proof("Triangles of the sails", read.triangles.len() as f64, "", ours.count() as f64);
    let body = meshes::to_body::flat(&mut stage.shapes, &read.mesh(), 1e-5)?;
    stage.proof("Volume of the sails", measure(&stage.shapes, &body)?.volume, "mm³", volume(&ours));
    stage.show("Sails", Look::White, body)?;

    stage.step("On deck: OBJ and MTL", "Six parts with their names; the second file says how each material looks.");
    let end = foot + Vec3::new(-0.5 * length, 0.0, 28.0);
    let mut ours = model(vec![
        (mast(foot, high), Some(0)),
        (boom(foot + Vec3::new(-5.0, 0.0, 28.0), end), Some(0)),
        (cabin("cabin", [-0.3 * length, 0.02 * length], 0.12 * length, 17.0), Some(2)),
        (cabin("hatch", [-0.39 * length, -0.32 * length], 0.07 * length, 5.0), Some(3)),
        (cabin("bollard", [0.36 * length, 0.39 * length], 0.02 * length, 6.0), Some(3)),
        (flag(foot + Vec3::new(-2.6, 0.0, high - 16.0)), Some(1)),
    ]);
    let paint = |(name, rgb, _): &(&str, [u8; 4], Look)| Paint {
        color: Color {
            name: (*name).into(),
            rgb: [rgb[0], rgb[1], rgb[2]].map(|c| f64::from(c) / 255.0),
            opacity: 1.0,
        },
        metalness: 0.0,
        roughness: 0.6,
    };
    ours.looks = PAINTS.iter().map(paint).collect();
    let files = obj::write(&ours, unit, "boat.mtl")?;
    let materials = files.materials.ok_or_else(|| Error::argument("no materials were written"))?;
    let read = obj::read(&files.object, unit, &|name| (name == "boat.mtl").then(|| materials.clone()))?;
    stage.proof("Parts with a name", read.parts.iter().filter(|part| !part.name.is_empty()).count() as f64, "", 6.0);
    stage.proof("Volume of all on deck", volume(&read), "mm³", volume(&ours));
    let mut shown = 0;
    for (name, _, look) in PAINTS {
        let mut bodies = Vec::new();
        for part in &read.parts {
            let own = part.look.and_then(|look| read.looks.get(look)).map(|look| look.color.name.as_str());
            if own == Some(name) {
                bodies.push(meshes::to_body::flat(&mut stage.shapes, &part.mesh(), 1e-4)?);
            }
        }
        shown += bodies.len();
        stage.show(format!("On deck, {name}"), look, together(&bodies)?)?;
    }
    stage.proof("Parts with a colour of the file", shown as f64, "", 6.0);
    Ok(())
}
