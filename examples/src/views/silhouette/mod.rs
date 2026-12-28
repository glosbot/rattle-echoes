// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Outline seen from a direction.

mod foam;
mod handwheel;
mod vase;

use crate::Example;
use crate::draw::{raise, wires};
use echoes_kernel::{
    Body, Frame, Result, Shapes,
    area::Area,
    curve::Segment,
    face::open_face,
    topology,
    view::{Look as Seen, silhouette},
};

pub(super) const ABOUT: &str = "Finds the lines on round and free faces where a look only just touches them, and the \
                                shadow that a solid throws onto a plane, as a flat area with its holes.";

pub(super) const EXAMPLES: &[Example] = &[vase::EXAMPLE, handwheel::EXAMPLE, foam::EXAMPLE];

/// Flat areas in the x and y of a frame as thin plates on its plane, so that one sees them. One body.
fn plates(shapes: &mut Shapes, frame: &Frame, areas: &[Area], thick: f64) -> Result<Body> {
    let each = areas.iter().map(|area| raise(shapes, frame, &area.borders, thick));
    let each = each.collect::<Result<Vec<_>>>()?;
    crate::draw::together(&each)
}

/// The areas as flat faces a little before the plane of the frame: a surface body, with its area.
fn faces(shapes: &mut Shapes, frame: &Frame, areas: &[Area], before: f64) -> Result<(Body, f64)> {
    let (mut all, mut size) = (Vec::new(), 0.0);
    for area in areas {
        let plate = raise(shapes, frame, &area.borders, before)?;
        let parts = topology(shapes, &plate)?;
        // All faces but the one on top are taken away.
        let top = |face: &echoes_kernel::Face| (face.centre - frame.origin).dot(frame.z) > before * 0.99;
        size += parts.faces.iter().filter(|face| top(face)).map(|face| face.area).sum::<f64>();
        let others: Vec<u32> =
            (0..).zip(&parts.faces).filter(|(_, face)| !top(face)).map(|(number, _)| number).collect();
        all.push(open_face(&plate, &parts, &others)?);
    }
    Ok((crate::draw::together(&all)?, size))
}

/// The lines where a look only touches the round faces of a body, as wires, and their length together.
fn touched(shapes: &mut Shapes, body: &Body, look: Seen, thick: f64) -> Result<(Body, f64)> {
    let parts = topology(shapes, body)?;
    let found = silhouette(shapes, body, &parts, look)?;
    let length = found.iter().map(|wire| wire.length()).sum();
    let curves: Vec<Segment> = found.iter().flat_map(|w| w.pieces.iter().map(|p| p.curve.clone())).collect();
    Ok((wires(shapes, &curves, thick)?, length))
}
