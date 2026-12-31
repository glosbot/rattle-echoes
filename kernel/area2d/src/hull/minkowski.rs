// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The Minkowski sum of two flat areas.

use super::convolve::{Piece, convolve};
use super::walk::{Step, line, walk};
use crate::{Area, BRIDGE, Border, common, join};
use geom::Segment;
use num::{Error, Result, Vec2};

/// How far ends of pieces may miss each other when they are chained, in millimetres.
const CHAIN: f64 = 1e-6;

/// The sum of two areas: every point of the first moved by every point of the second.
///
/// Each of `a` and `b` is the borders of one area or of several, outer borders counter-clockwise and holes the other way
/// round, as everywhere in this crate; borders that overlap are [`join`]ed first. Holes that the other area does not
/// fill stay. Pieces that are moved keep their curve and number. Two arcs give an arc, lines move, and the sum of
/// ellipses or splines with each other or with arcs is a spline within 0.0000001 mm, with the number of the piece of
/// `a`.
///
/// Refused: an area without any border, a border that comes straight back on itself, and two curves that are both flat
/// at the same direction (points of inflection that meet).
pub fn minkowski(a: &[Border], b: &[Border]) -> Result<Vec<Area>> {
    let (one, other) = (walks(a)?, walks(b)?);
    let mut found: Vec<Border> = Vec::new();
    for x in &one {
        for y in &other {
            let loops = chained(convolve(x, y)?)?;
            for area in join(&loops)? {
                found.extend(area.borders);
            }
        }
    }
    join(&found)
}

/// The walks of the simply connected parts of some areas.
fn walks(borders: &[Border]) -> Result<Vec<Vec<Step>>> {
    let areas = join(borders)?;
    if areas.is_empty() {
        return Err(Error::refused("a Minkowski sum needs two areas, and one has no inside"));
    }
    let mut parts = Vec::new();
    for area in areas {
        cut_open(area, &mut parts, 0)?;
    }
    parts.iter().map(|part| walk(part)).collect()
}

/// The outer borders of an area, or of the strips that lines through its holes cut it into.
fn cut_open(area: Area, parts: &mut Vec<Border>, depth: u32) -> Result<()> {
    if area.borders.len() == 1 {
        parts.extend(area.borders);
        return Ok(());
    }
    if depth > 4 {
        return Err(Error::broken("the holes of an area could not be cut open"));
    }
    let (low, high) = bounds(&area.borders);
    // Upright lines through the holes, and then level ones.
    let level = depth % 2 == 1;
    let mut cuts: Vec<f64> = Vec::new();
    for hole in &area.borders[1..] {
        let (a, b) = bounds(std::slice::from_ref(hole));
        let cut =
            if level { (a.y + b.y) / 2.0 + (b.y - a.y) * 0.0137 } else { (a.x + b.x) / 2.0 + (b.x - a.x) * 0.0137 };
        if cuts.iter().all(|c| (c - cut).abs() > 1e-2) {
            cuts.push(cut);
        }
    }
    cuts.sort_by(f64::total_cmp);
    let (first, last) = if level { (low.y - 1.0, high.y + 1.0) } else { (low.x - 1.0, high.x + 1.0) };
    cuts.insert(0, first);
    cuts.push(last);
    for pair in cuts.windows(2) {
        let (from, to) = if level {
            (Vec2::new(low.x - 1.0, pair[0]), Vec2::new(high.x + 1.0, pair[1]))
        } else {
            (Vec2::new(pair[0], low.y - 1.0), Vec2::new(pair[1], high.y + 1.0))
        };
        for part in common(&area.borders, &[rectangle(from, to)?])? {
            cut_open(part, parts, depth + 1)?;
        }
    }
    Ok(())
}

fn rectangle(low: Vec2, high: Vec2) -> Result<Border> {
    let corners = [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)];
    (0..4)
        .map(|i| {
            let segment = line(corners[i], corners[(i + 1) % 4]).ok_or_else(|| Error::broken("an empty rectangle"))?;
            Ok((BRIDGE, segment))
        })
        .collect()
}

fn bounds(borders: &[Border]) -> (Vec2, Vec2) {
    let mut low = Vec2::new(f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for (_, segment) in borders.iter().flatten() {
        let (a, b) = segment.bounds();
        low = Vec2::new(low.x.min(a.x), low.y.min(a.y));
        high = Vec2::new(high.x.max(b.x), high.y.max(b.y));
    }
    (low, high)
}

/// The directed pieces as closed loops: at every place as many pieces leave as arrive.
fn chained(pieces: Vec<Piece>) -> Result<Vec<Border>> {
    let pieces: Vec<Piece> = pieces.into_iter().filter(|(_, s)| !is_dot(s)).collect();
    let starts: Vec<Vec2> = pieces.iter().map(|(_, s)| point(s, s.start)).collect();
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|&i, &j| starts[i].x.total_cmp(&starts[j].x));
    let mut used = vec![false; pieces.len()];
    let mut loops = Vec::new();
    let mut remaining: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
    for first in 0..remaining.len() {
        if used[first] {
            continue;
        }
        let mut here = first;
        let mut chain = Vec::new();
        loop {
            used[here] = true;
            let Some(piece) = remaining[here].take() else { break };
            let end = point(&piece.1, piece.1.end);
            chain.push(piece);
            if (end - starts[first]).length() <= CHAIN {
                break;
            }
            let low = order.partition_point(|&i| starts[i].x < end.x - CHAIN);
            let near = order[low..].iter().take_while(|&&i| starts[i].x <= end.x + CHAIN);
            let next = near
                .filter(|&&i| !used[i])
                .map(|&i| (i, (starts[i] - end).length()))
                .filter(|(_, d)| *d <= CHAIN)
                .min_by(|x, y| x.1.total_cmp(&y.1));
            let Some((next, _)) = next else {
                return Err(Error::broken(format!("the convolution of a Minkowski sum is open at {end:?}")));
            };
            here = next;
        }
        loops.push(chain);
    }
    Ok(loops)
}

fn point(segment: &Segment, t: f64) -> Vec2 {
    let p = segment.curve.point(t);
    Vec2::new(p.x, p.y)
}

fn is_dot(segment: &Segment) -> bool {
    segment.length() <= 1e-9
}
