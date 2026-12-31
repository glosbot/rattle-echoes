// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stand for pens with five different corners: rounded to one width, not to one radius.

use super::same;
use crate::draw::{at, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Mesh, Result, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    measure, topology,
};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "pen_stand",
    name: "Pen stand with roundings of one width",
    about: "A stand for pens whose five upright edges have angles from 40 to 160 degrees. With one radius a sharp corner \
            gets a broad rounding and a flat one hardly any. Given as a chord, the width, all five look equally wide, and \
            the radius is worked out for each edge.",
    look_at: "In front lie two slices of the stand with their roundings in red: the left one by chord, the right one with \
              one radius. A white line joins the two places where each rounding meets the flat faces. Left the five lines \
              are equally long, right they are not.",
    variants: &["as wide as a given chord instead of a radius"],
    settings: &[
        Setting::length("width", "Width of the roundings, as a chord", 9.0, 3.0, 10.0),
        Setting::length("height", "Height of the stand", 32.0, 24.0, 45.0),
    ],
    build,
};

/// The outline, counter-clockwise: 40, 90, 150, 100 and 160 degrees.
const CORNERS: [(f64, f64); 5] = [(100.0, 60.0), (0.0, 60.0), (0.0, 40.0), (20.0, 5.359), (46.27, 14.921)];
/// How thick the two slices are.
const SLICE: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, height) = (values.number("width")?, values.number("height")?);
    // At one radius a corner of 90 degrees gets the same rounding as with the chord
    let radius = width / 2f64.sqrt();

    stage.step("Sharp slices", "Two slices of the stand, to try both ways of giving a rounding.");
    let by_chord = slice(stage, "by chord", Vec3::ZERO, Radius::Chord(width), width, SLICE)?;
    let beside = Vec3::X * 125.0;
    let by_radius = slice(stage, "one radius", beside, Radius::Constant(radius), width, SLICE)?;
    for (number, angle) in angles().into_iter().enumerate() {
        let half = angle / 2.0;
        stage.note(
            format!("Corner {} of {:.0} degrees: width with one radius", number + 1, angle.to_degrees()),
            2.0 * radius * half.cos(),
            "mm",
        );
    }
    stage.proof("Volume of the slice by chord", by_chord.0, "mm³", by_chord.1);
    stage.proof("Volume of the slice with one radius", by_radius.0, "mm³", by_radius.1);

    stage.step(
        "Stand",
        format!("{height} mm high, its five upright edges {width} mm wide, with three blind holes for pens."),
    );
    let behind = Vec3::new(62.0, 90.0, 0.0);
    let sharp = prism(stage, behind, height)?;
    let body = rounded(stage, &sharp, Radius::Chord(width))?;
    let holes = [(22.0, 40.0), (45.0, 43.0), (68.0, 48.0)].map(|(x, y)| behind + Vec3::new(x, y, 8.0));
    let mut tools = Vec::new();
    for place in holes {
        tools.push(rod(&mut stage.shapes, place, place + Vec3::Z * 50.0, 5.0)?);
    }
    let body = cut(&stage.shapes, &body, &tools.iter().collect::<Vec<_>>())?;
    // Area of the outline times height, less the corners, less three holes of 5 mm radius down to 8 mm above the floor
    let full = measure(&stage.shapes, &sharp)?.volume;
    let lost: f64 = angles().into_iter().map(|angle| taken(width / (2.0 * (angle / 2.0).cos()), angle) * height).sum();
    let wanted = full - lost - 3.0 * PI * 25.0 * (height - 8.0);
    stage.proof("Volume of the stand", measure(&stage.shapes, &body)?.volume, "mm³", wanted);
    stage.show("Pen stand", Look::Wood, body)?;
    for ((place, look), name) in
        holes.into_iter().zip([Look::Blue, Look::Green, Look::Black]).zip(["Blue pen", "Green pen", "Black pen"])
    {
        let pen = rod(&mut stage.shapes, place, place + Vec3::Z * (height + 45.0), 4.0)?;
        stage.show(name, look, pen)?;
    }
    Ok(())
}

/// What a rounding of this radius takes from a corner with this angle, for each mm of the edge.
fn taken(radius: f64, angle: f64) -> f64 {
    radius * radius * (1.0 / (angle / 2.0).tan() - (PI - angle) / 2.0)
}

