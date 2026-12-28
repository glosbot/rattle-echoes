// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The part of a flat face on one side of a straight line.

use super::patch::{Side, along};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// Ends closer than this are one point, and points this close to the line lie on it, in mm.
const SAME: f64 = 1e-7;

/// The parts of the face inside of `borders` (walked counter-clockwise around `normal`, holes clockwise) where
/// `gradient`·(p − `through`) is above 0; `gradient` lies in the plane. Each part has one outline and its holes.
pub(super) fn half(borders: &[Vec<Side>], normal: Vec3, gradient: Vec3, through: Vec3) -> Result<Vec<Vec<Vec<Side>>>> {
    let flat = || Error::broken("a flat face without directions");
    let up = gradient.unit().ok_or_else(flat)?;
    let level = |p: Vec3| up.dot(p - through);
    let ahead = up.cross(normal).unit().ok_or_else(flat)?;
    let map = |p: Vec3| Vec2::new(level(p), ahead.dot(p - through));

    let mut kept: Vec<Side> = Vec::new();
    let mut on: Vec<Side> = Vec::new();
    let mut stops: Vec<Vec3> = Vec::new();
    let mut all_kept = true;
    for side in borders.iter().flatten() {
        let piece = &side.piece;
        let mut cuts = crossings(piece, up, through);
        let sign = (piece.end - piece.start).signum();
        cuts.sort_by(|a, b| (a * sign).total_cmp(&(b * sign)));
        let mut from = piece.start;
        cuts.push(piece.end);
        for to in cuts {
            if (to - from) * sign <= 1e-9 {
                continue;
            }
            let part = Segment { curve: piece.curve.clone(), start: from, end: to };
            from = to;
            let values = [0.5, 0.25, 0.75].map(|share| level(along(&part, share)));
            let value = values.into_iter().fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
            for p in [part.start_point(), part.end_point()] {
                if level(p).abs() <= SAME {
                    stops.push(p);
                }
            }
            let part = Side { piece: part, whole: side.whole.clone() };
            if value > SAME {
                kept.push(part);
            } else {
                all_kept = false;
                if value >= -SAME {
                    on.push(part);
                }
            }
        }
    }
    if kept.is_empty() {
        return Ok(Vec::new());
    }
    if all_kept {
        return Ok(vec![borders.to_vec()]);
    }

    // The stretches of the line that lie in the face close the parts
    let height = |p: Vec3| ahead.dot(p - through);
    stops.sort_by(|a, b| height(*a).total_cmp(&height(*b)));
    stops.dedup_by(|a, b| (*a - *b).length() <= SAME);
    let outline: Vec<[Vec2; 2]> = borders.iter().flatten().flat_map(|side| chords(&side.piece, map)).collect();
    for pair in stops.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let middle = map((a + b) / 2.0);
        let covering = on.iter().find(|side| {
            let (one, two) = (height(side.piece.start_point()), height(side.piece.end_point()));
            one.min(two) - SAME <= middle.y && middle.y <= one.max(two) + SAME
        });
        let inside = match covering {
            Some(side) => height(side.piece.end_point()) > height(side.piece.start_point()),
            None => holds(&outline, middle),
        };
        if inside {
            let piece = crate::extrude::straight([a, b])?;
            let whole = covering.map_or_else(|| piece.clone(), |side| side.whole.clone());
            kept.push(Side { piece, whole });
        }
    }
    parts(kept, normal)
}

