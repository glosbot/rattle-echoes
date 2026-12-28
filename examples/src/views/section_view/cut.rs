// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A body cut open by an upright plane: the half behind the plane, and what the section says about the cut itself as a
//! thin coloured plate in front of it.

use crate::draw::{block, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Body, Frame, Result, Vec3, cut,
    solid::{Extrude, extrude},
    view::section,
};

/// How thick the coloured cut faces are.
const PLATE: f64 = 0.6;

/// The upright plane at y = `at`, seen from the front: x stays x, and the second direction of an area goes up.
fn plane(at: f64) -> Frame {
    Frame { origin: Vec3::Y * at, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// Shows the half of a body behind the plane y = `at`, and in front of it, `pull` millimetres ahead, the areas that the
/// section finds. Gives back the size of these areas in mm².
pub(super) fn sliced(
    stage: &mut Stage,
    name: &str,
    body: &Body,
    (half, face): (Look, Look),
    (at, pull): (f64, f64),
) -> Result<f64> {
    let areas = section(&stage.shapes, body, &plane(at))?;
    let front = block(&mut stage.shapes, Vec3::new(-500.0, -500.0, -500.0), Vec3::new(500.0, at, 500.0))?;
    let behind = cut(&stage.shapes, body, &[&front])?;
    stage.show(name, half, behind)?;
    let mut plates = Vec::new();
    for area in &areas {
        let step = Extrude {
            place: plane(at - pull),
            borders: &area.borders,
            start: 0.0,
            end: PLATE,
            taper: [0.0; 2],
            solid: true,
        };
        plates.push(extrude(&mut stage.shapes, &step)?);
    }
    if !plates.is_empty() {
        stage.show(format!("{name}: cut face"), face, together(&plates)?)?;
    }
    Ok(areas.iter().map(|area| area.size).sum())
}

/// The area of a tube wall that an upright plane cuts along the tube: `at` is how far the plane lies from the axis.
pub(super) fn wall_cut(outer: f64, inner: f64, at: f64, height: f64) -> f64 {
    let chord = |radius: f64| (radius * radius - at * at).max(0.0).sqrt();
    2.0 * (chord(outer) - chord(inner)) * height
}
