// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A thin roof on four columns with a cross at many places: the directions in which it bends most and least.

use crate::draw::{arrow, block, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, DISTANCE, Mesh, Result, Vec3,
    curve::{Curve, Segment, Spline},
    surface::{SplineSurface, Surface},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "shell_roof",
    name: "Shell roof with its directions of bend",
    about: "A curved roof for a bus stop. Builders lay the reinforcing bars along the two directions in which the shell \
            bends most and least. At each place of a grid both are found: orange where the roof curves upwards in that \
            direction, blue where it curves downwards.",
    look_at: "Move the rise across. Below zero the roof is a saddle and every cross has one orange and one blue bar; \
              above zero it is a bowl and both are orange. The longer a bar, the stronger the bend.",
    variants: &[
        "bend of a curve and of a surface (curvature, both main directions)",
        "point, direction, normal, length",
    ],
    settings: &[
        Setting::length("along", "Rise along the roof", 42.0, 20.0, 55.0),
        Setting::length("across", "Rise across the roof", -34.0, -45.0, 30.0),
        Setting::count("grid", "Crosses along the roof", 6, 4, 8),
    ],
    build,
};

/// Half the length and half the width of the roof, and the height of its middle.
const HALF: (f64, f64) = (130.0, 80.0);
const HEIGHT: f64 = 120.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (along, across) = (values.number("along")?, values.number("across")?);
    // The roof is z = a x² + b y², exactly a Bezier surface of degree 2 in both directions.
    let (a, b) = (along / (HALF.0 * HALF.0), across / (HALF.1 * HALF.1));
    let control = |i: usize, j: usize| {
        let (x, y) = ((i as f64 - 1.0) * HALF.0, (j as f64 - 1.0) * HALF.1);
        let rise = |middle: bool, full: f64| if middle { -full } else { full };
        Vec3::new(x, y, HEIGHT + rise(i == 1, along) + rise(j == 1, across))
    };
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let spline = SplineSurface {
        degree_u: 2,
        degree_v: 2,
        knots_u: knots.clone(),
        knots_v: knots,
        points: (0..9).map(|k| control(k / 3, k % 3)).collect(),
        weights: Vec::new(),
    };
    let shell = Surface::Spline(Arc::new(spline));

    stage.step("Shell", "One exact surface, 260 x 160 mm, with a parabola along each edge.");
    let patch = shell.facets((0.0, 1.0), (0.0, 1.0), DISTANCE.max(0.008), (&[], &[]))?;
    let number = stage.shapes.surfaces.len() as u32;
    stage.shapes.surfaces.push(shell.clone());
    let surfaces = vec![number; patch.triangles.len()];
    let sheet = Body { mesh: Mesh { points: patch.points, triangles: patch.triangles, surfaces }, solid: false };
    stage.show("Roof", Look::White, sheet)?;
    let mut edges = Vec::new();
    for (from, way) in [((0, 0), (1, 0)), ((0, 2), (1, 0)), ((0, 0), (0, 1)), ((2, 0), (0, 1))] {
        let points = (0..3).map(|k| control(from.0 + way.0 * k, from.1 + way.1 * k)).collect();
        let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let curve = Spline { degree: 2, knots, points, weights: Vec::new() };
        edges.push(Segment { curve: Curve::Spline(Arc::new(curve)), start: 0.0, end: 1.0 });
    }
    let body = wires(&mut stage.shapes, &edges, 5.0)?;
    stage.show("Edge beams", Look::Grey, body)?;

    stage.step("Columns", "Four columns up to the corners, on a paved floor.");
    let low = Vec3::new(-HALF.0 - 20.0, -HALF.1 - 20.0, -10.0);
    let floor = block(&mut stage.shapes, low, Vec3::new(HALF.0 + 20.0, HALF.1 + 20.0, 0.0))?;
    stage.show("Floor", Look::Wood, floor)?;
    let mut columns = Vec::new();
    for (i, j) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
        let top = control(i, j);
        columns.push(rod(&mut stage.shapes, Vec3::new(top.x, top.y, 0.0), top, 6.0)?);
    }
    stage.show("Columns", Look::Steel, together(&columns)?)?;

    stage.step("Crosses", "At each place of the grid a bar along each main direction, lifted just above the shell.");
    let count = values.count("grid")?;
    let cell = 2.0 * HALF.0 / f64::from(count);
    let rows = ((2.0 * HALF.1 / cell).round() as u32).max(3);
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for i in 0..count {
        for j in 0..rows {
            let (u, v) = ((f64::from(i) + 0.5) / f64::from(count), (f64::from(j) + 0.5) / f64::from(rows));
            let bend = shell.bend(u, v)?;
            for (k, (&curvature, &way)) in bend.curvatures.iter().zip(&bend.directions).enumerate() {
                let half = way * (cell * (0.14 + 30.0 * curvature.abs()).min(0.44));
                // The second bar a little higher, so that the two do not run into each other.
                let middle = bend.point + bend.normal * (2.0 + 0.3 * k as f64);
                let bar = rod(&mut stage.shapes, middle - half, middle + half, 1.7)?;
                if curvature > 0.0 { &mut up } else { &mut down }.push(bar);
            }
        }
    }
    if !up.is_empty() {
        stage.mark("Bends upwards", together(&up)?)?;
    }
    if !down.is_empty() {
        stage.show("Bends downwards", Look::Blue, together(&down)?)?;
    }

    stage.step("Proof", "In the middle the bends follow from the rises; elsewhere their product has a formula.");
    let middle = shell.bend(0.5, 0.5)?;
    let (one, two) = (2.0 * a, 2.0 * b);
    stage.proof("Smaller bend in the middle", middle.curvatures[0], "1/mm", one.min(two));
    stage.proof("Larger bend in the middle", middle.curvatures[1], "1/mm", one.max(two));
    let aside = shell.bend(0.8, 0.3)?;
    let (x, y) = (0.6 * HALF.0, -0.4 * HALF.1);
    let formula = one * two / (1.0 + (one * x).powi(2) + (two * y).powi(2)).powi(2);
    // In 1/m², so that the number is large enough to compare.
    let product = aside.curvatures[0] * aside.curvatures[1];
    stage.proof("Product of the two bends beside the middle", product * 1e6, "", formula * 1e6);
    let body = arrow(&mut stage.shapes, middle.point, middle.point + middle.normal * 45.0, 3.5)?;
    stage.mark("Normal in the middle", body)
}
