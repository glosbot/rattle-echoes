// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The flat pattern of a lofted flange, laid out as a sheet beside the part, with its bend lines.

use crate::draw::{border, line, raise, wires};
use crate::{Look, Stage};
use echoes_kernel::{Frame, Result, Vec3, curve::Segment, measure, sheet_metal::LoftedFlange};

/// Makes the lofted flange, shows it, and returns its volume.
pub(super) fn solid(stage: &mut Stage, flange: &LoftedFlange, name: &str, look: Look) -> Result<f64> {
    let body = flange.body(&mut stage.shapes)?;
    let volume = measure(&stage.shapes, &body)?.volume;
    stage.show(name, look, body)?;
    Ok(volume)
}

/// Shows the flat pattern with the lower left corner of its box at `corner`, and its bend lines as wires on it.
/// With `edges` also the lines where a rolled part begins and ends are drawn. Returns its area.
pub(super) fn flat(stage: &mut Stage, flange: &LoftedFlange, corner: Vec3, name: &str, edges: bool) -> Result<f64> {
    let pattern = flange.flat_pattern()?;
    let off = corner - Vec3::new(pattern.low.x, pattern.low.y, 0.0);
    let outline: Vec<_> =
        pattern.outline.iter().map(|loop_| border(loop_.iter().map(|(_, piece)| piece.clone()))).collect();
    let t = flange.rule.thickness;
    let plate = raise(&mut stage.shapes, &Frame { origin: off, ..Frame::WORLD }, &outline, t)?;
    stage.show(name, Look::Aluminium, plate)?;
    let lift = off + Vec3::Z * (t + 0.6);
    let mut lines: Vec<Segment> = Vec::new();
    for bend in &pattern.lines {
        let chosen = if edges { [bend.ends[0].as_slice(), bend.ends[1].as_slice()] } else { [&bend.middle[..], &[]] };
        for piece in chosen.into_iter().flatten() {
            lines.push(line(piece.start_point() + lift, piece.end_point() + lift)?);
        }
    }
    // Where two bends meet, their lines are the same
    lines.dedup_by(|a, b| (a.start_point() - b.start_point()).length() < 1e-3);
    let body = wires(&mut stage.shapes, &lines, ((pattern.high.x - pattern.low.x) / 280.0).max(1.2))?;
    stage.show(format!("Bend lines of the {}", name.to_lowercase()), Look::Red, body)?;
    Ok(pattern.area)
}
