// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cases that OpenCascade and OpenSCAD have judged (`cases/judged/healing_*.txt`): each good body is broken as its
//! parameters say, repaired within the limits of the car industry, and what comes out is measured.

use crate::broken::broken;
use crate::judged::{self, Case, Ours};
use crate::ours;
use body::heal::{Healed, Limits, heal};
use body::{Body, Mesh, Shapes};
use num::{Error, Result};

/// All parts of the answer as one body, which the judges measure.
fn together(healed: &Healed) -> Body {
    let mut mesh = Mesh { points: Vec::new(), triangles: Vec::new(), surfaces: Vec::new() };
    for part in &healed.parts {
        let first = mesh.points.len() as u32;
        mesh.points.extend(&part.body.mesh.points);
        mesh.triangles.extend(part.body.mesh.triangles.iter().map(|t| t.map(|i| i + first)));
        mesh.surfaces.extend(&part.body.mesh.surfaces);
    }
    Body { mesh, solid: healed.parts.iter().all(|part| part.body.solid) }
}

fn repaired(case: &Case) -> Result<Ours> {
    let reach = case.number("reach");
    let limits = Limits { fill: case.number("fill") != 0.0, ..Limits::car_industry(reach) };
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &broken(case), &limits)?;
    if !healed.left.is_empty() {
        let all: Vec<String> = healed.left.iter().take(4).map(ToString::to_string).collect();
        return Err(Error::broken(format!("{} faults are left: {}", healed.left.len(), all.join("; "))));
    }
    if healed.moved() > reach + 1e-9 {
        return Err(Error::broken(format!("moved by {}, the reach is {reach}", healed.moved())));
    }
    ours::body(&shapes, &together(&healed))
}

#[test]
fn healing_outlines() {
    judged::compare("healing_outlines", repaired);
}

#[test]
fn healing_turned() {
    judged::compare("healing_turned", repaired);
}

#[test]
fn healing_small() {
    judged::compare("healing_small", repaired);
}

#[test]
fn healing_crossed() {
    judged::compare("healing_crossed", repaired);
}

#[test]
fn healing_sewn() {
    judged::compare("healing_sewn", repaired);
}