/// The angle of the material at each corner.
fn angles() -> [f64; 5] {
    std::array::from_fn(|i| {
        let (back, on) = sides(i);
        back.dot(on).clamp(-1.0, 1.0).acos()
    })
}

/// The directions from a corner to the one before and the one after it.
fn sides(i: usize) -> (Vec3, Vec3) {
    let corner = |k: usize| at(CORNERS[k % 5].0, CORNERS[k % 5].1);
    let way = |to: Vec3| (to - corner(i)).unit().unwrap_or(Vec3::X);
    (way(corner(i + 4)), way(corner(i + 1)))
}

fn prism(stage: &mut Stage, place: Vec3, height: f64) -> Result<Body> {
    let corners = CORNERS.map(|(x, y)| at(x, y) + place);
    raise(&mut stage.shapes, &level(0.0), &[polygon(&corners)?], height)
}

/// All five upright edges, rounded in one step.
fn rounded(stage: &mut Stage, sharp: &Body, radius: Radius) -> Result<Body> {
    let faces = topology(&stage.shapes, sharp)?;
    let upright = |edge: &echoes_kernel::Edge| {
        let (from, to) = (edge.curve.start_point(), edge.curve.end_point());
        same(from.x, to.x) && same(from.y, to.y)
    };
    let edges = (0..).zip(&faces.edges).filter(|(_, edge)| upright(edge)).map(|(number, _)| number).collect();
    let rounding = Rounding { edges, radius, smooth: false };
    fillet(&mut stage.shapes, sharp, &faces, &[rounding], true)
}

/// A rounded slice with its roundings painted and their chords drawn. Returns its volume and what it should be.
fn slice(stage: &mut Stage, name: &str, place: Vec3, radius: Radius, width: f64, thick: f64) -> Result<(f64, f64)> {
    let sharp = prism(stage, place, thick)?;
    stage.before(format!("Sharp slice, {name}"), sharp.clone())?;
    let body = rounded(stage, &sharp, radius.clone())?;
    let mut lost = 0.0;
    let mut chords = Vec::new();
    for (i, angle) in angles().into_iter().enumerate() {
        let half = angle / 2.0;
        let r = match radius {
            Radius::Chord(_) => width / (2.0 * half.cos()),
            _ => width / 2f64.sqrt(),
        };
        lost += taken(r, angle) * thick;
        // Both places where the rounding meets the flat faces, on the top of the slice
        let corner = at(CORNERS[i].0, CORNERS[i].1) + place + Vec3::Z * (thick + 0.2);
        let (back, on) = sides(i);
        let (one, two) = (corner + back * (r / half.tan()), corner + on * (r / half.tan()));
        chords.push(rod(&mut stage.shapes, one, two, 0.8)?);
    }
    let wanted = measure(&stage.shapes, &sharp)?.volume - lost;
    let volume = measure(&stage.shapes, &body)?.volume;
    painted(stage, &format!("Slice, {name}"), &sharp, &body, Look::Wood)?;
    stage.show(format!("Widths, {name}"), Look::White, crate::draw::together(&chords)?)?;
    Ok((volume, wanted))
}

/// Shows a rounded body as two skins: the faces that the sharp one had already, and the new ones in red.
fn painted(stage: &mut Stage, name: &str, sharp: &Body, round: &Body, old: Look) -> Result<()> {
    let had: BTreeSet<u32> = sharp.mesh.surfaces.iter().copied().collect();
    for (what, look, added) in [("faces that stayed", old, false), ("new round faces", Look::Red, true)] {
        let mut mesh = Mesh::default();
        let mut numbers = BTreeMap::new();
        for (triangle, surface) in round.mesh.triangles.iter().zip(&round.mesh.surfaces) {
            if had.contains(surface) == added {
                continue;
            }
            let own = triangle.map(|corner| {
                *numbers.entry(corner).or_insert_with(|| {
                    mesh.points.push(round.mesh.points[corner as usize]);
                    mesh.points.len() as u32 - 1
                })
            });
            mesh.triangles.push(own);
            mesh.surfaces.push(*surface);
        }
        stage.show(format!("{name}: {what}"), look, Body { mesh, solid: false })?;
    }
    Ok(())
}
