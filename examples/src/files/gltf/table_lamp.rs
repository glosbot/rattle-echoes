// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lamp with a shade of coloured glass: one pane of glass in the file, turned around the lamp.

use super::back::read;
use super::{Material, Model, turned};
use crate::draw::{at, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Matrix, Result, Vec3, file::json::Json, solid::sphere, turn};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "table_lamp",
    name: "Lamp with a glass shade",
    about: "The shade is a ring of flat glass panes in two shades, held by metal strips. The GLB file stores one pane \
            of each shade and one strip, and turns them around the lamp. It marks the glass as see-through, which a \
            viewer needs to draw it that way.",
    look_at: "Look through a clear pane at the bulb; the coloured panes are the other glass. Choose another glass, or \
              more panes. The notes read the see-through setting and the metal setting back from the file.",
    variants: &["write"],
    settings: &[
        Setting::count("panes", "Panes of the shade", 8, 6, 14),
        Setting::length("radius", "Radius of the shade below", 130.0, 100.0, 170.0),
        Setting::choice("glass", "Colour of the glass", &["Clear and amber", "Green", "Blue"]),
    ],
    build,
};

/// Heights of the lower and upper edge of the shade, its upper radius and the thickness of the glass.
const LOW: f64 = 240.0;
const HIGH: f64 = 350.0;
const TOP: f64 = 45.0;
const GLASS: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let panes = values.count("panes")?;
    let radius = values.number("radius")?;
    let choice = values.choice("glass")?;
    let mut model = Model::default();

    stage.step("Looks", "Polished brass, black lacquer, a warm white bulb and see-through glass.");
    let solid =
        |name, drawn, rgb, metalness, roughness| Material { name, drawn, rgb, opacity: 1.0, metalness, roughness };
    let brass = model.material(solid("brass", Look::Brass, [0.8, 0.62, 0.25], 1.0, 0.25));
    let black = model.material(solid("black lacquer", Look::Black, [0.06, 0.06, 0.06], 0.0, 0.2));
    let glow = model.material(solid("bulb", Look::Yellow, [1.0, 0.92, 0.6], 0.0, 0.4));
    let (first, second) = match choice {
        "Green" => ((Look::Green, [0.2, 0.6, 0.3]), (Look::Clear, [0.8, 0.95, 0.85])),
        "Blue" => ((Look::Blue, [0.15, 0.35, 0.75]), (Look::Clear, [0.8, 0.9, 1.0])),
        _ => ((Look::Clear, [0.95, 0.97, 1.0]), (Look::Yellow, [1.0, 0.65, 0.15])),
    };
    let pane_looks = [first, second].map(|(drawn, rgb)| {
        let name = if drawn == Look::Clear { "clear glass" } else { "coloured glass" };
        model.material(Material { name, drawn, rgb, opacity: 0.35, metalness: 0.0, roughness: 0.05 })
    });

    stage.step("Foot, stem and bulb", "A turned brass foot, a black stem and the bulb under the shade.");
    let shapes = &mut stage.shapes;
    let foot = turned(
        shapes,
        &[(0.0, 0.0), (85.0, 0.0), (85.0, 10.0), (60.0, 22.0), (22.0, 30.0), (30.0, 55.0), (12.0, 80.0), (0.0, 80.0)],
    )?;
    let stem = rod(shapes, Vec3::Z * 75.0, Vec3::Z * 245.0, 7.0)?;
    let socket = turned(shapes, &[(0.0, 240.0), (16.0, 240.0), (20.0, 270.0), (0.0, 270.0)])?;
    let bulb = sphere(shapes, Vec3::Z * 290.0, 24.0)?;
    let cap = turned(
        shapes,
        &[(0.0, HIGH), (TOP + 6.0, HIGH), (TOP + 6.0, HIGH + 6.0), (8.0, HIGH + 24.0), (0.0, HIGH + 24.0)],
    )?;
    let top_rod = rod(shapes, Vec3::Z * 265.0, Vec3::Z * HIGH, 3.0)?;

    stage.step("One pane and one strip", "A flat trapezoid of glass, and a brass strip along one of its edges.");
    let shapes = &mut stage.shapes;
    let half = PI / f64::from(panes);
    // The corners of the pane that faces +x lie on the circles; its middle line is nearer to the axis.
    let (near, far) = (radius * half.cos(), TOP * half.cos());
    let slope = Vec3::new(far - near, 0.0, HIGH - LOW);
    let slant = slope.length();
    let up = slope * (1.0 / slant);
    let out = Vec3::Y.cross(up);
    let (w1, w2) = (radius * half.sin() - 2.0, TOP * half.sin() - 2.0);
    let outline = polygon(&[at(-w1, 0.0), at(w1, 0.0), at(w2, slant), at(-w2, slant)])?;
    // The pane is stored lying flat at the origin; this matrix leans it against the lamp.
    let pane = raise(shapes, &level(0.0), &[outline], GLASS)?;
    let lean = Matrix { x: Vec3::Y, y: up, z: out, origin: Vec3::new(near, 0.0, LOW) };
    let corner = |r: f64, z: f64| Vec3::new(r * half.cos(), r * half.sin(), z);
    let strip = rod(shapes, corner(radius + 1.0, LOW), corner(TOP + 1.0, HIGH), 2.6)?;
    let rim = rod(shapes, Vec3::new(near + 1.0, -w1 - 1.0, LOW), Vec3::new(near + 1.0, w1 + 1.0, LOW), 3.0)?;

    stage.step("Places", format!("{panes} panes, each turned one share of a circle, the two glasses by turns."));
    let around = |k: u32| turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, TAU * f64::from(k) / f64::from(panes));
    let foot = model.part("Foot", foot, brass);
    let stem = model.part("Stem", stem, black);
    let socket = model.part("Socket", socket, black);
    let bulb = model.part("Bulb", bulb, glow);
    let cap = model.part("Cap", cap, brass);
    let top_rod = model.part("Shade rod", top_rod, brass);
    for part in [foot, stem, socket, bulb, cap, top_rod] {
        model.place(part, Matrix::IDENTITY);
    }
    let glass = [model.part("Pane", pane.clone(), pane_looks[0]), model.part("Other pane", pane, pane_looks[1])];
    let strip = model.part("Strip", strip, brass);
    let rim = model.part("Rim", rim, brass);
    // The pane before the last looks at the one who opens the design: it is a clear one, so that the bulb shows.
    let clear = usize::from(second.0 == Look::Clear);
    for k in 0..panes {
        model.place(glass[(k as usize + 1 + clear) % 2], lean.then(&around(k)?));
        model.place(strip, around(k)?);
        model.place(rim, around(k)?);
    }

    stage.step("Write the GLB file", "The bodies, their looks and the places, then everything is read back.");
    let data = model.write("Lamp with a glass shade", &stage.shapes)?;
    let file = read(&data)?;
    file.proofs(stage, &model)?;
    let see_through =
        file.list("materials").iter().filter(|m| m.get("alphaMode").and_then(Json::as_text) == Some("BLEND"));
    stage.proof("See-through looks in the file", see_through.count() as f64, "", 2.0);
    let metal = file.list("materials").iter().filter(|m| {
        let surface = m.get("pbrMetallicRoughness");
        surface.and_then(|s| s.get("metallicFactor")).and_then(Json::as_number) == Some(1.0)
    });
    stage.proof("Metal looks in the file", metal.count() as f64, "", 1.0);
    // A trapezoid times its thickness, against the triangles that the file holds.
    stage.proof("Volume of a pane in the file", file.volume(glass[0])?, "mm³", (w1 + w2) * slant * GLASS);

    stage.step("Show what the file holds", "Every body at the places read from the file.");
    file.show(stage, &model)
}
