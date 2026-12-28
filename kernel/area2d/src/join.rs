// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas made of other areas: joined, cut, and what they share.

use crate::corners::closed;
use crate::enclosed::areas_in;
use crate::{Area, Border};
use num::Result;

/// The areas that closed loops cover together. A point belongs to them unless as many loops go around it one way as the
/// other.
///
/// So the borders of areas, all in one list, give the areas joined: where they overlap, and where they only share a part
/// of their borders. The loops may cross and touch themselves and each other, and lie on each other.
///
/// The answer keeps the rules of [`enclosed`](crate::enclosed): the pieces keep their curves and numbers, and where
/// curves lie on each other, the first one counts. Areas that only meet in points stay apart.
///
/// Loops with small gaps are [`closed`], those with larger ones refused.
pub fn join(loops: &[Border]) -> Result<Vec<Area>> {
    combined([loops, &[]], |[one, _]| one != 0)
}

/// What the loops `from` cover and the loops `by` do not. Both are read as in [`join`].
pub fn cut(from: &[Border], by: &[Border]) -> Result<Vec<Area>> {
    combined([from, by], |[one, other]| one != 0 && other == 0)
}

/// What both groups of loops cover. Both are read as in [`join`].
pub fn common(one: &[Border], other: &[Border]) -> Result<Vec<Area>> {
    combined([one, other], |[one, other]| one != 0 && other != 0)
}

/// The areas where `is_in` is true for the numbers of times that each group of loops goes around.
fn combined(groups: [&[Border]; 2], is_in: fn([i32; 2]) -> bool) -> Result<Vec<Area>> {
    let (mut curves, mut sides, mut joints) = (Vec::new(), Vec::new(), Vec::new());
    for (group, loops) in groups.iter().enumerate() {
        for border in loops.iter() {
            let border = closed(border)?;
            let first = 2 * curves.len() as u32;
            let count = 2 * border.len() as u32;
            joints.extend((0..count).step_by(2).map(|i| [first + i + 1, first + (i + 2) % count]));
            for (number, segment) in border {
                let mut side = [0; 2];
                side[group] = if segment.start < segment.end { 1 } else { -1 };
                curves.push((number, segment));
                sides.push(side);
            }
        }
    }
    areas_in(&curves, &sides, &joints, "flat areas", |finder| {
        let net = finder.net;
        let rings = net.rings()?;
        let rounds = finder.rounds(&rings)?;
        // Is the area to the left of each step in?
        let mut left = vec![false; 2 * net.pieces.len()];
        for (ring, &rounds) in rings.iter().zip(&rounds) {
            ring.steps.iter().for_each(|&step| left[step as usize] = is_in(rounds));
        }
        // Only what lies between in and out is a border.
        let borders = (0..net.pieces.len()).filter(|i| left[2 * i] != left[2 * i + 1]);
        let (pieces, is_left_in): (Vec<_>, Vec<_>) = borders.map(|i| (net.pieces[i], left[2 * i])).unzip();
        let net = net.with(pieces);
        let rings = net.rings()?;
        let is_in = |step: u32| is_left_in[step as usize / 2] == step.is_multiple_of(2);
        if rings.iter().any(|ring| ring.steps.iter().any(|&step| is_in(step) != is_in(ring.steps[0]))) {
            return None;
        }
        finder.with(&net).areas(&rings, |ring| is_in(ring.steps[0]))
    })
}
