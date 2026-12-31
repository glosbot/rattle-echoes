// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From single pairs of facets to whole lines on which two faces cross.

use super::exact::Sheet;
use crate::measure::{NONE, Net};
use num::Vec3;
use std::collections::{BTreeMap, HashMap};

/// A crossing without a length counts for nothing beside a longer one this near, in millimetres: it is the same one,
/// seen from a facet beside it.
const BESIDE: f64 = 0.1;
/// Places as near as this are the same, in millimetres.
const SAME: f64 = 1e-6;
/// The exact place may lie this far from that of the facets, in millimetres.
const FAR: f64 = 0.02;

/// Two facets that cross, and the piece of the line that they have in common.
#[derive(Clone, Copy)]
pub(super) struct Piece {
    pub triangles: [usize; 2],
    pub ends: [Vec3; 2],
    /// They lie on each other.
    pub lies: bool,
}

/// A line on which two faces cross.
pub(super) struct Line {
    pub faces: [u32; 2],
    pub at: Vec3,
    pub length: f64,
    /// The facets at that place.
    pub triangles: [usize; 2],
    /// The faces lie on each other somewhere.
    lies: bool,
}

impl Piece {
    fn length(&self) -> f64 {
        (self.ends[1] - self.ends[0]).length()
    }

    fn middle(&self) -> Vec3 {
        (self.ends[0] + self.ends[1]) * 0.5
    }

    fn is(&self, other: &Piece) -> bool {
        let same = |a: Vec3, b: Vec3| (a - b).length() <= SAME;
        let ([a, b], [c, d]) = (self.ends, other.ends);
        same(a, c) && same(b, d) || same(a, d) && same(b, c)
    }
}

/// The lines, in the order of their faces, and of the same faces in the order of their first facets.
pub(super) fn lines(net: &Net, pieces: &[Piece]) -> Vec<Line> {
    let mut by_faces: BTreeMap<[u32; 2], Vec<Piece>> = BTreeMap::new();
    for piece in pieces {
        let faces = piece.triangles.map(|t| net.face_of[t]);
        let turned = faces[0] > faces[1];
        let key = if turned { [faces[1], faces[0]] } else { faces };
        let [a, b] = piece.triangles;
        let own = Piece { triangles: if turned { [b, a] } else { [a, b] }, ..*piece };
        by_faces.entry(key).or_default().push(own);
    }
    let mut lines = Vec::new();
    for (faces, mut pieces) in by_faces {
        pieces.sort_by_key(|piece| piece.triangles);
        let chains = chains(net, &pieces);
        let count = chains.iter().max().map_or(0, |last| last + 1);
        let mut groups: Vec<Vec<Piece>> = vec![Vec::new(); count];
        for (piece, chain) in pieces.iter().zip(chains) {
            // A line along the common side of two facets belongs to both of them
            if !groups[chain].iter().any(|other| other.is(piece)) {
                groups[chain].push(*piece);
            }
        }
        lines.extend(groups.iter().filter_map(|group| line(faces, group)));
    }
    let long: Vec<Vec3> = lines.iter().filter(|line| line.length > SAME).map(|line| line.at).collect();
    let long_pieces: Vec<&Piece> = pieces.iter().filter(|piece| piece.length() > SAME).collect();
    lines.retain(|line| {
        line.length > SAME
            || line.lies
            || !(long.iter().any(|at| (*at - line.at).length() <= BESIDE)
                || long_pieces.iter().any(|piece| {
                    let near = super::triangle::on_side(line.at, piece.ends[0], piece.ends[1]);
                    (near - line.at).length() <= BESIDE
                }))
    });
    lines
}

/// The number of its chain for each piece: pieces hang together when the facets of both faces are the same or neighbours.
fn chains(net: &Net, pieces: &[Piece]) -> Vec<usize> {
    let mut of: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        of.entry(piece.triangles[0]).or_default().push(i);
    }
    let near = |t: usize| {
        let sides = (3 * t..3 * t + 3).map(|side| net.across[side]).filter(|other| *other != NONE);
        std::iter::once(t).chain(sides.map(|side| (side / 3) as usize)).collect::<Vec<usize>>()
    };
    let mut chain = vec![usize::MAX; pieces.len()];
    let mut count = 0;
    for start in 0..pieces.len() {
        if chain[start] != usize::MAX {
            continue;
        }
        chain[start] = count;
        let mut open = vec![start];
        while let Some(i) = open.pop() {
            let [a, b] = pieces[i].triangles;
            let second = near(b);
            for t in near(a) {
                for &k in of.get(&t).into_iter().flatten() {
                    if chain[k] == usize::MAX && second.contains(&pieces[k].triangles[1]) {
                        chain[k] = count;
                        open.push(k);
                    }
                }
            }
        }
        count += 1;
    }
    chain
}

fn line(faces: [u32; 2], pieces: &[Piece]) -> Option<Line> {
    let length = pieces.iter().map(Piece::length).sum::<f64>();
    let first = pieces.first()?.middle();
    let sum = pieces.iter().fold(Vec3::ZERO, |sum, piece| sum + (piece.middle() - first));
    let middle = first + sum * (1.0 / pieces.len() as f64);
    // The piece nearest to the middle of the whole, but none without a length when there is another one
    let far = |piece: &Piece| {
        let empty = if piece.length() > SAME { 0.0 } else { 1e9 };
        (piece.middle() - middle).length() + empty
    };
    let nearest = pieces.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
    Some(Line {
        faces,
        at: nearest.middle(),
        length,
        triangles: nearest.triangles,
        lies: pieces.iter().any(|piece| piece.lies),
    })
}

/// The place on both exact surfaces that is nearest to a place of the facets, by Newton's method. The place itself where
/// there is none near.
pub(super) fn exact(sheets: [&Sheet; 2], at: Vec3) -> Vec3 {
    let mut p = at;
    for _ in 0..20 {
        let [(_, m, a), (_, n, b)] = sheets.map(|sheet| sheet.nearest(p));
        // The least step that brings both distances to nothing
        let across = m.dot(n);
        let steep = 1.0 - across * across;
        if steep < 1e-9 {
            return at;
        }
        let (s, t) = ((a - across * b) / steep, (b - across * a) / steep);
        let step = m * s + n * t;
        p = p - step;
        if (p - at).length() > FAR || !p.is_finite() {
            return at;
        }
        if step.length() < 1e-10 {
            break;
        }
    }
    p
}
