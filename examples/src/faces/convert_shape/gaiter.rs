// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rubber gaiter: one spline face with folds, divided where it folds and where it closes.

use super::{alone, shifted};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    convert::{Division, divided, exact, recognised},
    curve::{Curve, Segment, Spline},
    measure,
    solid::{Revolve, revolve},
    surface::{Surface, thicken},
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "gaiter",
    name: "Gaiter of a drive shaft",
    about: "The rubber gaiter of a joint comes as one single spline face, although it folds a dozen times and goes all \
            around. Many programs cannot work with such a face. It is divided at each fold into plain rings, and each \
            ring into halves that have no seam.",
    look_at: "Behind stands the gaiter with its one face. In front its rings are pulled apart: blue ones widen, white \
              ones narrow, and each is opened in halves. Every ring turns out to be a piece of a cone.",
    variants: &[
        "faces divided by angle, area, at a seam or at a kink",
        "NURBS faces recognised as planes, cylinders, cones, balls, rings",
    ],
    settings: &[
        Setting::count("folds", "Folds", 5, 3, 7),
        Setting::length("depth", "Depth of a fold", 9.0, 5.0, 12.0),
        Setting::length("gap", "Rings pulled apart by", 9.0, 3.0, 12.0),
        Setting::count("halves", "Parts around", 2, 2, 4),
    ],
    build,
};

/// Radii at the small and at the wide end, height, and thickness of the rubber.
const SMALL: f64 = 14.0;
const WIDE: f64 = 34.0;
const HEIGHT: f64 = 80.0;
const WALL: f64 = 1.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (folds, depth) = (values.count("folds")? as usize, values.number("depth")?);
    let gap = values.number("gap")?;

    stage.step("One face", "A zigzag line of degree 1 turns around the axis: a single spline surface with folds.");
    let points: Vec<Vec3> = (0..=2 * folds)
        .map(|k| {
            let share = k as f64 / (2 * folds) as f64;
            let middle = WIDE + (SMALL - WIDE) * share;
            Vec3::new(middle + if k % 2 == 1 { depth } else { 0.0 }, HEIGHT * share, 0.0)
        })
        .collect();
    let count = points.len();
    let mut knots = vec![0.0];
    knots.extend((0..count).map(|k| k as f64));
    knots.push((count - 1) as f64);
    let line = Spline { degree: 1, knots, points: points.clone(), weights: Vec::new() };
    let line = Segment { curve: Curve::Spline(Arc::new(line)), start: 0.0, end: (count - 1) as f64 };
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = echoes_kernel::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let outline = [vec![(0, line)]];
    let step = Revolve { place, borders: &outline, axis, start: 0.0, end: TAU, solid: false };
    let skin = revolve(&mut stage.shapes, &step)?;
    let whole = thicken(&mut stage.shapes, &skin, -WALL, false)?;
    let behind = shifted(&mut stage.shapes, &whole, Vec3::new(-105.0, 0.0, 0.0))?;
    stage.show("Gaiter with one face", Look::Black, behind)?;
    let shaft = rod(&mut stage.shapes, Vec3::new(-105.0, 0.0, -12.0), Vec3::new(-105.0, 0.0, HEIGHT + 30.0), 11.0)?;
    stage.show("Shaft", Look::Steel, shaft)?;

    stage.step("Divided at the folds", "Each fold is a kink of the surface: a cut goes all around there.");
    let table = exact(&stage.shapes, &skin)?;
    let rings = divided(&table, Division::Kink(5f64.to_radians()))?;
    stage.proof("Rings", rings.body.faces.len() as f64, "", 2.0 * folds as f64);

    stage.step("Divided where they close", "Each ring gets as many parts as wanted and loses its seam.");
    let parts = divided(&rings.body, Division::Closed(values.count("halves")? as usize))?;
    stage.proof(
        "Parts",
        parts.body.faces.len() as f64,
        "",
        (rings.body.faces.len() * values.count("halves")? as usize) as f64,
    );

    stage.step("Recognised", "Now each part is one plain shape: a piece of a cone.");
    let known = recognised(&parts.body, 1e-6)?.body;
    let cones = known.faces.iter().filter(|face| matches!(face.surface, Surface::Cone { .. })).count();
    stage.proof("Parts that are cones", cones as f64, "", parts.body.faces.len() as f64);

    let mut area = 0.0;
    let mut groups = [Vec::new(), Vec::new()];
    for face in 0..known.faces.len() {
        let sheet = alone(&mut stage.shapes, &known, &[face])?;
        let size = measure(&stage.shapes, &sheet)?;
        area += size.area;
        let ring = (size.centre.z / HEIGHT * 2.0 * folds as f64).floor();
        let solid = thicken(&mut stage.shapes, &sheet, -WALL, false)?;
        let out = Vec3::new(size.centre.x, size.centre.y, 0.0);
        let out = out.unit().ok_or_else(|| Error::broken("a part around the whole axis"))?;
        let by = out * gap + Vec3::Z * (gap * (ring - folds as f64));
        groups[ring as usize % 2].push(shifted(&mut stage.shapes, &solid, by)?);
    }
    for ((bodies, look), name) in
        groups.iter().zip([Look::Blue, Look::White]).zip(["Widening rings", "Narrowing rings"])
    {
        stage.show(name, look, crate::draw::together(bodies)?)?;
    }
    let cone = |pair: &[Vec3]| PI * (pair[0].x + pair[1].x) * (pair[1] - pair[0]).length();
    stage.proof("Area of all parts", area, "mm²", points.windows(2).map(cone).sum());
    Ok(())
}
