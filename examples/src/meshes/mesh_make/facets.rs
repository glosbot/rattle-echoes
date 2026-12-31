// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs need: the triangles of a body shown as flat facets, and what one can check about them.

use crate::draw::together;
use crate::{Look, Stage};
use echoes_kernel::{Body, Error, Result, Vec3, measure, surface::sew, triangles::Triangles};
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

/// The corners of every piece that `echoes_kernel::triangles` made: three or four each, counter-clockwise from outside.
pub(super) fn pieces(made: &Triangles) -> Vec<Vec<u32>> {
    let numbers = |own: &[u32]| own.iter().map(|corner| made.corners[*corner as usize].point).collect::<Vec<u32>>();
    let three = made.triangles.iter().map(|t| numbers(t));
    three.chain(made.quads.iter().map(|q| numbers(q))).collect()
}

/// Shows some of these pieces, each as a flat face of its own, so that the picture draws all its sides. A four-sided
/// piece that is not flat is shown as two triangles.
pub(super) fn faces(
    stage: &mut Stage,
    name: &str,
    look: Look,
    made: &Triangles,
    chosen: &[Vec<u32>],
    shift: Vec3,
) -> Result<()> {
    let mut all = Vec::new();
    for piece in chosen {
        let corners: Vec<Vec3> = piece.iter().map(|i| made.points[*i as usize] + shift).collect();
        match sew(&mut stage.shapes, &[vec![corners.clone()]]) {
            Ok(one) => all.push(one),
            Err(error) if corners.len() < 4 => return Err(error),
            Err(_) => {
                for half in [[0, 1, 2], [0, 2, 3]] {
                    all.push(sew(&mut stage.shapes, &[vec![half.map(|k| corners[k]).to_vec()]])?);
                }
            }
        }
    }
    if all.is_empty() {
        return Ok(());
    }
    let sheet = together(&all)?;
    stage.show(name, look, sheet)
}

/// Notes and proofs about the pieces made of the exact body `body`, which has `holes` holes through it: how many, what
/// came out, that they close, and that they enclose the volume of the body but for area times distance.
pub(super) fn measured(stage: &mut Stage, label: &str, body: &Body, made: &Triangles, holes: u32) -> Result<()> {
    let all = pieces(made);
    let mut sides: BTreeMap<(u32, u32), (u32, i32)> = BTreeMap::new();
    let mut inside: f64 = 0.0;
    for piece in &all {
        let count = piece.len();
        for k in 0..count {
            let (a, b) = (piece[k], piece[(k + 1) % count]);
            let used = sides.entry((a.min(b), a.max(b))).or_insert((0, 0));
            *used = (used.0 + 1, used.1 + if a < b { 1 } else { -1 });
        }
        let at = |k: usize| made.points[piece[k] as usize];
        for k in 1..count - 1 {
            inside += at(0).dot(at(k).cross(at(k + 1))) / 6.0;
        }
    }
    // Closed: every side belongs to two pieces that run along it in opposite directions.
    let open = sides.values().filter(|used| **used != (2, 0)).count();
    let used: BTreeSet<u32> = all.iter().flatten().copied().collect();
    let exact = measure(&stage.shapes, body)?;
    let (difference, bound) = ((inside - exact.volume).abs(), exact.area * made.found.distance);
    stage.note(format!("{label}: triangles"), made.triangles.len() as f64, "");
    if !made.quads.is_empty() {
        stage.note(format!("{label}: four-sided pieces"), made.quads.len() as f64, "");
    }
    stage.note(format!("{label}: largest distance reached"), made.found.distance, "mm");
    stage.note(format!("{label}: longest side"), made.found.longest, "mm");
    stage.note(format!("{label}: smallest angle"), made.found.corners[0].to_degrees(), "deg");
    stage.proof(format!("{label}: sides not shared by two pieces"), open as f64, "", 0.0);
    stage.proof(
        format!("{label}: points - sides + pieces"),
        used.len() as f64 - sides.len() as f64 + all.len() as f64,
        "",
        2.0 - 2.0 * f64::from(holes),
    );
    stage.note(format!("{label}: volume differs by"), difference, "mm³");
    stage.note(format!("{label}: area times distance"), bound, "mm³");
    stage.proof(format!("{label}: volume beyond area times distance"), (difference - bound).max(0.0), "mm³", 0.0);
    Ok(())
}
