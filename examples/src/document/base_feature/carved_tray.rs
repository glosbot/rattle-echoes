// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tray with a place for a stone that was measured by hand: the points of the measurement become a body.

use crate::draw::{at, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, measure, moved, scale, surface::sew};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "carved_tray",
    name: "Tray for a found stone",
    about: "Somebody measured a stone: seven rings around it, twelve distances in each. A program draws smooth curves \
            through these numbers and makes a body of them. In the design this body is a cutter first, a little larger \
            than the stone, and then the stone itself, which lies in its own hollow.",
    look_at: "The stone floats above the tray; bring the distance to 0 and it lies in its place. The hollow is larger all \
              around by the play.",
    variants: &["a body made by a program, put into the design"],
    settings: &[
        Setting::length("play", "Play around the stone", 1.0, 0.5, 3.0),
        Setting::factor("sunk", "How deep it lies, as a share of its height", 0.4, 0.2, 0.5),
        Setting::length("apart", "Distance between stone and tray", 30.0, 0.0, 50.0),
        Setting::count("fine", "Points between two measured ones", 3, 1, 5),
    ],
    build,
};

/// The measured distances from the middle in mm: rings from the bottom to the top, twelve directions in each.
const MEASURED: [[f64; 12]; 7] = [
    [31.0, 30.0, 27.5, 24.0, 23.0, 25.0, 29.0, 30.0, 27.0, 24.5, 25.0, 28.5],
    [35.5, 33.0, 29.0, 25.5, 24.5, 27.5, 32.5, 33.0, 29.0, 26.0, 27.0, 32.0],
    [38.0, 35.5, 31.0, 27.0, 26.0, 29.5, 34.5, 35.0, 30.5, 27.5, 28.5, 34.0],
    [39.0, 36.0, 31.5, 27.5, 26.5, 30.0, 35.0, 35.5, 31.0, 28.0, 29.0, 34.5],
    [37.0, 34.0, 30.5, 26.5, 25.5, 28.5, 33.0, 34.0, 30.0, 26.5, 28.0, 33.0],
    [33.0, 31.0, 28.0, 25.0, 24.0, 26.0, 30.0, 31.5, 27.5, 24.5, 25.5, 30.0],
    [28.0, 27.0, 25.0, 23.0, 22.0, 23.5, 26.0, 27.5, 25.0, 22.5, 23.0, 26.0],
];
/// The heights of the two poles, seen from the middle.
const LOW: f64 = -19.0;
const HIGH: f64 = 21.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let play = values.number("play")?;
    let fine = values.count("fine")? + 1;

    stage
        .step("Stone from the measurement", format!("84 measured distances, and {} points between any two.", fine - 1));
    let stone = stone(&mut stage.shapes, fine)?;
    let size = measure(&stage.shapes, &stone)?;
    stage.note("Volume of the stone", size.volume, "mm³");

    // The top of the tray lies at 0; the stone goes down by the chosen share of its height.
    let down = LOW + (HIGH - LOW) * values.number("sunk")?;
    let sunk = Matrix { origin: Vec3::Z * -down, ..Matrix::IDENTITY };
    let apart = Matrix { origin: Vec3::Z * (values.number("apart")? - down), ..Matrix::IDENTITY };
    let shown = moved(&mut stage.shapes, &stone, &apart)?;
    stage.show("Stone", Look::Grey, shown)?;

    stage.step(
        "Cutter",
        format!("The same body, larger by {play} mm at its narrowest side, at the place where the stone will lie."),
    );
    let larger = moved(&mut stage.shapes, &stone, &scale(Vec3::ZERO, 1.0 + play / LOW.abs())?)?;
    let cutter = moved(&mut stage.shapes, &larger, &sunk)?;

    stage.step("Tray", "A plate with round corners, without the room that the cutter takes.");
    let (low, high) = (at(-52.0, -44.0), at(52.0, 44.0));
    let deep = (HIGH - LOW) * 0.5 + 8.0;
    let plate = raise(&mut stage.shapes, &level(-deep), &[rounded_rectangle(low, high, 9.0)?], deep)?;
    let tray = cut(&stage.shapes, &plate, &[&cutter])?;
    let hollow = measure(&stage.shapes, &plate)?.volume - measure(&stage.shapes, &tray)?.volume;
    stage.note("Volume of the hollow", hollow, "mm³");
    stage.tool("Cutter", cutter)?;
    stage.show("Tray", Look::Wood, tray)
}

/// The distance at a place between the measured ones, smooth from each to the next.
fn distance(ring: f64, direction: f64) -> f64 {
    let soft = |t: f64| t * t * (3.0 - 2.0 * t);
    let row = (ring.floor() as usize).min(5);
    let column = direction.floor() as usize % 12;
    let (down, across) = (soft(ring - row as f64), soft(direction.fract()));
    let along = |row: usize| MEASURED[row][column] * (1.0 - across) + MEASURED[row][(column + 1) % 12] * across;
    along(row) * (1.0 - down) + along(row + 1) * down
}

/// The stone around the origin, with `fine` pieces from one measured point to the next.
fn stone(shapes: &mut Shapes, fine: u32) -> Result<Body> {
    let (rings, points) = (6 * fine, 12 * fine);
    let place = |i: u32, j: u32| {
        // The rings lie at equal angles between the poles, so the measured distances count from the middle of a ball
        // that is flattened to the height of the stone.
        let up = PI * (f64::from(i) / f64::from(rings) * 0.8 + 0.1) - PI / 2.0;
        let around = TAU * f64::from(j) / f64::from(points);
        let wide = distance(f64::from(i) / f64::from(fine), f64::from(j) / f64::from(fine)) * up.cos().powf(0.6);
        let high = if up < 0.0 { -LOW } else { HIGH };
        Vec3::new(wide * around.cos(), wide * around.sin(), high * up.sin())
    };
    let mut faces = Vec::new();
    for j in 0..points {
        let next = (j + 1) % points;
        faces.push(vec![vec![Vec3::Z * LOW, place(0, next), place(0, j)]]);
        faces.push(vec![vec![Vec3::Z * HIGH, place(rings, j), place(rings, next)]]);
        for i in 0..rings {
            let [a, b, c, d] = [place(i, j), place(i, next), place(i + 1, next), place(i + 1, j)];
            faces.push(vec![vec![a, b, c]]);
            faces.push(vec![vec![a, c, d]]);
        }
    }
    sew(shapes, &faces)
}
