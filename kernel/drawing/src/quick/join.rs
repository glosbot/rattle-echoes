// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts pieces that follow each other in one state together into polylines.

use super::QuickLine;
use crate::hidden::Kind;
use num::{Vec2, Vec3};
use std::collections::{BTreeMap, HashMap};

/// A straight piece: its ends in space and on the drawing.
pub(super) struct Piece {
    pub(super) ends: [(Vec3, Vec2); 2],
    pub(super) kind: Kind,
    pub(super) visible: bool,
    pub(super) body: usize,
}

fn key(p: Vec3) -> [u64; 3] {
    [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits())
}

/// The polylines, sorted by body, kind and visibility. A line goes on through a point where exactly two pieces of its
/// sort end; where more meet it stops.
pub(super) fn joined(pieces: &[Piece]) -> Vec<QuickLine> {
    let mut sorts: BTreeMap<(usize, Kind, bool), Vec<&Piece>> = BTreeMap::new();
    for piece in pieces {
        sorts.entry((piece.body, piece.kind, piece.visible)).or_default().push(piece);
    }
    let mut lines = Vec::new();
    for ((body, kind, visible), pieces) in sorts {
        let mut at: HashMap<[u64; 3], Vec<(usize, usize)>> = HashMap::new();
        for (n, piece) in pieces.iter().enumerate() {
            for end in 0..2 {
                at.entry(key(piece.ends[end].0)).or_default().push((n, end));
            }
        }
        let mut used = vec![false; pieces.len()];
        // First the lines that have ends, then what closes on itself
        for closed in [false, true] {
            for (n, piece) in pieces.iter().enumerate() {
                for end in 0..2 {
                    if used[n] || !closed && at[&key(piece.ends[end].0)].len() == 2 {
                        continue;
                    }
                    let (mut points, mut flat) = (vec![piece.ends[end].0], vec![piece.ends[end].1]);
                    let (mut n, mut end) = (n, end);
                    loop {
                        used[n] = true;
                        let (p, f) = pieces[n].ends[1 - end];
                        points.push(p);
                        flat.push(f);
                        let there = &at[&key(p)];
                        let next = there.iter().find(|(m, _)| !used[*m]);
                        match next {
                            Some(&(m, e)) if there.len() == 2 => (n, end) = (m, e),
                            _ => break,
                        }
                    }
                    lines.push(QuickLine { points, flat, kind, visible, body });
                }
            }
        }
    }
    lines
}