/// Where a piece crosses or touches the line, strictly inside of it.
fn crossings(piece: &Segment, up: Vec3, through: Vec3) -> Vec<f64> {
    let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
    let mut found = Vec::new();
    let wave = |frame: &Frame, major: f64, minor: f64, found: &mut Vec<f64>| {
        let (a, b, c) = (up.dot(frame.x) * major, up.dot(frame.y) * minor, up.dot(frame.origin - through));
        let size = a.hypot(b);
        if size <= SAME || c.abs() > size + SAME {
            return;
        }
        let (middle, reach) = (b.atan2(a), (-c / size).clamp(-1.0, 1.0).acos());
        for t in [middle - reach, middle + reach] {
            let turns = ((low - t) / TAU).ceil();
            let mut t = t + turns * TAU;
            while t < high {
                found.push(t);
                t += TAU;
            }
        }
    };
    match &piece.curve {
        Curve::Line { origin, direction } => {
            let slope = up.dot(*direction);
            if slope.abs() > 1e-12 {
                found.push(-up.dot(*origin - through) / slope);
            }
        }
        Curve::Circle { frame, radius } => wave(frame, *radius, *radius, &mut found),
        Curve::Ellipse { frame, major, minor } => wave(frame, *major, *minor, &mut found),
        curve @ Curve::Spline(spline) => {
            let count = 32 * spline.points.len();
            let value = |t: f64| (up.dot(curve.point(t) - through), up.dot(curve.derivatives(t)[1]));
            let at = |i: usize| low + (high - low) * i as f64 / count as f64;
            for i in 0..count {
                if value(at(i)).0 * value(at(i + 1)).0 < 0.0 {
                    found.extend(num::root(value, at(i), at(i + 1)));
                }
            }
        }
    }
    found.retain(|t| *t > low + 1e-9 && *t < high - 1e-9);
    found
}

/// A piece as straight stretches on the map.
fn chords(piece: &Segment, map: impl Fn(Vec3) -> Vec2) -> Vec<[Vec2; 2]> {
    let count = if matches!(piece.curve, Curve::Line { .. }) { 1 } else { 256 };
    let at = |i: usize| map(along(piece, i as f64 / count as f64));
    (0..count).map(|i| [at(i), at(i + 1)]).collect()
}

/// Whether a point of the map is inside an odd number of the closed chains.
fn holds(outline: &[[Vec2; 2]], p: Vec2) -> bool {
    let crosses =
        |[a, b]: &&[Vec2; 2]| (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x;
    outline.iter().filter(crosses).count() % 2 == 1
}

/// Puts pieces in order to closed chains, and each hole to the outline around it.
fn parts(mut pieces: Vec<Side>, normal: Vec3) -> Result<Vec<Vec<Vec<Side>>>> {
    let plane = Frame::around(Vec3::ZERO, normal).ok_or_else(|| Error::broken("a face without a normal"))?;
    let map = |p: Vec3| Vec2::new(plane.x.dot(p), plane.y.dot(p));
    let mut chains = Vec::new();
    while let Some(first) = pieces.pop() {
        let begin = first.piece.start_point();
        let mut chain = vec![first];
        loop {
            let end = chain[chain.len() - 1].piece.end_point();
            if (end - begin).length() <= 10.0 * SAME {
                break;
            }
            let gap = |side: &Side| (side.piece.start_point() - end).length();
            let next = (0..pieces.len()).min_by(|a, b| gap(&pieces[*a]).total_cmp(&gap(&pieces[*b])));
            let next = next.filter(|next| gap(&pieces[*next]) <= 10.0 * SAME);
            let next = next.ok_or_else(|| Error::broken("the forward part of a face does not close"))?;
            chain.push(pieces.swap_remove(next));
        }
        chains.push(chain);
    }
    let lines: Vec<Vec<[Vec2; 2]>> =
        chains.iter().map(|chain| chain.iter().flat_map(|side| chords(&side.piece, map)).collect()).collect();
    let area = |line: &Vec<[Vec2; 2]>| line.iter().map(|[a, b]| (*a - line[0][0]).cross(*b - line[0][0])).sum::<f64>();
    let outer: Vec<usize> = (0..chains.len()).filter(|i| area(&lines[*i]) > 0.0).collect();
    let mut found: Vec<Vec<Vec<Side>>> = outer.iter().map(|i| vec![chains[*i].clone()]).collect();
    for (i, chain) in chains.iter().enumerate() {
        if outer.contains(&i) {
            continue;
        }
        let around = outer.iter().position(|o| holds(&lines[*o], lines[i][0][0]));
        let around = around.ok_or_else(|| Error::broken("a hole without an outline around it"))?;
        found[around].push(chain.clone());
    }
    Ok(found)
}
