// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A faceted lamp from loose triangles that do not quite meet.

use super::turned::aside;
use crate::draw::{circle, level, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3, cut,
    file::faces::{Piece, sew},
    join, measure, moved,
    solid::sphere,
    surface::{Surface, stitch_pieces},
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "lamp",
    name: "Faceted lamp",
    about: "A lamp shade folded from flat triangles. Every face is drawn alone, with its corners a little off, as if \
            measured by hand. Sewing joins borders that lie within the allowed gap of each other.",
    look_at: "Behind the lamp its faces fly apart, each on its own. Make the allowed gap large and the corners go \
              further astray; the shade still closes.",
    variants: &["from single faces with outlines, sewn within a limit"],
    settings: &[
        Setting::count("sides", "Corners of every ring", 7, 5, 10),
        Setting::factor("limit", "Allowed gap, in millimetres", 0.2, 0.05, 0.4),
        Setting::factor("belly", "Width of the shade, as a share", 1.0, 0.8, 1.3),
        Setting::length("tall", "Height of the shade", 130.0, 100.0, 170.0),
    ],
    build,
};

/// Width and height of the rings from the bottom, as shares.
const RINGS: [(f64, f64); 5] = [(0.45, 0.0), (0.85, 0.2), (1.0, 0.45), (0.72, 0.75), (0.34, 1.0)];
const WIDTH: f64 = 65.0;
/// Where the shade begins above the table.
const FOOT: f64 = 62.0;

/// The corners of every face of the shade, ring by ring; neighbouring rings are turned against each other.
fn corners(sides: u32, wide: f64, tall: f64) -> Vec<Vec<Vec3>> {
    let point = |ring: usize, k: u32| {
        let (r, z) = RINGS[ring];
        let angle = TAU * (f64::from(k) + 0.5 * (ring % 2) as f64) / f64::from(sides);
        Vec3::new(r * wide * angle.cos(), r * wide * angle.sin(), FOOT + z * tall)
    };
    let mut faces = vec![(0..sides).rev().map(|k| point(0, k)).collect::<Vec<_>>()];
    for ring in 0..RINGS.len() - 1 {
        for k in 0..sides {
            let turned = (ring % 2) as u32;
            faces.push(vec![point(ring, k), point(ring, k + 1), point(ring + 1, k + turned)]);
            faces.push(vec![point(ring + 1, k + turned), point(ring, k + 1), point(ring + 1, k + turned + 1)]);
        }
    }
    faces.push((0..sides).map(|k| point(RINGS.len() - 1, k)).collect());
    faces
}

