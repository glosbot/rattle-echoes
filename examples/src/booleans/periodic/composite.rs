// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A fibre composite as a simulation sees it: a repeating cell of resin around one round fibre.

use super::{placed, share};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, cut, split::partition::common_face};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "composite",
    name: "Fibre composite cells",
    about: "A plate of clear resin with round fibres in rows, built from one cell that repeats. Each fibre sticks out \
            a little. Common faces join fibre to resin along the round wall, only as far as they touch, and cell to \
            cell across the flat sides.",
    look_at: "One cell is pulled out in front: the red walls are what its neighbours share with it. One fibre is \
              lifted, and between it and its hole floats the red face that the two shared: as high as the resin, not as high \
              as the fibre.",
    variants: &["neighbours that share one common face, for simulation"],
    settings: &[
        Setting::length("cell", "Side of a cell", 22.0, 16.0, 28.0),
        Setting::length("fibre", "Diameter of a fibre", 12.0, 7.0, 14.0),
        Setting::length("out", "How far the fibres stick out", 6.0, 0.0, 10.0),
        Setting::count("columns", "Cells in a row", 4, 3, 5),
        Setting::count("rows", "Rows", 3, 2, 4),
    ],
    build,
};

const HIGH: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cell, radius) = (values.number("cell")?, values.number("fibre")? / 2.0);
    let (out, columns, rows) = (values.number("out")?, values.count("columns")?, values.count("rows")?);

    stage.step("One cell", format!("A square of resin, {cell} mm wide, with a hole that a fibre fills."));
    let shapes = &mut stage.shapes;
    let solid = block(shapes, Vec3::ZERO, Vec3::new(cell, cell, HIGH))?;
    let middle = Vec3::new(cell / 2.0, cell / 2.0, 0.0);
    let drill = rod(shapes, middle - Vec3::Z, middle + Vec3::Z * (HIGH + 1.0), radius)?;
    let resin = cut(shapes, &solid, &[&drill])?;
    let fibre = rod(shapes, middle, middle + Vec3::Z * (HIGH + out), radius)?;

    stage.step("Repeat it", format!("{columns} by {rows} cells side by side."));
    // For each place the resin and then the fibre.
    let mut bodies = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let place = Vec3::new(f64::from(column), f64::from(row), 0.0) * cell;
            bodies.push(placed(stage, &resin, place)?);
            bodies.push(placed(stage, &fibre, place)?);
        }
    }

    stage.step("Common faces", "Resin and fibre, and neighbouring cells, get one face in common where they touch.");
    let net = share(&mut stage.shapes, &bodies)?;
    let count = rows * columns;
    let sides = rows * (columns - 1) + columns * (rows - 1);
    let area = f64::from(sides) * cell * HIGH + f64::from(count) * 2.0 * PI * radius * HIGH;
    net.prove(stage, sides + count, area)?;

    stage.step("Take apart", "A cell of the front row comes forward; behind, a fibre and its common face are lifted.");
    let (pulled, lifted) = (2, 2 * (columns * (rows - 1) + columns - 2) + 1);
    let prints = net.prints(&mut stage.shapes, pulled, |other| other != pulled + 1)?;
    // The face that the lifted fibre shares with the resin around it, drawn on its way out.
    let around = net.shared.iter().find(|shared| shared.bodies == [lifted - 1, lifted]);
    let around = around.ok_or_else(|| Error::broken("a fibre without a common face"))?;
    let sleeve = common_face(&mut stage.shapes, &net.cells[lifted as usize], around)?;
    let sleeve = placed(stage, &sleeve, Vec3::Z * (HIGH + 2.0))?;
    for (number, body) in (0..).zip(&net.cells) {
        let (kind, look) = if number % 2 == 0 { ("Resin", Look::Clear) } else { ("Fibre", Look::Black) };
        let way = if number / 2 == pulled / 2 {
            Vec3::Y * (-cell - 8.0)
        } else if number == lifted {
            Vec3::Z * (2.0 * HIGH + 6.0)
        } else {
            Vec3::ZERO
        };
        let body = placed(stage, body, way)?;
        stage.show(format!("{kind} {}", number / 2 + 1), look, body)?;
    }
    stage.show("Common faces of the pulled cell", Look::Red, prints)?;
    stage.show("Common face of the lifted fibre", Look::Red, sleeve)
}
