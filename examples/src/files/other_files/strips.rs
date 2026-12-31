// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lines and black areas of a file as flat solids: a strip along every line, dash by dash, and a slab for every
//! area.

use super::read::{Drawn, Line};
use crate::Stage;
use crate::draw::{at, polygon, raise, together};
use echoes_kernel::{Body, Frame, Result, Vec2, Vec3};

/// How high the ink stands on the paper.
const INK: f64 = 0.3;

/// The dashes of a line as pieces of their own.
fn dashed(line: &Line) -> Vec<Vec<Vec2>> {
    if line.dashes.is_empty() {
        return vec![line.points.clone()];
    }
    let (mut all, mut run) = (Vec::new(), vec![line.points[0]]);
    let (mut place, mut left) = (0, line.dashes[0]);
    for two in line.points.windows(2) {
        let (mut from, to) = (two[0], two[1]);
        while (to - from).length() > left {
            from = from + (to - from) * (left / (to - from).length());
            if place % 2 == 0 {
                run.push(from);
                all.push(std::mem::take(&mut run));
            } else {
                run = vec![from];
            }
            place += 1;
            left = line.dashes[place % line.dashes.len()];
        }
        left -= (to - from).length();
        if place % 2 == 0 {
            run.push(to);
        }
    }
    all.push(run);
    all.retain(|run| !run.is_empty());
    all
}

/// The outline of a line of a width, with square ends. None when the line bends too sharply for one outline.
fn outline(points: &[Vec2], half: f64) -> Option<Vec<Vec3>> {
    let ways: Vec<Vec2> = points.windows(2).filter_map(|two| (two[1] - two[0]).unit()).collect();
    let (first, last) = (*ways.first()?, *ways.last()?);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, &point) in points.iter().enumerate() {
        let before = if i == 0 { first } else { ways[i - 1] };
        let after = ways.get(i).copied().unwrap_or(last);
        let along = (before + after).unit()?;
        let shift = if i == 0 {
            -half
        } else if i == points.len() - 1 {
            half
        } else {
            0.0
        };
        let side = Vec2::new(-along.y, along.x) * (half / along.dot(after).max(0.5));
        let middle = point + along * shift;
        left.push(at(middle.x + side.x, middle.y + side.y));
        right.push(at(middle.x - side.x, middle.y - side.y));
    }
    // A side that runs backwards would make the outline cross itself
    for side in [&left, &right] {
        let back = side.windows(2).zip(&ways).any(|(two, way)| (two[1] - two[0]).dot(at(way.x, way.y)) <= 0.0);
        if back {
            return None;
        }
    }
    left.extend(right.into_iter().rev());
    left.reverse();
    Some(left)
}

/// The line in pieces that bend little, with steps not shorter than its half width.
fn runs(points: &[Vec2], half: f64) -> Vec<Vec<Vec2>> {
    let mut thin = vec![points[0]];
    for (i, &point) in points.iter().enumerate().skip(1) {
        let kept = thin[thin.len() - 1];
        if (point - kept).length() >= 1.5 * half {
            thin.push(point);
        } else if i == points.len() - 1 && thin.len() > 1 {
            let end = thin.len() - 1;
            thin[end] = point;
        } else if i == points.len() - 1 {
            thin.push(point);
        }
    }
    let (mut all, mut run, mut turned) = (Vec::new(), vec![thin[0]], 0.0);
    for i in 1..thin.len() {
        run.push(thin[i]);
        let Some(next) = thin.get(i + 1) else { break };
        let way = |a: Vec2, b: Vec2| (b - a).unit().unwrap_or(Vec2::new(1.0, 0.0));
        let bend = way(thin[i - 1], thin[i]).dot(way(thin[i], *next)).clamp(-1.0, 1.0).acos();
        turned += bend;
        if bend > 0.7 || turned > 2.5 {
            all.push(std::mem::replace(&mut run, vec![thin[i]]));
            turned = 0.0;
        }
    }
    all.push(run);
    all
}

/// The lines of the file whose width `take` accepts, `bold` times as wide, as one body of strips on the sheet.
pub(super) fn strips(
    stage: &mut Stage,
    drawn: &Drawn,
    plane: &Frame,
    bold: f64,
    take: impl Fn(f64) -> bool,
) -> Result<Option<Body>> {
    let mut all = Vec::new();
    for line in drawn.lines.iter().filter(|line| take(line.width)) {
        // The smallest letters, thinner than any pen, keep their own width of h/10 or a little less, so that they do not
        // run together
        let half = line.width * if line.width < 0.28 { 0.9 } else { bold } / 2.0;
        for run in dashed(line).iter().flat_map(|dash| runs(dash, half)) {
            let mut pieces: Vec<Vec<Vec3>> = outline(&run, half).into_iter().collect();
            if pieces.is_empty() {
                pieces = run.windows(2).filter_map(|two| outline(two, half)).collect();
            }
            for corners in pieces {
                all.push(raise(&mut stage.shapes, plane, &[polygon(&corners)?], INK)?);
            }
        }
    }
    if all.is_empty() { Ok(None) } else { together(&all).map(Some) }
}

/// The black areas of the file, such as arrowheads.
pub(super) fn areas(stage: &mut Stage, drawn: &Drawn, plane: &Frame) -> Result<Option<Body>> {
    let mut all = Vec::new();
    for area in &drawn.areas {
        let mut borders = Vec::new();
        for border in area {
            let mut corners: Vec<Vec3> = Vec::new();
            for point in border {
                if corners.last().is_none_or(|last| (*last - at(point.x, point.y)).length() > 0.05) {
                    corners.push(at(point.x, point.y));
                }
            }
            if corners.len() > 1 && (corners[0] - corners[corners.len() - 1]).length() <= 0.05 {
                corners.pop();
            }
            borders.push(polygon(&corners)?);
        }
        all.push(raise(&mut stage.shapes, plane, &borders, INK + 0.05)?);
    }
    if all.is_empty() { Ok(None) } else { together(&all).map(Some) }
}