/// A loose face in the plane of its corners, with each corner pushed towards the middle by some of `astray`.
fn face(corners: &[Vec3], astray: f64, seed: &mut u32) -> Result<Piece> {
    let middle = corners.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / corners.len() as f64;
    let mut own = Vec::new();
    for p in corners {
        *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let share = f64::from(*seed >> 16 & 1023) / 1023.0;
        let way = (middle - *p).unit().ok_or_else(|| Error::argument("a corner in the middle"))?;
        own.push(*p + way * (astray * share));
    }
    let normal = (own[1] - own[0]).cross(own[2] - own[0]);
    let frame = Frame::around(own[0], normal).ok_or_else(|| Error::argument("a face without area"))?;
    let sides = own.iter().zip(own.iter().cycle().skip(1)).map(|(a, b)| line(*a, *b));
    Ok(Piece { surface: Surface::Plane { frame }, borders: vec![sides.collect::<Result<Vec<_>>>()?] })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, limit) = (values.count("sides")?, values.number("limit")?);
    let (wide, tall) = (values.number("belly")? * WIDTH, values.number("tall")?);
    let outlines = corners(sides, wide, tall);
    let mut seed = 7;
    let loose = outlines.iter().map(|corners| face(corners, 0.45 * limit, &mut seed)).collect::<Result<Vec<_>>>()?;

    stage.step("Faces", format!("{} flat faces, their corners up to {:.2} mm astray.", loose.len(), 0.45 * limit));
    stage.step("Sew within the limit", format!("Borders that run within {limit} mm of each other become one edge."));
    let sewn = sew(&mut stage.shapes, &loose, limit)?;
    stage.note("Largest gap that was closed", sewn.gap, "mm");
    // With less than the gap allowed, the same faces must be refused.
    let refused = sew(&mut stage.shapes.clone(), &loose, sewn.gap * 0.5).is_err();
    stage.proof("Refused with half of that allowed", f64::from(u8::from(refused)), "", 1.0);
    let counts = topology(&stage.shapes, &sewn.body)?;
    let n = f64::from(sides);
    stage.proof("Faces", counts.faces.len() as f64, "", 8.0 * n + 2.0);
    stage.proof("Edges, each between two faces", counts.edges.len() as f64, "", 13.0 * n);
    stage.proof("Corners", counts.corners.len() as f64, "", 5.0 * n);
    stage.note("Volume of the shade", measure(&stage.shapes, &sewn.body)?.volume, "mm³");
    stage.before("Shade as it was sewn, solid", sewn.body.clone())?;

    stage.step(
        "Hollow",
        "A smaller copy is cut out of the sewn solid, and an opening for the stem, so a thin shade stays.",
    );
    let centre = Vec3::Z * (FOOT + tall * 0.45);
    let inside = moved(&mut stage.shapes, &sewn.body, &aside(0.95, centre * 0.05))?;
    let opening = rod(&mut stage.shapes, Vec3::Z * (FOOT - 5.0), Vec3::Z * (FOOT + tall * 0.2), 14.0)?;
    let shade = cut(&stage.shapes, &sewn.body, &[&inside, &opening])?;
    stage.show("Shade", Look::Clear, shade)?;

    stage.step("Foot and bulb", "A round foot with a stem through the shade, a socket, the bulb, and a knob on top.");
    let base = raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::ZERO, wide * 0.7)], 8.0)?;
    let stem = rod(&mut stage.shapes, Vec3::Z * 8.0, Vec3::Z * (FOOT - 5.0), 6.0)?;
    let collar = raise(&mut stage.shapes, &level(FOOT - 5.0), &[circle(Vec3::ZERO, wide * RINGS[0].0 * 0.7)], 5.0)?;
    let foot: Body = join(&stage.shapes, &[&base, &stem, &collar])?;
    stage.show("Foot", Look::Brass, foot)?;
    let socket = rod(&mut stage.shapes, Vec3::Z * FOOT, Vec3::Z * (FOOT + tall * 0.25), 9.0)?;
    stage.show("Socket", Look::Brass, socket)?;
    let glow = tall * 0.17;
    let bulb = sphere(&mut stage.shapes, Vec3::Z * (FOOT + tall * 0.25 + glow), glow)?;
    stage.show("Bulb", Look::Yellow, bulb)?;
    let knob = sphere(&mut stage.shapes, Vec3::Z * (FOOT + tall + 7.0), 7.0)?;
    stage.show("Knob", Look::Brass, knob)?;

    stage.step("Faces apart", "Behind the lamp every face on its own, drawn away from the middle.");
    let place = Vec3::new(-wide * 2.4, wide * 1.6, 35.0);
    for (number, piece) in loose.iter().enumerate() {
        let alone = stitch_pieces(&mut stage.shapes, std::slice::from_ref(piece), 1e-5, false)?;
        let one = &alone.bodies[0];
        let out = measure(&stage.shapes, one)?.centre - centre;
        // Made smaller, so that the lamp stays the largest thing.
        let way = aside(0.6, place + (centre + out * 0.45) * 0.6);
        let one = moved(&mut stage.shapes, one, &way)?;
        // Ring by ring another colour.
        let band = (number + usize::try_from(2 * sides).unwrap_or(1) - 1) / (2 * sides as usize);
        let look = [Look::Red, Look::Copper, Look::Yellow, Look::Green, Look::Blue, Look::Red][band.min(5)];
        stage.show(format!("Face {}", number + 1), look, one)?;
    }
    Ok(())
}
