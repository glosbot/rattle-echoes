// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The places on each curve at which it can become visible or hidden: where another one crosses it on the drawing, where
//! one ends beside it, where it turns back, where a face beside it turns away, and where it goes into another body.

use super::boxes::{Box2, Boxes, around};
use super::cover::{Cover, Of};
use super::source::Source;
use super::table::{flat, meeting, nearest_shares};
use num::{Vec2, root};

/// Curves this close to each other on the drawing meet, in millimetres. A curve without a name is as exact as 1e-6 mm.
pub(super) const MEET: f64 = 2e-6;
/// The end of one curve this close to another one lies on it, in millimetres.
const END: f64 = 1e-5;
/// Pieces shorter than this, in millimetres, are only rounding.
pub(super) const SHORT: f64 = 1e-6;
/// Below this sine two straight pieces run nearly the same way, and their curves can meet twice.
const SLIGHT: f64 = 0.2;

/// Curves whose directions differ by less than this sine only touch. The place where they do is `BLURRED` mm long.
const TOUCH: f64 = 0.01;
const BLURRED: f64 = 0.05;
/// Two places nearer than this are one, in millimetres: an outline ends as exactly as that on an edge.
const ONE: f64 = 2e-5;

/// A place on a curve, and how well it is known: 0 for its ends and where a face turns away, 1 for a crossing, 2 where
/// two curves only touch.
#[derive(Clone, Copy)]
struct Stop {
    t: f64,
    rank: u8,
}

/// The straight pieces of all curves in a tree.
pub(super) struct Net {
    /// For each piece its curve and its number there.
    pub pieces: Vec<(u32, u32)>,
    pub tree: Boxes,
}

pub(super) fn wider([low, high]: Box2, by: f64) -> Box2 {
    [low - Vec2::new(by, by), high + Vec2::new(by, by)]
}

impl Net {
    pub fn new(sources: &[Source]) -> Net {
        let mut pieces = Vec::new();
        let mut boxes = Vec::new();
        for (number, source) in (0..).zip(sources) {
            for i in 0..source.table.chords() {
                pieces.push((number, i as u32));
                boxes.push(wider(around(source.table.chord(i)), source.table.beside[i]));
            }
        }
        Net { pieces, tree: Boxes::new(boxes) }
    }
}

/// The stops of one curve, in the order in which it runs, with its start and its end.
pub(super) fn stops(cover: &Cover, sources: &[Source], net: &Net, number: usize, meets: &[Vec<usize>]) -> Vec<f64> {
    let source = &sources[number];
    let mut found = Vec::new();
    crossings(cover, sources, net, number, &mut found);
    found.extend(source.table.turns.iter().map(|&t| Stop { t, rank: 0 }));
    turning_away(cover, source, &mut found);
    for &other in &meets[source.body] {
        piercing(cover, source, other, &mut found);
    }
    sorted(cover, source, found)
}

fn crossings(cover: &Cover, sources: &[Source], net: &Net, number: usize, found: &mut Vec<Stop>) {
    let source = &sources[number];
    let (own, table) = (source.over(&cover.sight), &source.table);
    for i in 0..table.chords() {
        let piece = table.chord(i);
        let (from, to) = (table.t[i], table.t[i + 1]);
        let space = wider(around(piece), table.beside[i] + END);
        for near in net.tree.meeting(&space) {
            let (other, j) = (net.pieces[near].0 as usize, net.pieces[near].1 as usize);
            if other == number && i.abs_diff(j) < 2 {
                continue;
            }
            let there = &sources[other];
            let second = there.table.chord(j);
            let room = table.beside[i] + there.table.beside[j] + END;
            let (s, u, gap) = nearest_shares(piece, second);
            if gap > room {
                continue;
            }
            let over = there.over(&cover.sight);
            let (first, last) = (there.table.t[j], there.table.t[j + 1]);
            // An end of the other curve
            for (k, end) in [(j, first), (j + 1, last)] {
                if k == 0 || k == there.table.chords() {
                    let p = flat(over.at(end).0);
                    let (t, far) = own.nearest(p, from + (to - from) * super::table::on_line(p, piece[0], piece[1]).0);
                    if far <= END {
                        found.push(Stop { t, rank: 1 });
                    }
                }
            }
            let ways = [piece[1] - piece[0], second[1] - second[0]];
            let slight = ways[0].cross(ways[1]).abs() <= SLIGHT * ways[0].length() * ways[1].length();
            let mut starts = vec![(s, u)];
            if slight && room > 2.0 * END {
                for s in [0.0, 1.0] {
                    let p = piece[0] + ways[0] * s;
                    starts.push((s, super::table::on_line(p, second[0], second[1]).0));
                }
            }
            for (s, u) in starts {
                let (t, u, gap) = meeting(&own, &over, from + (to - from) * s, first + (last - first) * u);
                if gap <= MEET {
                    let [a, b] = [own.at(t).1, over.at(u).1].map(flat);
                    let touches = a.cross(b).abs() <= TOUCH * a.length() * b.length();
                    found.push(Stop { t, rank: if touches { 2 } else { 1 } });
                }
            }
        }
    }
}

