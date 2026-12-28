// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One curved canopy roof four times, each with its net of control points: as drawn, with a higher degree, with more
//! knots, and with one point of the finer net pulled up.

use super::{directions, sheet};
use crate::draw::{dots, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, surface::SplineSurface};

pub(super) const EXAMPLE: Example = Example {
    key: "roofs",
    name: "Canopy roofs with their nets of control points",
    about: "Four small canopies with the same curved roof. A spline surface is steered by a net of points above it. \
            The operation raises the degree or inserts knots: the net gets more and more points and the roof does not \
            move at all. That is why one does it: with a finer net, pulling one point changes only a small part.",
    look_at: "Start at the back left and read like a page. In the front right roof one red point was pulled and only \
              a small bump rose. The arrows show the two directions of the surface and its front, the side that offsets go \
              to.",
    variants: &["raise the degree", "insert knots", "swap or reverse the directions"],
    settings: &[
        Setting::count("knots", "New knots in each direction", 3, 1, 4),
        Setting::length("pull", "Pull on the red point", 26.0, 8.0, 40.0),
        Setting::choice("turn", "Directions of all four", &["as drawn", "u and v swapped", "u turned round"]),
    ],
    build,
};

/// How far above its roof each net is drawn.
const ABOVE: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let knots = values.count("knots")?;
    let pull = values.number("pull")?;
    let turn = values.choice("turn")?;
    let turned = |surface: &SplineSurface| match turn {
        "u and v swapped" => surface.swapped(),
        "u turned round" => surface.reversed_u(),
        _ => surface.clone(),
    };

    stage.step("The roof as drawn", "A roof of 80 x 64 mm with degree 2: nine points steer it.");
    let drawn = roof();
    station(stage, "as drawn", Vec3::new(-62.0, 56.0, 0.0), &turned(&drawn))?;

    stage.step("Degree raised", "Degree 3 in both directions: sixteen points, the same roof.");
    let raised = drawn.raised(3, 3);
    station(stage, "degree raised", Vec3::new(62.0, 56.0, 0.0), &turned(&raised))?;

    stage.step("Knots inserted", "Knots at equal steps split the surface into pieces and add rows of points.");
    let mut fine = raised.clone();
    for number in 1..=knots {
        let at = f64::from(number) / f64::from(knots + 1);
        fine = fine.with_knot_u(at, 1).with_knot_v(at, 1);
    }
    station(stage, "more knots", Vec3::new(-62.0, -56.0, 0.0), &turned(&fine))?;
    let largest = |other: &SplineSurface| {
        let samples = (0..=20).flat_map(|i| (0..=20).map(move |j| (f64::from(i) / 20.0, f64::from(j) / 20.0)));
        samples.map(|(u, v)| (other.point(u, v) - drawn.point(u, v)).length()).fold(0.0, f64::max)
    };
    stage.proof("Largest move by the higher degree", largest(&raised), "mm", 0.0);
    stage.proof("Largest move by the new knots", largest(&fine), "mm", 0.0);
    stage.note("Points of the finest net", fine.points.len() as f64, "");

    stage.step("One point pulled", "One point of the fine net goes up. The roof follows only near it.");
    let (count, row) = (fine.count_u(), fine.count_u() / 2);
    let mut pulled = fine.clone();
    pulled.points[row * count + row].z += pull;
    let origin = Vec3::new(62.0, -56.0, 0.0);
    station(stage, "one point pulled", origin, &turned(&pulled))?;
    // The pulled point counts with the product of its two weights, and not at all beyond four knots
    let (low, high) = (fine.knots_u[row], fine.knots_u[row + 4]);
    let middle = (low + high) / 2.0;
    let weight = basis(&fine.knots_u, row, 3, middle);
    let rise = pulled.point(middle, middle).z - fine.point(middle, middle).z;
    stage.proof("Rise where the pulled point counts most", rise, "mm", pull * weight * weight);
    let far = if low > 0.0 { low / 2.0 } else { (high + 1.0) / 2.0 };
    let moved = (pulled.point(far, far) - fine.point(far, far)).length();
    stage.proof("Move of a place outside its reach", moved, "mm", 0.0);
    let lone = dots(&mut stage.shapes, &[origin + pulled.points[row * count + row] + Vec3::Z * ABOVE], 7.0)?;
    stage.show("Pulled point", Look::Red, lone)?;
    let was = dots(&mut stage.shapes, &[origin + fine.points[row * count + row] + Vec3::Z * ABOVE], 4.0)?;
    stage.tool("Where the pulled point was", was)
}

/// The roof at its place on four posts, its net above it and the arrows of its directions.
fn station(stage: &mut Stage, name: &str, origin: Vec3, surface: &SplineSurface) -> Result<()> {
    let placed = SplineSurface { points: surface.points.iter().map(|&p| origin + p).collect(), ..surface.clone() };
    let skin = sheet(&mut stage.shapes, placed.clone())?;
    stage.show(format!("Roof, {name}"), Look::White, skin)?;

    let lift = Vec3::Z * ABOVE;
    let (count_u, count_v) = (placed.count_u(), placed.count_v());
    let point = |i: usize, j: usize| placed.points[i * count_v + j] + lift;
    let mut parts = Vec::new();
    for i in 0..count_u {
        for j in 0..count_v {
            parts.push(dots(&mut stage.shapes, &[point(i, j)], 4.0)?);
            let next = [(i + 1 < count_u).then(|| point(i + 1, j)), (j + 1 < count_v).then(|| point(i, j + 1))];
            for other in next.into_iter().flatten() {
                let way = (other - point(i, j)).unit().ok_or_else(|| Error::broken("two points at one place"))?;
                parts.push(rod(&mut stage.shapes, point(i, j) + way * 2.2, other - way * 2.2, 0.55)?);
            }
        }
    }
    stage.show(format!("Net, {name}"), Look::Black, together(&parts)?)?;

    directions(stage, name, &placed, (0.5, 0.5), 24.0)?;

    let mut posts = Vec::new();
    for (u, v) in [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
        let corner = placed.point(u, v);
        posts.push(rod(&mut stage.shapes, Vec3::new(corner.x, corner.y, -28.0), corner - Vec3::Z * 0.2, 2.2)?);
    }
    stage.show(format!("Posts, {name}"), Look::Wood, together(&posts)?)
}

/// The weight of control point `i` at t: the recursion of Cox and de Boor.
fn basis(knots: &[f64], i: usize, degree: usize, t: f64) -> f64 {
    if degree == 0 {
        return f64::from(u8::from(knots[i] <= t && t < knots[i + 1]));
    }
    let share = |from: f64, to: f64| if to > from { (t - from) / (to - from) } else { 0.0 };
    share(knots[i], knots[i + degree]) * basis(knots, i, degree - 1, t)
        + (1.0 - share(knots[i + 1], knots[i + degree + 1])) * basis(knots, i + 1, degree - 1, t)
}

/// Degree 2 with nine points: u runs along x, v along y, and the middle is arched.
fn roof() -> SplineSurface {
    let heights = [[0.0, 30.0, 0.0], [10.0, 46.0, 10.0], [12.0, 34.0, 12.0]];
    let mut points = Vec::new();
    for (i, x) in [-40.0, 0.0, 40.0].into_iter().enumerate() {
        for (j, y) in [-32.0, 0.0, 32.0].into_iter().enumerate() {
            points.push(Vec3::new(x, y, heights[i][j]));
        }
    }
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    SplineSurface { degree_u: 2, degree_v: 2, knots_u: knots.clone(), knots_v: knots, points, weights: Vec::new() }
}
