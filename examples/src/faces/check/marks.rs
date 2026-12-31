// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the check found, made visible: red wires on open borders and narrow faces, red balls on short edges.

use crate::draw::{dots, line, wires};
use crate::{Look, Stage};
use echoes_kernel::{
    Body, Matrix, Result, Topology, Vec3,
    inspect::{Checked, Flaw, Weak},
    moved,
};

/// The check's own measure of where to put a ball, so that balls on one spot are one.
const APART: f64 = 0.5;

/// Red wires along the free edges of a skin, on their exact curves, moved by `shift`.
pub(super) fn borders(stage: &mut Stage, topology: &Topology, shift: Vec3, thickness: f64) -> Result<()> {
    let free: Vec<_> = topology.edges.iter().filter(|edge| edge.faces.len() == 1).map(|edge| &edge.curve).collect();
    if free.is_empty() {
        return Ok(());
    }
    let red = wires(&mut stage.shapes, free, thickness)?;
    let red = moved(&mut stage.shapes, &red, &Matrix { origin: shift, ..Matrix::IDENTITY })?;
    stage.show("Open borders", Look::Red, red)
}

/// Red balls where edges are too short, moved by `shift`.
pub(super) fn short(stage: &mut Stage, found: &Checked, shift: Vec3, size: f64) -> Result<()> {
    let mut places: Vec<Vec3> = Vec::new();
    for one in found.weak.iter().filter(|one| one.flaw == Flaw::ShortEdge) {
        if places.iter().all(|place| (*place - one.point).length() > APART) {
            places.push(one.point);
        }
    }
    if places.is_empty() {
        return Ok(());
    }
    let places: Vec<Vec3> = places.iter().map(|&place| place + shift).collect();
    let balls = dots(&mut stage.shapes, &places, size)?;
    stage.show("Short edges", Look::Red, balls)
}

/// The faces of the faults of one kind, outlined with red wires, `lift` above where they are and joined to them by
/// thin wires: a face of some thousandths of a millimetre cannot be seen where it is.
pub(super) fn lifted(
    stage: &mut Stage,
    topology: &Topology,
    faces: &[&Weak],
    shift: Vec3,
    lift: Vec3,
    name: &str,
) -> Result<()> {
    let (mut outline, mut leads) = (Vec::new(), Vec::new());
    let raise = Matrix { origin: lift + shift, ..Matrix::IDENTITY };
    for one in faces {
        let Some(&face) = one.faces.first() else { continue };
        for own in &topology.faces[face as usize].loops {
            for &(edge, _) in &own.edges {
                let curve = topology.edges[edge as usize].curve.clone();
                if curve.length() > 0.5 {
                    let from = curve.start_point() + shift;
                    leads.push(line(from, from + lift)?);
                    outline.push(curve);
                }
            }
        }
    }
    if outline.is_empty() {
        return Ok(());
    }
    let wire: Body = wires(&mut stage.shapes, &outline, 1.4)?;
    let wire = moved(&mut stage.shapes, &wire, &raise)?;
    stage.show(name, Look::Red, wire)?;
    let leads = wires(&mut stage.shapes, &leads, 0.3)?;
    stage.mark(format!("{name}: where they are"), leads)
}
