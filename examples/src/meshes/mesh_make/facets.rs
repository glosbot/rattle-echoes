// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the three designs need: the triangles of a body shown as flat facets, and what one can check about them.

use crate::{Look, Stage};
use echoes_kernel::{Body, Error, Result, Vec3, measure, surface::sew};
use std::collections::{BTreeMap, BTreeSet};

/// The corners of every triangle of the body.
fn triangles(body: &Body) -> Vec<[Vec3; 3]> {
    body.mesh.triangles.iter().map(|t| t.map(|i| body.mesh.points[i as usize])).collect()
}

/// Notes and proofs about the triangles that the kernel made for a body: how many, how far from the exact surfaces,
/// that they close (Euler's rule with this many holes through the body), and what they enclose.
pub(super) fn check(stage: &mut Stage, body: &Body, holes: u32) -> Result<()> {
    body.mesh.check().map_err(Error::broken)?;
    let mut far: f64 = 0.0;
    for (corners, surface) in triangles(body).iter().zip(&body.mesh.surfaces) {
        let [a, b, c] = *corners;
        for p in [(a + b + c) * (1.0 / 3.0), (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5] {
            far = far.max(stage.shapes.surfaces[*surface as usize].nearest(p).distance.abs());
        }
    }
    if far > 0.002_001 {
        return Err(Error::broken(format!("a triangle lies {far} mm from its surface")));
    }
    let points: BTreeSet<u32> = body.mesh.triangles.iter().flatten().copied().collect();
    let count = body.mesh.triangles.len() as f64;
    stage.note("Triangles", count, "");
    stage.note("Largest distance from the exact surface", far, "mm");
    stage.proof(
        "Points - edges + triangles",
        points.len() as f64 - 1.5 * count + count,
        "",
        2.0 - 2.0 * f64::from(holes),
    );
    let exact = measure(&stage.shapes, body)?.volume;
    // Each triangle spans a small pyramid to the origin; together they are what the triangles enclose.
    let inside: f64 = triangles(body).iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum();
    let corners: Vec<Vec<Vec<Vec3>>> = triangles(body).iter().map(|t| vec![t.to_vec()]).collect();
    let flat = sew(&mut stage.shapes, &corners)?;
    stage.proof("Volume inside the triangles", inside, "mm³", measure(&stage.shapes, &flat)?.volume);
    stage.note("Volume of the exact body", exact, "mm³");
    stage.note("Difference of the two volumes, in parts of the exact one", (exact - inside).abs() / exact * 100.0, "%");
    Ok(())
}

/// Shows the triangles, each a flat face, `factor` times as large and shifted. Neighbours get different colours.
pub(super) fn show(stage: &mut Stage, body: &Body, factor: f64, shift: Vec3) -> Result<()> {
    let mut sides: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    let mut colours: Vec<usize> = Vec::new();
    for (number, t) in body.mesh.triangles.iter().enumerate() {
        // The neighbours that have a colour already ran along a shared side the other way round.
        let taken: Vec<usize> =
            (0..3).filter_map(|k| sides.get(&(t[(k + 1) % 3], t[k]))).map(|n| colours[*n]).collect();
        colours.push((0..4).find(|colour| !taken.contains(colour)).unwrap_or(0));
        for k in 0..3 {
            sides.insert((t[k], t[(k + 1) % 3]), number);
        }
    }
    let looks = [("blue", Look::Blue), ("light", Look::Aluminium), ("yellow", Look::Yellow), ("red", Look::Red)];
    for (colour, (name, look)) in looks.into_iter().enumerate() {
        let faces: Vec<Vec<Vec<Vec3>>> = triangles(body)
            .iter()
            .zip(&colours)
            .filter(|(_, own)| **own == colour)
            .map(|(t, _)| vec![t.iter().map(|p| *p * factor + shift).collect()])
            .collect();
        if !faces.is_empty() {
            let sheet = sew(&mut stage.shapes, &faces)?;
            stage.show(format!("Triangles, {name}"), look, sheet)?;
        }
    }
    Ok(())
}
