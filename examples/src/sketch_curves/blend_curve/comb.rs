// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The curvature comb of a cam outline: a tooth square on it at many places, as long as the outline bends there.

use super::cam_disc::BASE;
use crate::Stage;
use crate::draw::{at, dots, line, wires};
use echoes_kernel::{Body, Error, Matrix, Result, Vec3, curve::Segment, moved};

/// Length of a tooth of a comb for a curvature of 1/mm.
const COMB: f64 = 170.0;
/// The strokes of the letters, 10 mm high.
#[rustfmt::skip]
const G: [(f64, f64); 9] =
    [(6.0, 8.0), (4.0, 10.0), (1.0, 9.0), (0.0, 5.0), (1.0, 1.0), (4.0, 0.0), (6.0, 2.0), (6.0, 5.0), (3.0, 5.0)];
const ONE: [(f64, f64); 3] = [(1.0, 7.5), (3.5, 10.0), (3.5, 0.0)];
const TWO: [(f64, f64); 6] = [(0.0, 8.0), (2.0, 10.0), (5.0, 9.0), (5.0, 7.0), (0.0, 0.0), (6.0, 0.0)];

/// The signed curvature of a piece at a parameter: positive where it bends to the left as it is walked.
pub(super) fn bend(piece: &Segment, t: f64) -> f64 {
    let [_, first, second] = piece.curve.derivatives(t);
    let sign = if piece.end < piece.start { -1.0 } else { 1.0 };
    sign * first.cross(second).z / first.length().powi(3)
}

/// One outline upright beside the cam, with teeth square on it and a line through their tips along each piece.
pub(super) fn comb(stage: &mut Stage, pieces: &[Segment; 4], name: &str, place: Vec3) -> Result<()> {
    let (mut teeth, mut tips, mut ends) = (vec![], vec![], vec![]);
    for (number, piece) in pieces.iter().enumerate() {
        let count = [34, 14, 9, 14][number];
        let mut last: Option<Vec3> = None;
        for i in 0..=count {
            let t = piece.start + (piece.end - piece.start) * f64::from(i) / f64::from(count);
            let foot = piece.curve.point(t);
            let along = piece.curve.tangent(t).ok_or_else(|| Error::broken("no direction"))?;
            let along = if piece.end < piece.start { -along } else { along };
            let tip = foot + Vec3::new(along.y, -along.x, 0.0) * (bend(piece, t) * COMB);
            if i == 0 || i == count {
                ends.push(tip);
            }
            if (tip - foot).length() > 0.5 {
                teeth.push(line(foot, tip)?);
            }
            if let Some(last) = last.filter(|last| (tip - *last).length() > 0.05) {
                tips.push(line(last, tip)?);
            }
            last = Some(tip);
        }
    }
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: place };
    let mut groups = vec![
        (format!("Outline {name}"), wires(&mut stage.shapes, pieces, 1.6)?),
        (format!("Teeth {name}"), wires(&mut stage.shapes, &teeth, 0.45)?),
        (format!("Tips {name}"), wires(&mut stage.shapes, &tips, 0.9)?),
        (format!("Ends of the pieces {name}"), dots(&mut stage.shapes, &ends, 2.2)?),
    ];
    groups.push((format!("Name {name}"), label(stage, name)?));
    for (part, body) in groups {
        let body = moved(&mut stage.shapes, &body, &upright)?;
        stage.mark(part, body)?;
    }
    Ok(())
}

/// The letters "G1" or "G2" made of strokes, under an outline.
fn label(stage: &mut Stage, name: &str) -> Result<Body> {
    let digit: &[(f64, f64)] = if name == "G1" { &ONE } else { &TWO };
    let mut all = Vec::new();
    for (strokes, x) in [(G.as_slice(), -8.0), (digit, 2.0)] {
        let low = -BASE - 22.0;
        for p in strokes.windows(2) {
            all.push(line(at(p[0].0 + x, p[0].1 + low), at(p[1].0 + x, p[1].1 + low))?);
        }
    }
    wires(&mut stage.shapes, &all, 1.2)
}