/// Where a face beside the curve turns away from the viewer, or an outline begins to lie inside of its body.
fn turning_away(cover: &Cover, source: &Source, found: &mut Vec<Stop>) {
    for i in 0..source.faces.len() {
        let ground = cover.ground(Of { body: source.body, face: source.faces[i].0 });
        if matches!(ground.surface, geom::Surface::Plane { .. }) && cover.sight.view.eye.is_none() {
            continue;
        }
        let value = |t: f64| (source.facing(cover, i, t).unwrap_or(f64::NAN), 0.0);
        let values: Vec<f64> = source.table.t.iter().map(|&t| value(t).0).collect();
        for (k, two) in values.windows(2).enumerate() {
            if (two[0] < 0.0) != (two[1] < 0.0) {
                let t = root(value, source.table.t[k], source.table.t[k + 1]);
                found.extend(t.map(|t| Stop { t, rank: 0 }));
            }
        }
    }
}

/// Where the curve goes through the skin of another body.
fn piercing(cover: &Cover, source: &Source, other: usize, found: &mut Vec<Stop>) {
    let table = &source.table;
    for i in 0..table.chords() {
        let (from, to) = (table.t[i], table.t[i + 1]);
        for (share, face) in cover.pierced(other, table.at[i], table.at[i + 1]) {
            let ground = cover.ground(Of { body: other, face });
            let value = |t: f64| (ground.nearest(source.curve.curve.point(t)).distance, 0.0);
            // The exact place lies near the one of the facets
            let place = from + (to - from) * share;
            let mut room = (to - from).abs() / 64.0;
            let (low, high) = (from.min(to), from.max(to));
            let exact = loop {
                let ends = [(place - room).max(low), (place + room).min(high)];
                if let Some(t) = root(value, ends[0], ends[1]) {
                    break t;
                }
                if room > high - low {
                    break place;
                }
                room *= 4.0;
            };
            found.push(Stop { t: exact, rank: 1 });
        }
    }
}

/// Rising along the curve, the ends with them. Of places that are one the best known stays.
fn sorted(cover: &Cover, source: &Source, mut found: Vec<Stop>) -> Vec<f64> {
    let (start, end) = (source.curve.start, source.curve.end);
    let (low, high) = (start.min(end), start.max(end));
    found.retain(|stop| low < stop.t && stop.t < high);
    found.extend([start, end].map(|t| Stop { t, rank: 0 }));
    found.sort_by(|a, b| a.t.total_cmp(&b.t));
    let place = |t: f64| cover.sight.point(source.curve.curve.point(t));
    // Over the middle, so that a whole circle does not count as nothing
    let way = |a: f64, b: f64| {
        let middle = place((a + b) / 2.0);
        (place(a) - middle).length() + (place(b) - middle).length()
    };
    let mut kept: Vec<Stop> = Vec::with_capacity(found.len());
    for stop in found {
        let mut is_known = false;
        while let Some(last) = kept.last() {
            let reach = if last.rank.max(stop.rank) == 2 { BLURRED } else { ONE };
            let is_end = stop.t == high && last.t == low;
            if is_end || way(last.t, stop.t) > reach {
                break;
            }
            // The ends of the curve stay in any case
            if stop.t != high && (last.rank <= stop.rank || last.t == low) {
                is_known = true;
                break;
            }
            if last.t == low {
                break;
            }
            kept.pop();
        }
        if !is_known {
            kept.push(stop);
        }
    }
    let mut kept: Vec<f64> = kept.into_iter().map(|stop| stop.t).collect();
    if end < start {
        kept.reverse();
    }
    kept
}
