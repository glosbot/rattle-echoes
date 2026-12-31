// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Round all edges of a body at once.

mod dice;
mod dumbbell;
mod toy_blocks;

use crate::{Example, Look, Stage};
use echoes_kernel::{Body, Mesh, Result};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const ABOUT: &str = "Rounds every outer edge and corner of a body in one call, as if a ball had rolled over it \
                                inside. Inner edges stay sharp.";

pub(super) const EXAMPLES: &[Example] = &[dice::EXAMPLE, toy_blocks::EXAMPLE, dumbbell::EXAMPLE];

/// Shows a rounded body as two skins: the faces that the sharp one had already, and the new ones in another colour.
fn painted(stage: &mut Stage, name: &str, sharp: &Body, round: &Body, old: Look, new: Look) -> Result<()> {
    let had: BTreeSet<u32> = sharp.mesh.surfaces.iter().copied().collect();
    for (what, look, added) in [("faces that stayed", old, false), ("new round faces", new, true)] {
        let mut mesh = Mesh::default();
        let mut numbers = BTreeMap::new();
        for (triangle, surface) in round.mesh.triangles.iter().zip(&round.mesh.surfaces) {
            if had.contains(surface) == added {
                continue;
            }
            let own = triangle.map(|corner| {
                *numbers.entry(corner).or_insert_with(|| {
                    mesh.points.push(round.mesh.points[corner as usize]);
                    mesh.points.len() as u32 - 1
                })
            });
            mesh.triangles.push(own);
            mesh.surfaces.push(*surface);
        }
        stage.show(format!("{name}: {what}"), look, Body { mesh, solid: false })?;
    }
    Ok(())
}

/// Volume of what a ball of this radius reaches from a convex body with this volume, area and mean bend.
fn steiner(volume: f64, area: f64, bend: f64, r: f64) -> f64 {
    volume + area * r + bend * r * r + 4.0 / 3.0 * std::f64::consts::PI * r.powi(3)
}
