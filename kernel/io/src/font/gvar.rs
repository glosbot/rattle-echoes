// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Table 'gvar': how the points of the letters of a TrueType font move on its axes.

use super::Result;
use super::bytes::Bytes;
use super::store::fixed14;
use super::tuples::{self, Sets};
use num::Vec2;

/// How far each point of a letter has moved at `place`, not rounded: one for each point and then one for each of the four
/// points at its sides (`rest`). `points` are the places of all of them in the usual form, `ends` the last point of each
/// contour; a letter that is put together has the offsets of its parts as points and no contours.
pub(crate) fn deltas(gvar: Bytes<'_>, glyph: u16, points: &[Vec2], ends: &[usize], place: &[f64]) -> Result<Vec<Vec2>> {
    let mut out = vec![Vec2::ZERO; points.len()];
    if gvar.u16(0)? != 1 {
        return Err(gvar.wrong("has a version that this program doesn't read"));
    }
    let axes = usize::from(gvar.u16(4)?);
    let count = gvar.u16(12)?;
    if glyph >= count {
        return Ok(out);
    }
    let long = gvar.u16(14)? & 1 != 0;
    let offset = |i: usize| -> Result<usize> {
        if long { Ok(gvar.u32(20 + 4 * i)? as usize) } else { Ok(2 * usize::from(gvar.u16(20 + 2 * i)?)) }
    };
    let (start, end) = (offset(usize::from(glyph))?, offset(usize::from(glyph) + 1)?);
    if end < start {
        return Err(gvar.wrong("isn't in order"));
    }
    if end == start {
        return Ok(out);
    }
    let data = gvar.part(gvar.u32(16)? as usize + start, end - start)?;
    let shared_count = usize::from(gvar.u16(6)?);
    let shared_at = gvar.u32(8)? as usize;
    if shared_count.saturating_mul(2 * axes) > gvar.len() {
        return Err(gvar.wrong("lists more places than it can hold"));
    }
    let mut shared = Vec::with_capacity(shared_count * axes);
    for i in 0..shared_count * axes {
        shared.push(fixed14(gvar, shared_at + 2 * i)?);
    }
    let sets = Sets { data, at: 0, axes, shared: &shared };
    for set in tuples::read(&sets, place, points.len(), 2)? {
        let mut moved = vec![None; points.len()];
        for i in 0..set.deltas[0].len() {
            let item = set.items.as_ref().map_or(i, |items| items[i]);
            moved[item] = Some(Vec2::new(set.deltas[0][i], set.deltas[1][i]));
        }
        infer(&mut moved, points, ends);
        for (out, moved) in out.iter_mut().zip(moved) {
            *out = *out + moved.unwrap_or(Vec2::ZERO) * set.scalar;
        }
    }
    Ok(out)
}

/// Gives the points of each contour that have no change one from the changes of their neighbours ("inferred deltas").
fn infer(moved: &mut [Option<Vec2>], points: &[Vec2], ends: &[usize]) {
    let mut first = 0;
    for &end in ends {
        let contour = first..=end;
        first = end + 1;
        let touched: Vec<usize> = contour.clone().filter(|&i| moved[i].is_some()).collect();
        if touched.is_empty() {
            continue;
        }
        for i in contour {
            if moved[i].is_some() {
                continue;
            }
            // The nearest point with a change before and after, round the contour.
            let before = touched.iter().rev().find(|&&t| t < i).or(touched.last()).copied();
            let after = touched.iter().find(|&&t| t > i).or(touched.first()).copied();
            let (Some(a), Some(b)) = (before, after) else { continue };
            let (Some(da), Some(db)) = (moved[a], moved[b]) else { continue };
            let one = |p: f64, at_a: f64, at_b: f64, da: f64, db: f64| {
                if at_a == at_b {
                    return if da == db { da } else { 0.0 };
                }
                let (low, high, low_by, high_by) =
                    if at_a < at_b { (at_a, at_b, da, db) } else { (at_b, at_a, db, da) };
                if p <= low {
                    low_by
                } else if p >= high {
                    high_by
                } else {
                    low_by + (high_by - low_by) * (p - low) / (high - low)
                }
            };
            let p = points[i];
            moved[i] = Some(Vec2::new(
                one(p.x, points[a].x, points[b].x, da.x, db.x),
                one(p.y, points[a].y, points[b].y, da.y, db.y),
            ));
        }
    }
}
