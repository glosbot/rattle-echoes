// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lighthouse whose tower is one body: its red bands are single faces with a look of their own in a USD file.

use super::scene::{Material, Model, proofs, shift, show, turned, valid};
use super::usd_text::read;
use crate::draw::{at, circle, level, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Matrix, Mesh, Result, Vec3,
    file::usd,
    solid::{cuboid, sphere, torus},
    topology, turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "lighthouse",
    name: "Model lighthouse with painted bands",
    about: "A lighthouse for a model landscape, written as a USD file for a program that lights and films scenes. The \
            tower is one body; every second band of it is a face with a look of its own, which the file keeps as a set \
            of triangles of the one mesh. A railing post and a window are stored once and stand in many places.",
    look_at: "The coloured and the white bands are the triangles that the file gives to each look. Change the number of \
              bands or the colour, or hide the lantern glass to see the lamp.",
    variants: &["USD out"],
    settings: &[
        Setting::count("bands", "Bands of the tower", 7, 3, 9),
        Setting::length("height", "Height of the tower", 170.0, 140.0, 210.0),
        Setting::count("posts", "Posts of the railing", 12, 8, 20),
        Setting::choice("colour", "Colour of the bands", &["Red", "Blue", "Black"]),
    ],
    build,
};

/// Radius of the tower at its foot and under the gallery, and the height of the rock it stands on.
const FOOT: f64 = 38.0;
const NECK: f64 = 24.0;
const ROCK: f64 = 16.0;
/// Depth and height of the groove between two bands.
const DEEP: f64 = 1.5;
const GROOVE: f64 = 2.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bands, posts) = (values.count("bands")?, values.count("posts")?);
    let height = values.number("height")?;
    let (drawn, rgb) = match values.choice("colour")? {
        "Blue" => (Look::Blue, [0.1, 0.25, 0.6]),
        "Black" => (Look::Black, [0.05, 0.05, 0.06]),
        _ => (Look::Red, [0.75, 0.08, 0.06]),
    };
    let mut model = Model::default();
    let white = model.material(Material::plain("white plaster", Look::White, [0.95, 0.94, 0.9]));
    let paint = model.material(Material::plain("band paint", drawn, rgb));
    let stone = model.material(Material::plain("rock", Look::Grey, [0.4, 0.4, 0.38]));
    let iron = model.material(Material::metal("iron", Look::Steel, [0.5, 0.52, 0.55]));
    let dark = model.material(Material::plain("window", Look::Black, [0.05, 0.07, 0.1]));
    let clear = Material::plain("lantern glass", Look::Clear, [0.9, 0.95, 1.0]);
    let clear = model.material(Material { opacity: 0.25, roughness: 0.05, ..clear });
    let light = model.material(Material::plain("lamp", Look::Yellow, [1.0, 0.85, 0.4]));

    stage.step("The tower", format!("{bands} bands with a groove of {GROOVE} mm between them, turned as one body."));
    let top = ROCK + height;
    let radius = |z: f64| FOOT + (NECK - FOOT) * (z - ROCK) / height;
    let ends: Vec<[f64; 2]> = (0..bands)
        .map(|k| {
            let one = |k: u32| ROCK + height * f64::from(k) / f64::from(bands);
            let [low, high] = [one(k), one(k + 1)];
            [if k == 0 { low } else { low + GROOVE / 2.0 }, if k + 1 == bands { high } else { high - GROOVE / 2.0 }]
        })
        .collect();
    let mut outline = vec![(0.0, ROCK)];
    for (k, [low, high]) in ends.iter().enumerate() {
        if k > 0 {
            outline.push((radius(*low) - DEEP, *low));
        }
        outline.extend([(radius(*low), *low), (radius(*high), *high)]);
        if k + 1 < ends.len() {
            outline.push((radius(*high) - DEEP, *high));
        }
    }
    outline.push((0.0, top));
    let shapes = &mut stage.shapes;
    let tower = turned(shapes, &outline)?;
    let faces = topology(shapes, &tower)?.faces;
    // Every second band, beginning with the lowest: the face that is as high as the middle of its band
    let mut painted = Vec::new();
    for [low, high] in ends.iter().step_by(2) {
        let middle = |t: &u32| {
            let corners = tower.mesh.triangles[*t as usize].map(|corner| tower.mesh.points[corner as usize]);
            corners.iter().all(|p| p.z > low - 1e-6 && p.z < high + 1e-6) && corners[0].z != corners[1].z
        };
        let face = faces.iter().position(|face| face.triangles.iter().any(middle));
        painted.push(face.ok_or_else(|| Error::argument("a band without a face"))? as u32);
    }

    stage.step("Rock, gallery and lantern", "The rock below, a gallery with a railing, and the lantern with its dome.");
    let shapes = &mut stage.shapes;
    let rock = turned(shapes, &[(0.0, 0.0), (72.0, 0.0), (66.0, 7.0), (54.0, 11.0), (46.0, ROCK), (0.0, ROCK)])?;
    let (deck, wide) = (top + 6.0, NECK + 13.0);
    let gallery = turned(shapes, &[(0.0, top), (NECK, top), (wide, top + 3.0), (wide, deck), (0.0, deck)])?;
    let glass = raise(shapes, &level(deck), &[circle(at(0.0, 0.0), 17.0), round_hole(at(0.0, 0.0), 15.5)], 26.0)?;
    let dome = turned(
        shapes,
        &[
            (0.0, deck + 26.0),
            (21.0, deck + 26.0),
            (19.0, deck + 32.0),
            (11.0, deck + 41.0),
            (2.5, deck + 45.0),
            (2.5, deck + 54.0),
            (0.0, deck + 54.0),
        ],
    )?;
    let stand = rod(shapes, Vec3::Z * deck, Vec3::Z * (deck + 7.0), 5.0)?;
    let lamp = sphere(shapes, Vec3::Z * (deck + 14.0), 7.5)?;
    let rail = torus(shapes, &Axis { origin: Vec3::Z * (deck + 13.0), direction: Vec3::Z }, wide - 2.5, 0.9)?;
    let post = rod(shapes, Vec3::ZERO, Vec3::Z * 13.0, 0.8)?;
    // A window is a plate that stands 1 mm out of the wall
    let frame = echoes_kernel::Frame { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: Vec3::ZERO };
    let window = cuboid(shapes, &frame, Vec3::new(6.0, 11.0, 5.0))?;

    stage.step("Looks and places", format!("{} painted faces, {posts} posts and three windows.", painted.len()));
    let tower = model.part("Tower", tower, white);
    model.parts[tower].faces = painted.iter().map(|face| (*face, paint)).collect();
    for (name, body, look) in [
        ("Rock", rock, stone),
        ("Gallery", gallery, white),
        ("Lantern glass", glass, clear),
        ("Dome", dome, paint),
        ("Lamp stand", stand, iron),
        ("Lamp", lamp, light),
        ("Hand rail", rail, iron),
    ] {
        let part = model.part(name, body, look);
        model.place(part, Matrix::IDENTITY);
    }
    model.place(tower, Matrix::IDENTITY);
    let up = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let post = model.part("Post", post, iron);
    for k in 0..posts {
        model.place(post, shift(wide - 2.5, 0.0, deck).then(&turn(&up, TAU * f64::from(k) / f64::from(posts))?));
    }
    let window = model.part("Window", window, dark);
    let spots = [0.22, 0.5, 0.78].map(|part| ROCK + height * part);
    for (k, z) in spots.into_iter().enumerate() {
        model.place(window, shift(radius(z) - 1.5, 0.0, z).then(&turn(&up, -0.95 + 0.25 * k as f64)?));
    }

    stage.step("Write the USD file", "One mesh for each body, and the painted faces as a set of its triangles.");
    let data = usd::write(&model.scene("Model lighthouse", &stage.shapes))?;
    let file = read(&data)?;
    let found = file.found()?;
    proofs(stage, &model, data.len(), &file, &found);

    stage.step("Show what the file holds", "Every body at its place, and the tower in the triangles of each look.");
    show(stage, &model, &found, &["Rock", "Gallery", "Lantern glass", "Dome", "Lamp stand", "Lamp", "Hand rail"])?;
    show(stage, &model, &found, &["Post", "Window"])?;
    let one = found.iter().find(|one| one.names.last().is_some_and(|name| name == "Tower"));
    let one = one.ok_or_else(|| Error::argument("the file has no tower"))?;
    let body = &model.parts[tower].body;
    let mut painted_area = 0.0;
    for (look, triangles) in &one.looks {
        let material = model.materials.iter().find(|material| valid(material.name) == *look);
        let material = material.ok_or_else(|| Error::argument(format!("no look {look}")))?;
        let part = skin(body, triangles);
        if *look == valid("band paint") {
            painted_area = echoes_kernel::measure(&stage.shapes, &part)?.area;
        }
        stage.show(format!("Tower: {}", material.name), material.drawn, part)?;
    }
    // Pieces of one cone, each with the area π (r1 + r2) s
    let slant = ((FOOT - NECK) / height).hypot(1.0);
    let area = |[low, high]: &[f64; 2]| std::f64::consts::PI * (radius(*low) + radius(*high)) * (high - low) * slant;
    stage.proof("Painted area in the file", painted_area, "mm²", ends.iter().step_by(2).map(area).sum());
    stage.before("Tower as one body", body.clone())
}

/// Some triangles of a body as a sheet.
pub(super) fn skin(body: &Body, triangles: &[usize]) -> Body {
    let mut numbers = std::collections::BTreeMap::new();
    let mut mesh = Mesh::default();
    for t in triangles {
        let corners = body.mesh.triangles[*t].map(|corner| {
            *numbers.entry(corner).or_insert_with(|| {
                mesh.points.push(body.mesh.points[corner as usize]);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(corners);
        mesh.surfaces.push(body.mesh.surfaces[*t]);
    }
    Body { mesh, solid: false }
}
