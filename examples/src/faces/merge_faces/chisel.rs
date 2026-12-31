// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The handle of a chisel, turned in straight pieces: merged into one free surface, it runs smoothly through the hand.

use crate::draw::{at, block, polygon, raise, rod};
use crate::faces::history::pick::only;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut,
    face::merge_faces,
    join, measure,
    solid::{Revolve, revolve},
    surface::Surface,
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "chisel",
    name: "Chisel with a handle of one free surface",
    about: "The handle of a chisel was turned in straight pieces, so six cones lie one behind the other and the hand \
            feels every edge. One free surface takes their place. It stays within a tolerance of the cones, and its two \
            ends stay the same circles.",
    look_at: "In front the turned handle, its cones in two colours. Behind it the merged one: one face without an edge \
              from the ferrule to the hoop. With a larger tolerance it runs more softly, with a small one it keeps \
              nearer to the cones.",
    variants: &["neighbours on different surfaces become one free surface within a tolerance"],
    settings: &[
        Setting::length("tolerance", "Largest distance from the cones", 0.4, 0.15, 0.8),
        Setting::length("belly", "Radius of the belly", 10.0, 9.0, 11.5),
        Setting::length("waist", "Radius of the waist", 7.5, 7.0, 8.5),
    ],
    build,
};

/// How far the two chisels lie from the middle.
const ASIDE: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (belly, waist) = (values.number("belly")?, values.number("waist")?);
    let tolerance = values.number("tolerance")?;
    stage.step("Turned handles", "Six straight pieces: six cones that meet in five edges around the handle.");
    let places = [(0.0, 6.0), (9.0, 7.0), (21.0, belly - 0.4), (34.0, belly), (50.0, waist), (64.0, 9.0), (74.0, 7.5)];
    let front = handle(&mut stage.shapes, &places, -ASIDE)?;
    let back = handle(&mut stage.shapes, &places, ASIDE)?;
    let own = topology(&stage.shapes, &front)?;
    let shapes = &stage.shapes;
    let cones: Vec<u32> = (0..own.faces.len() as u32)
        .filter(|&face| !matches!(shapes.surfaces[own.faces[face as usize].surface as usize], Surface::Plane { .. }))
        .collect();
    let (mut light, mut dark) = (cones.clone(), Vec::new());
    light.sort_by(|a, b| own.faces[*a as usize].centre.x.total_cmp(&own.faces[*b as usize].centre.x));
    for k in (1..light.len()).rev().step_by(2) {
        dark.push(light.remove(k));
    }
    let ends: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !cones.contains(face)).collect();
    stage.show("Turned handle: ends", Look::Wood, only(&front, &own, &ends)?)?;
    stage.show("Turned handle: cones 2, 4 and 6", Look::Wood, only(&front, &own, &dark)?)?;
    stage.show("Turned handle: cones 1, 3 and 5", Look::Yellow, only(&front, &own, &light)?)?;

    stage.step("Merge", format!("One surface in place of the cones, at most {tolerance} mm away from them."));
    let before = topology(&stage.shapes, &back)?;
    let round: Vec<u32> = (0..before.faces.len() as u32)
        .filter(|&face| {
            !matches!(stage.shapes.surfaces[before.faces[face as usize].surface as usize], Surface::Plane { .. })
        })
        .collect();
    let (merged, distance) = merge_faces(&mut stage.shapes, &back, &before, &round, tolerance)?;
    let after = topology(&stage.shapes, &merged)?;
    let (old, new) = (measure(&stage.shapes, &back)?, measure(&stage.shapes, &merged)?);
    let area: f64 = round.iter().map(|&face| before.faces[face as usize].area).sum();
    stage.note("Largest distance from the cones", distance, "mm");
    stage.note("Volume of the turned handle", old.volume, "mm³");
    stage.note("Volume of the merged handle", new.volume, "mm³");
    stage.proof("Faces of the merged handle", after.faces.len() as f64, "", 3.0);
    stage.proof("Edges of the merged handle", after.edges.len() as f64, "", 2.0);
    let stays = distance <= tolerance && (new.volume - old.volume).abs() <= distance * area;
    stage.proof("Within the tolerance (1: yes)", f64::from(u8::from(stays)), "", 1.0);
    stage.show("Merged handle", Look::Wood, merged)?;
    stage.before("Handle before merging", back)?;

    stage.step("Blades", "A ferrule in front, a hoop where the mallet strikes, and the blade.");
    for (name, y) in [("Turned", -ASIDE), ("Merged", ASIDE)] {
        let shapes = &mut stage.shapes;
        let ferrule = rod(shapes, Vec3::new(-8.0, y, 0.0), Vec3::new(0.0, y, 0.0), 6.0)?;
        let hoop = rod(shapes, Vec3::new(74.0, y, 0.0), Vec3::new(79.0, y, 0.0), 8.2)?;
        let blade = blade(shapes, y)?;
        stage.show(format!("{name}: ferrule"), Look::Brass, ferrule)?;
        stage.show(format!("{name}: hoop"), Look::Black, hoop)?;
        stage.show(format!("{name}: blade"), Look::Steel, blade)?;
    }
    Ok(())
}

/// The body that these places, each a length along x and a radius, make around an axis beside the middle.
fn handle(shapes: &mut Shapes, places: &[(f64, f64)], y: f64) -> Result<Body> {
    let mut corners = vec![at(places[0].0, 0.0), at(places[places.len() - 1].0, 0.0)];
    corners.extend(places.iter().rev().map(|&(x, radius)| at(x, radius)));
    let origin = Vec3::Y * y;
    let step = Revolve {
        place: Frame { origin, ..Frame::WORLD },
        borders: &[polygon(&corners)?],
        axis: Axis { origin, direction: Vec3::X },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    revolve(shapes, &step)
}

/// A flat blade with a shoulder and a slanted edge.
fn blade(shapes: &mut Shapes, y: f64) -> Result<Body> {
    let shoulder = rod(shapes, Vec3::new(-12.0, y, 0.0), Vec3::new(-8.0, y, 0.0), 4.8)?;
    let neck = rod(shapes, Vec3::new(-28.0, y, 0.0), Vec3::new(-11.0, y, 0.0), 2.2)?;
    let flat = block(shapes, Vec3::new(-78.0, y - 6.0, -1.5), Vec3::new(-24.0, y + 6.0, 1.5))?;
    let whole = join(shapes, &[&shoulder, &neck, &flat])?;
    let side = Frame { origin: Vec3::Y * (y - 7.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let wedge = polygon(&[at(-79.0, -1.2), at(-71.0, 2.0), at(-79.0, 2.0)])?;
    let tool = raise(shapes, &side, &[wedge], -14.0)?;
    cut(shapes, &whole, &[&tool])
}
