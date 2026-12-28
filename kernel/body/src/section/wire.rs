// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of curves put together where they end in one point.

use super::SAME;
use geom::Segment;
use num::Vec3;

/// Ends this close together are one, in millimetres. An edge that is a spline is less exact than a line.
pub(crate) const JOINT: f64 = 1e-5;

/// A piece of a curve on a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Where it runs. A line, a circle and an ellipse are exact; so is a spline that says so in the text of the function
    /// that made it, and any other one lies at most 1e-6 mm beside the true curve.
    pub curve: Segment,
    /// The faces on which it lies, as numbers in `Topology::faces`: two for a piece of an edge.
    pub faces: Vec<u32>,
    /// The same for the second body, where there is one.
    pub others: Vec<u32>,
}

/// Pieces that hang together, each beginning where the one before it ends. Where three or more meet in one point, all of
/// them end there.
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    /// In walking order.
    pub pieces: Vec<Piece>,
    /// The end is the start again.
    pub closed: bool,
}

impl Wire {
    /// The length of all pieces, in millimetres.
    pub fn length(&self) -> f64 {
        self.pieces.iter().map(|piece| piece.curve.length()).sum()
    }
}

impl Piece {
    fn ends(&self) -> [Vec3; 2] {
        [self.curve.start_point(), self.curve.end_point()]
    }

    fn turned(self) -> Piece {
        Piece { curve: self.curve.reversed(), ..self }
    }

    fn middle(&self) -> Vec3 {
        self.curve.curve.point((self.curve.start + self.curve.end) / 2.0)
    }
}

/// The pieces as wires. What two faces both give, as along the edge between them, counts once and names both.
pub(crate) fn wires(pieces: Vec<Piece>) -> Vec<Wire> {
    let pieces = once(pieces);
    let mut places: Vec<Vec3> = Vec::new();
    let mut at = |p: Vec3| {
        let known = places.iter().position(|&q| (p - q).length() <= JOINT);
        known.unwrap_or_else(|| {
            places.push(p);
            places.len() - 1
        })
    };
    let ends: Vec<[usize; 2]> = pieces.iter().map(|piece| piece.ends().map(&mut at)).collect();
    let mut meeting = vec![Vec::new(); places.len()];
    for (number, own) in ends.iter().enumerate() {
        own.iter().for_each(|&end| meeting[end].push(number));
    }
    let mut pieces: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
    let mut wires = Vec::new();
    // First from the ends of open wires, then around the closed ones
    let is_end = |place: usize| meeting[place].len() != 2;
    let begins = (0..ends.len()).flat_map(|i| [(i, 0), (i, 1)]).filter(|&(i, side)| is_end(ends[i][side]));
    for (first, side) in begins.chain((0..ends.len()).map(|i| (i, 0))) {
        let (mut number, mut from) = (first, ends[first][side]);
        let start = from;
        let mut own = Vec::new();
        while let Some(piece) = pieces[number].take() {
            let forwards = ends[number][0] == from;
            from = ends[number][usize::from(forwards)];
            own.push(if forwards { piece } else { piece.turned() });
            let next = meeting[from].iter().find(|&&other| pieces[other].is_some());
            match next {
                Some(&next) if !is_end(from) => number = next,
                _ => break,
            }
        }
        if !own.is_empty() {
            wires.push(Wire { pieces: own, closed: from == start });
        }
    }
    wires
}

/// Pieces that lie on each other as one.
fn once(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut kept: Vec<Piece> = Vec::with_capacity(pieces.len());
    let near = |a: Vec3, b: Vec3| (a - b).length() <= JOINT;
    for piece in pieces {
        let [start, end] = piece.ends();
        let length = piece.curve.length();
        if length <= SAME {
            continue;
        }
        let is_known = |other: &&mut Piece| {
            let [first, last] = other.ends();
            let same_ends = near(start, first) && near(end, last) || near(start, last) && near(end, first);
            let middle = other.middle();
            // A closed piece has the same ends as another one and can begin elsewhere
            let is_round = near(start, end) && near(first, last);
            let on = |p: Vec3| near(piece.curve.curve.point(piece.curve.nearest(p)), p);
            (same_ends || is_round) && on(middle) && on(first) && (length - other.curve.length()).abs() <= JOINT
        };
        match kept.iter_mut().find(is_known) {
            Some(other) => {
                add(&mut other.faces, piece.faces);
                add(&mut other.others, piece.others);
            }
            None => kept.push(piece),
        }
    }
    kept
}

fn add(faces: &mut Vec<u32>, more: Vec<u32>) {
    faces.extend(more);
    faces.sort_unstable();
    faces.dedup();
}
