// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A faceted plant pot and its saucer: flat-faced bodies summed with an octahedron, which chamfers every edge and
//! makes the walls thicker by its size.

use crate::draw::{at, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{Hulled, hull, minkowski},
};

pub(super) const EXAMPLE: Example = Example {
    key: "planter",
    name: "Faceted plant pot with saucer",
    about: "A prism with a wider rim is summed with a small octahedron: the sum of two flat bodies has a chamfer on \
            every edge and is exact, with flat faces only. The pocket for the soil and the drain holes are cut \
            afterwards. The saucer is a flat prism summed the same way.",
    look_at: "The pot floats over its saucer, and a half of it stands beside it. Change the number of sides and the \
              size of the chamfer.",
    variants: &["of two flat-faced bodies"],
    settings: &[
        Setting::count("sides", "Sides", 6, 4, 9),
        Setting::length("radius", "Radius of the pot", 42.0, 30.0, 55.0),
        Setting::length("height", "Height of the pot", 70.0, 45.0, 100.0),
        Setting::length("chamfer", "Size of the octahedron", 3.0, 1.0, 5.0),
    ],
    build,
};

/// A prism over a regular polygon, between two heights.
fn prism(shapes: &mut Shapes, sides: u32, radius: f64, from: f64, to: f64) -> Result<Body> {
    let corners: Vec<Vec3> = (0..sides)
        .map(|i| {
            let angle = std::f64::consts::TAU * f64::from(i) / f64::from(sides);
            at(radius * angle.cos(), radius * angle.sin())
        })
        .collect();
    raise(shapes, &level(from), &[polygon(&corners)?], to - from)
}

/// The octahedron whose corners lie `size` from the origin along the axes.
fn octahedron(shapes: &mut Shapes, size: f64) -> Result<Body> {
    let points: Vec<Vec3> = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|way| [way * size, way * -size]).collect();
    hull(shapes, &[Hulled::Points(&points)])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, radius) = (values.count("sides")?, values.number("radius")?);
    let (height, size) = (values.number("height")?, values.number("chamfer")?);

    stage.step("Core", "A prism, and a rim 4 mm wider and 8 mm high at its top.");
    let body = prism(&mut stage.shapes, sides, radius, 0.0, height)?;
    let rim = prism(&mut stage.shapes, sides, radius + 4.0, height - 8.0, height)?;
    let core = join(&stage.shapes, &[&body, &rim])?;
    stage.before("Core", core.clone())?;

    stage.step("Sum", "The core summed with the octahedron: every edge gets a chamfer.");
    let jewel = octahedron(&mut stage.shapes, size)?;
    stage.tool("Octahedron", jewel.clone())?;
    let pot = minkowski(&mut stage.shapes, &core, &jewel)?;
    let outer = measure(&stage.shapes, &pot)?;
    stage.proof("Height of the sum", outer.high.z - outer.low.z, "mm", height + 2.0 * size);

    stage.step("Pocket", "The room for the soil, 3 mm inside the core, and drain holes in the floor.");
    let inside = prism(&mut stage.shapes, sides, radius - 3.0, 4.0 - size, height + size + 1.0)?;
    let mut tools = vec![inside];
    for i in 0..sides {
        let angle = std::f64::consts::TAU * (f64::from(i) + 0.5) / f64::from(sides);
        let place = Vec3::new(angle.cos(), angle.sin(), 0.0) * (radius * 0.4);
        tools.push(rod(&mut stage.shapes, place - Vec3::Z * (size + 2.0), place + Vec3::Z * 8.0, 3.5)?);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    let pot = cut(&stage.shapes, &pot, &tools)?;

    stage.step("Saucer", "A flat prism summed with an octahedron of 2 mm, with a recess for the pot.");
    let wide = radius + size + 6.0;
    let plate = prism(&mut stage.shapes, sides, wide, 0.0, 3.0)?;
    let little = octahedron(&mut stage.shapes, 2.0)?;
    let plate = minkowski(&mut stage.shapes, &plate, &little)?;
    let recess = prism(&mut stage.shapes, sides, wide - 3.0, 1.0, 9.0)?;
    let saucer = cut(&stage.shapes, &plate, &[&recess])?;

    let under = Matrix { origin: Vec3::Z * (-size - 22.0), ..Matrix::IDENTITY };
    let saucer = moved(&mut stage.shapes, &saucer, &under)?;
    stage.show("Pot", Look::Copper, pot.clone())?;
    stage.show("Saucer", Look::Grey, saucer)?;

    stage.step("Cut open", "Half a pot beside it: the walls and the floor.");
    let front = crate::draw::block(&mut stage.shapes, Vec3::new(-200.0, -200.0, -20.0), Vec3::new(200.0, 0.0, 200.0))?;
    let half = cut(&stage.shapes, &pot, &[&front])?;
    let aside = Matrix { origin: Vec3::X * (2.0 * wide + 20.0), ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Pot, cut open", Look::White, half)
}
