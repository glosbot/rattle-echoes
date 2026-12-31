// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the draughtsman of the pipe joint draws, in inches, with the holes once as blocks.

use super::dxf_help::{document, polyline};
use crate::draw::{at, circle, line};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    file::dxf::{self, Block, Dimension, Entity, Insert, Measured, Shape, Units},
};
use std::f64::consts::{PI, TAU};

/// One inch in millimetres.
pub(super) const INCH: f64 = 25.4;
/// Radii in inches: bore, pipe, raised face, bolt circle, bolt hole.
pub(super) const BORE: f64 = 1.1;
pub(super) const PIPE: f64 = 1.5;
pub(super) const FACE: f64 = 1.9;
pub(super) const RING: f64 = 2.375;
pub(super) const HOLE: f64 = 0.375;

/// The drawing in millimetres; the file holds it in inches.
pub(super) fn drawing(bolts: u32, rim: f64, rows: u32) -> Result<dxf::Document> {
    let ring =
        |layer: &str, radius: f64| Entity::new(layer, Shape::Curve(circle(Vec3::ZERO, radius * INCH)[0].1.clone()));
    let mut entities = vec![
        ring("OUTLINE", rim / INCH / 2.0),
        ring("OUTLINE", BORE),
        ring("FACE", FACE),
        ring("FACE", BORE),
        ring("PIPE", PIPE),
        ring("PIPE", BORE),
        ring("GASKET", FACE),
        ring("GASKET", BORE + 0.05),
    ];
    for i in 0..bolts {
        let angle = TAU * (f64::from(i) + 0.5) / f64::from(bolts);
        let out = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let place = Frame::new(out * (RING * INCH), Vec3::Z, out).ok_or_else(|| Error::broken("a place of a block"))?;
        entities.push(Entity::new("HOLES", Shape::Insert(Insert::new("BOLTHOLE", place))));
    }
    // The foot plate with round corners, drawn beside the flange: one polyline with bulges.
    let bulge = (PI / 8.0).tan();
    let (w, h, r) = (4.25 * INCH, (1.25 + f64::from(rows)) * INCH, 0.5 * INCH);
    let y = |y: f64| y - 9.0 * INCH;
    let plate = [
        (-w + r, y(-h), 0.0),
        (w - r, y(-h), bulge),
        (w, y(-h + r), 0.0),
        (w, y(h - r), bulge),
        (w - r, y(h), 0.0),
        (-w + r, y(h), bulge),
        (-w, y(h - r), 0.0),
        (-w, y(-h + r), bulge),
    ];
    entities.push(Entity::new("FOOT", polyline(&plate, true)));
    entities.push(Entity::new("FOOT", Shape::Curve(circle(at(0.0, y(0.0)), BORE * INCH)[0].1.clone())));
    // The anchor slot, once, placed in two columns and in rows.
    let first = Frame { origin: at(-3.25 * INCH, y(-(f64::from(rows) - 1.0) * INCH)), ..Frame::WORLD };
    let mut slots = Insert::new("SLOT", first);
    slots.count = [2, rows];
    slots.step = [6.5 * INCH, 2.0 * INCH];
    entities.push(Entity::new("SLOTS", Shape::Insert(slots)));
    // Centre lines and one size, which a cutting program does not want.
    let far = rim / 2.0 + 12.0;
    for (from, to) in [(at(-far, 0.0), at(far, 0.0)), (at(0.0, -far), at(0.0, far))] {
        entities.push(Entity::new("CENTRE", Shape::Curve(line(from, to)?)));
    }
    entities.push(ring("CENTRE", RING));
    let ends = [at(-BORE * INCH, 0.0), at(BORE * INCH, 0.0)];
    let size = Dimension {
        plane: Frame::WORLD,
        kind: Measured::Diameter { ends },
        words: "bore".into(),
        words_at: None,
        style: "Standard".into(),
        picture: None,
    };
    entities.push(Entity::new("SIZES", Shape::Dimension(size)));
    let layers = [
        ("OUTLINE", 5),
        ("HOLES", 1),
        ("SLOTS", 1),
        ("FACE", 3),
        ("PIPE", 3),
        ("GASKET", 3),
        ("FOOT", 5),
        ("CENTRE", 2),
        ("SIZES", 2),
    ];
    let mut file = document(Units::Inches, &layers, entities);
    let slot = [(-0.3, -0.25, 0.0), (0.3, -0.25, 1.0), (0.3, 0.25, 0.0), (-0.3, 0.25, 1.0)];
    let slot: Vec<_> = slot.iter().map(|&(x, y, b)| (x * INCH, y * INCH, b)).collect();
    let hole = circle(Vec3::ZERO, HOLE * INCH)[0].1.clone();
    for (name, shape) in [("BOLTHOLE", Shape::Curve(hole)), ("SLOT", polyline(&slot, true))] {
        // Layer 0 in a block stands for the layer of the place where it is put.
        file.blocks.push(Block { name: name.into(), base: Vec3::ZERO, entities: vec![Entity::new("0", shape)] });
    }
    Ok(file)
}
