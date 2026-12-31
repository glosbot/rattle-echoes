// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the quick view gives, made ready for a board: polylines without what lies under others, and dashes.

use super::mitred;
use crate::draw::together;
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec2, Vec3,
    drawing::{Kind, QuickLine},
};

/// How near to a drawn line, in millimetres, a piece counts as lying under it.
const UNDER: f64 = 0.15;

/// The seen and the hidden polylines on the drawing, without smooth edges and without pieces that lie on a line that
/// is drawn already. The exact view leaves those out too.
pub(super) fn apart(lines: &[QuickLine]) -> [Vec<Vec<Vec2>>; 2] {
    let mut drawn: Vec<[Vec2; 2]> = Vec::new();
    [true, false].map(|seen| {
        let mut out: Vec<Vec<Vec2>> = Vec::new();
        for found in lines.iter().filter(|l| l.kind != Kind::Smooth && l.visible == seen) {
            let mut run: Vec<Vec2> = Vec::new();
            for two in found.flat.windows(2) {
                let (a, b) = (two[0], two[1]);
                if (b - a).length() < 1e-3 {
                    continue;
                }
                if [0.2, 0.5, 0.8].iter().all(|&t| drawn.iter().any(|d| away(*d, a + (b - a) * t) < UNDER)) {
                    finish(&mut out, &mut run);
                } else {
                    if run.is_empty() {
                        run.push(a);
                    }
                    run.push(b);
                    drawn.push([a, b]);
                }
            }
            finish(&mut out, &mut run);
        }
        out
    })
}

/// Ends a run of pieces.
fn finish(out: &mut Vec<Vec<Vec2>>, run: &mut Vec<Vec2>) {
    let taken = std::mem::take(run);
    if length_of(&taken) > 0.3 {
        out.push(taken);
    }
}

/// How far a point is from a straight piece.
fn away([a, b]: [Vec2; 2], p: Vec2) -> f64 {
    let way = b - a;
    let t = ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
    (a + way * t - p).length()
}

fn length_of(line: &[Vec2]) -> f64 {
    line.windows(2).map(|two| (two[1] - two[0]).length()).sum()
}

/// The length of all polylines.
pub(super) fn length(lines: &[Vec<Vec2>]) -> f64 {
    lines.iter().map(|line| length_of(line)).sum()
}

/// Each polyline cut into dashes that go on around its corners.
pub(super) fn cut_up(lines: &[Vec<Vec2>], dash: f64, gap: f64) -> Vec<Vec<Vec2>> {
    let mut out = Vec::new();
    for line in lines {
        let count = ((length_of(line) + gap) / (dash + gap)).round().max(1.0);
        let one = (length_of(line) - (count - 1.0) * gap) / count;
        for number in 0..count as usize {
            let from = number as f64 * (one + gap);
            let mut piece = Vec::new();
            let mut way = 0.0;
            for two in line.windows(2) {
                let step = (two[1] - two[0]).length();
                let (low, high) = ((from - way).max(0.0), (from + one - way).min(step));
                if high > low {
                    let at = |s: f64| two[0] + (two[1] - two[0]) * (s / step);
                    if piece.is_empty() {
                        piece.push(at(low));
                    }
                    piece.push(at(high));
                }
                way += step;
            }
            finish(&mut out, &mut piece);
        }
    }
    out
}

/// Each polyline as one round wire with mitred corners on the front of a board. `None` when there are none.
pub(super) fn wires_of(shapes: &mut Shapes, frame: &Frame, lines: &[Vec<Vec2>], thick: f64) -> Result<Option<Body>> {
    let place = |p: &Vec2| frame.origin + frame.x * p.x + frame.y * p.y + frame.z * (thick / 2.0);
    let mut all = Vec::new();
    for points in lines {
        let points: Vec<Vec3> = points.iter().map(place).collect();
        all.extend(mitred(shapes, &points, thick)?);
    }
    if all.is_empty() { Ok(None) } else { together(&all).map(Some) }
}
