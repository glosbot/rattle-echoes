// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Further rules, which hold for every body that an operation gives.

use crate::recipe::Trial;
use body::{Body, Shapes, measure, partition, topology};

/// A rule that was broken, and what says so.
pub type Broken = (&'static str, String);

/// The rules of this file and of `rules::negative`, counted apart from the older ones.
pub const RULES: [&str; 5] = ["negative", "edges", "pieces", "splinter", "partition"];

/// Where two faces that almost lie in each other leave a step or a wedge, a face as narrow as that is right. Faces that
/// are up to 0.000002 mm apart count as touching, so none is narrower than that.
const HAIRS: [&str; 8] = ["almost", "beside", "graze", "sliver", "leaning", "crooked", "kept", "strips"];
const TOUCHING: f64 = 2e-6;

fn volume_of(shapes: &Shapes, body: &Body) -> num::Result<(f64, f64)> {
    if body.mesh.triangles.is_empty() {
        return Ok((0.0, 0.0));
    }
    let size = measure(shapes, body)?;
    Ok((size.volume, size.area))
}

/// Edges on their faces, no face without a size, and pieces whose volumes are that of the whole.
pub fn check(trial: &Trial, shapes: &Shapes, body: &Body) -> Vec<Broken> {
    let mut broken = Vec::new();
    if body.mesh.triangles.is_empty() {
        return broken;
    }
    // A body without faces or size breaks an older rule already.
    let (Ok(found), Ok((volume, area))) = (topology(shapes, body), volume_of(shapes, body)) else { return broken };
    let mut worst = 0.0f64;
    for edge in &found.edges {
        let curve = &edge.curve;
        for k in 0..=8 {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(k) / 8.0);
            for &face in &edge.faces {
                let surface = &shapes.surfaces[found.faces[face as usize].surface as usize];
                worst = worst.max(surface.nearest(p).distance.abs());
            }
        }
    }
    // The floor of the car industry is 0.01 mm; ours is 0.001 mm.
    if worst > 0.001 {
        broken.push(("edges", format!("an edge is {worst:.3e} mm off its face")));
    }
    let family = trial.name.trim_start_matches("moved_").split('_').next().unwrap_or("");
    for face in &found.faces {
        let edges = face.loops.iter().flat_map(|border| &border.edges);
        let longest = edges.map(|edge| found.edges[edge.0 as usize].length).fold(0.0, f64::max);
        let width = if longest > 0.0 { face.area / longest } else { f64::INFINITY };
        let right = HAIRS.contains(&family) && width >= TOUCHING && face.area >= 1e-9;
        if (face.area < 1e-9 || width < 1e-5) && !right {
            broken.push(("splinter", format!("a face of {:.3e} mm2 and {width:.3e} mm width", face.area)));
            break;
        }
    }
    match body::pieces(body) {
        Ok(pieces) if pieces.len() > 1 => {
            let sum: f64 = pieces.iter().filter_map(|piece| volume_of(shapes, piece).ok()).map(|size| size.0).sum();
            if (sum - volume).abs() > 5e-6 * area + 2e-6 * volume.abs() {
                broken.push(("pieces", format!("the pieces have {sum} and the whole {volume}")));
            }
        }
        // `rules::crumb` names what `pieces` refuses.
        _ => {}
    }
    broken
}

/// All parts of the solids divided by each other: together they are the join, and those of the first alone the cut.
pub fn parts(shapes: &Shapes, bodies: &[&Body], join: f64, cut: f64, slack: f64) -> Vec<Broken> {
    let mut shapes = shapes.clone();
    let parts = match partition::divide(&mut shapes, bodies) {
        Ok(parts) => parts,
        // What the library says that it cannot do is no wrong answer. It is printed, to be counted
        Err(error) if error.fault == num::Fault::Missing => {
            println!("refused, divide: {error}");
            return Vec::new();
        }
        Err(error) => return vec![("partition", format!("divide: {error}"))],
    };
    let mut broken = Vec::new();
    let (mut all, mut alone) = (0.0, 0.0);
    for part in &parts.solids {
        match volume_of(&shapes, &part.body) {
            Ok((volume, _)) => {
                if volume < 0.0 {
                    broken.push(("negative", format!("a part of the partition has the volume {volume:e}")));
                }
                all += volume;
                if part.from == [0] {
                    alone += volume;
                }
            }
            Err(error) => broken.push(("partition", format!("a part has no size: {error}"))),
        }
    }
    for (what, found, wanted) in [("join", all, join), ("cut", alone, cut)] {
        if (found - wanted).abs() > slack {
            broken.push(("partition", format!("parts for the {what}: {found} instead of {wanted}")));
        }
    }
    broken
}
