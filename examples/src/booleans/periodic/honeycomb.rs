// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A honeycomb panel: six-sided tubes between two thin plates, all with common faces.

use super::{placed, share};
use crate::draw::{at, block, level, polygon, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Matrix, Result, Shapes, Vec3, moved, topology, turn};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "honeycomb",
    name: "Honeycomb sandwich panel",
    about: "A light panel: a core of six-sided tubes between two thin skins, glued together. Each tube is its own \
            solid. Common faces tie them into one net: every wall between two tubes once, and the ring of each tube on \
            both skins.",
    look_at: "One tube floats above its place; the red faces around the gap and under it are what it had in common. \
              The top skin lies turned over on the right: every tube has left its ring on it, drawn with lines. Make the cells larger.",
    variants: &["neighbours that share one common face, for simulation"],
    settings: &[
        Setting::length("side", "Side of a cell", 10.0, 7.0, 13.0),
        Setting::length("wall", "Thickness of a cell wall", 1.5, 0.8, 2.5),
        Setting::length("height", "Height of the core", 16.0, 8.0, 24.0),
        Setting::count("columns", "Cells in a row", 4, 3, 5),
        Setting::count("rows", "Rows", 3, 2, 4),
    ],
    build,
};

/// Thickness of a skin, and how far it reaches beyond the core.
const SKIN: f64 = 2.0;
const MARGIN: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, wall, height) = (values.number("side")?, values.number("wall")?, values.number("height")?);
    let (columns, rows) = (values.count("columns")?, values.count("rows")?);
    let across = side * 3.0_f64.sqrt();
    // Two walls of neighbours make one wall of the panel, so each tube is half as thick.
    let hole = side - wall / 3.0_f64.sqrt();

    stage.step("Core", format!("{} tubes with a side of {side} mm, packed like the cells of a comb.", columns * rows));
    let ring = |radius: f64, back: bool| {
        let mut corners: Vec<Vec3> = (0..6)
            .map(|corner| {
                let angle = PI / 6.0 + PI / 3.0 * f64::from(corner);
                at(radius * angle.cos(), radius * angle.sin())
            })
            .collect();
        if back {
            corners.reverse();
        }
        polygon(&corners)
    };
    let tube = raise(&mut stage.shapes, &level(0.0), &[ring(side, false)?, ring(hole, true)?], height)?;
    let mut bodies = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let x = across * (f64::from(column) + f64::from(row % 2) / 2.0);
            bodies.push(placed(stage, &tube, Vec3::new(x, 1.5 * side * f64::from(row), 0.0))?);
        }
    }

    stage.step("Skins", format!("A plate of {SKIN} mm below and one above."));
    let low = Vec3::new(-across / 2.0 - MARGIN, -side - MARGIN, -SKIN);
    let reach = 1.5 * side * f64::from(rows - 1) + side;
    let high = Vec3::new(across * f64::from(columns) + MARGIN, reach + MARGIN, 0.0);
    bodies.push(block(&mut stage.shapes, low, high)?);
    let lift = Vec3::Z * (height + SKIN);
    bodies.push(block(&mut stage.shapes, low + lift, high + lift)?);

    stage.step("Common faces", "Tubes and skins get one face wherever two of them touch.");
    let panel = share(&mut stage.shapes, &bodies)?;
    let count = rows * columns;
    let walls = rows * (columns - 1) + (rows - 1) * (2 * columns - 1);
    let ring_area = 1.5 * 3.0_f64.sqrt() * (side * side - hole * hole);
    let area = f64::from(walls) * side * height + f64::from(2 * count) * ring_area;
    panel.prove(stage, walls + 2 * count, area)?;

    stage.step("Taken apart", "One tube is lifted out, and the top skin is turned over beside the core.");
    let (bottom, top) = (count, count + 1);
    // The second tube of the front row.
    let chosen = 1;
    let prints = panel.prints(&mut stage.shapes, chosen, |other| other != top)?;
    for (number, cell) in (0..).zip(&panel.cells) {
        if number == chosen {
            let out = placed(stage, cell, Vec3::Z * (height + 9.0))?;
            stage.show("Tube lifted out", Look::Blue, out)?;
        } else if number == bottom {
            stage.show("Lower skin", Look::Aluminium, cell.clone())?;
        } else if number == top {
            let axis = Axis { origin: Vec3::new((low.x + high.x) / 2.0, 0.0, height + SKIN / 2.0), direction: Vec3::Y };
            let over = turn(&axis, PI)?;
            let way = Vec3::new(high.x - low.x + 12.0, 0.0, -height - SKIN);
            let over = Matrix { origin: over.origin + way, ..over };
            let skin = moved(&mut stage.shapes, cell, &over)?;
            let lines = level_edges(&mut stage.shapes, &skin, 0.5)?;
            stage.show("Upper skin, turned over", Look::Aluminium, skin)?;
            stage.mark("Rings on the upper skin", lines)?;
        } else {
            stage.show(format!("Tube {}", number + 1), Look::Brass, cell.clone())?;
        }
    }
    stage.show("Common faces of the lifted tube", Look::Red, prints)
}

/// The edges between two faces that lie level at one height, as thin wires.
fn level_edges(shapes: &mut Shapes, body: &Body, thickness: f64) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let flat = |edge: &&echoes_kernel::Edge| {
        let high = edge.curve.start_point().z;
        edge.faces.iter().all(|&face| (parts.faces[face as usize].centre.z - high).abs() < 1e-6)
    };
    wires(shapes, parts.edges.iter().filter(flat).map(|edge| &edge.curve), thickness)
}
