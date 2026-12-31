// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which faces of a net become one face of the body: rectangles of them, as large as they come.

use crate::bezier::Bezier;
use crate::pieces::{Key, Pieces};
use geom::SplineSurface;

/// A rectangle of faces of the net.
pub(crate) struct Group {
    /// How many faces lie along u and along v.
    pub count: [usize; 2],
    /// Row by row along v: the number of the face and which of its corners is the first here.
    pub cells: Vec<(u32, usize)>,
}

/// Every face for itself.
pub(crate) fn single(count: u32) -> Vec<Group> {
    (0..count).map(|face| Group { count: [1, 1], cells: vec![(face, 0)] }).collect()
}

/// Rectangles that hold no sharp edge and have special points only in their corners. They grow from the faces in their
/// order, a row at a time to each side in turn.
pub(crate) fn merged(pieces: &Pieces) -> Vec<Group> {
    let mut taken = vec![false; pieces.net.count() as usize];
    let mut groups = Vec::new();
    for face in 0..pieces.net.count() {
        if taken[face as usize] {
            continue;
        }
        let mut group = Group { count: [1, 1], cells: vec![(face, 0)] };
        let mut open = [true; 4];
        while open.contains(&true) {
            for way in 0..4 {
                if open[way] {
                    open[way] = group.grow(pieces, &taken, way);
                }
            }
        }
        group.open_up(pieces);
        group.cells.iter().for_each(|(face, _)| taken[*face as usize] = true);
        groups.push(group);
    }
    groups
}

/// The face beyond one side of a face that is seen from its corner `first`, and from which corner it is seen there. The
/// sides count from the one along u through the first corner, counter-clockwise.
fn beyond(pieces: &Pieces, (face, first): (u32, usize), side: usize) -> Option<(u32, usize)> {
    let net = &pieces.net;
    let own = (first + side) % 4;
    let edge = net.sides(face)[own];
    if net.edges[edge as usize].sharp == f64::INFINITY {
        return None;
    }
    let other = net.across(edge, face)?;
    let start = net.face(face)[own];
    let at = net.face(other).iter().position(|p| *p == start)?;
    // The side there runs the other way: it begins where ours ends, so our start is the end of the side opposite to `side`
    Some((other, (at + 4 - (side + 3) % 4) % 4))
}

impl Group {
    pub fn cell(&self, a: usize, b: usize) -> (u32, usize) {
        self.cells[a * self.count[1] + b]
    }

    /// The cells along one side, in the direction in which the sides run around.
    pub fn side(&self, side: usize) -> Vec<(u32, usize)> {
        let [n, m] = self.count;
        match side {
            0 => (0..n).map(|a| self.cell(a, 0)).collect(),
            1 => (0..m).map(|b| self.cell(n - 1, b)).collect(),
            2 => (0..n).rev().map(|a| self.cell(a, m - 1)).collect(),
            _ => (0..m).rev().map(|b| self.cell(0, b)).collect(),
        }
    }

    /// Adds the row beyond a side, when all of it is free and fits.
    fn grow(&mut self, pieces: &Pieces, taken: &[bool], side: usize) -> bool {
        let row = self.side(side);
        let is_special =
            |(face, first): (u32, usize), corner: usize| pieces.special[face as usize][(first + corner) % 4];
        let mut new = Vec::with_capacity(row.len());
        for &cell in &row {
            let Some(next) = beyond(pieces, cell, side) else { return false };
            if taken[next.0 as usize] || self.cells.iter().any(|own| own.0 == next.0) {
                return false;
            }
            new.push(next);
        }
        // The old corners come to lie on two sides
        let (last, end) = (row.len() - 1, side + 1);
        if is_special(row[0], side) || is_special(row[last], end) {
            return false;
        }
        if is_special(new[0], side + 3) || is_special(new[last], side + 2) {
            return false;
        }
        for pair in new.windows(2) {
            if beyond(pieces, pair[0], side + 1) != Some(pair[1])
                || is_special(pair[0], side + 1)
                || is_special(pair[1], side)
                || is_special(pair[0], side + 2)
                || is_special(pair[1], side + 3)
            {
                return false;
            }
        }
        let [n, m] = self.count;
        match side {
            1 => self.cells.extend(new),
            3 => {
                new.reverse();
                self.cells.splice(0..0, new);
            }
            0 => {
                (0..n).rev().for_each(|a| self.cells.insert(a * m, new[a]));
            }
            _ => {
                new.reverse();
                (0..n).rev().for_each(|a| self.cells.insert((a + 1) * m, new[a]));
            }
        }
        self.count[(side + 1) % 2] += 1;
        true
    }

    /// Cuts a rectangle that goes all around and meets itself in two, and keeps the first half.
    fn open_up(&mut self, pieces: &Pieces) {
        for (side, along) in [(1, 0), (2, 1)] {
            let meets = |cell: &(u32, usize)| {
                beyond(pieces, *cell, side).is_some_and(|next| self.cells.iter().any(|own| own.0 == next.0))
            };
            if self.count[along] > 1 && self.side(side).iter().any(meets) {
                let [n, m] = self.count;
                let keep = self.count[along].div_ceil(2);
                let stays = |i: usize| if along == 0 { i / m < keep } else { i % m < keep };
                self.cells = (0..n * m).filter(|i| stays(*i)).map(|i| self.cells[i]).collect();
                self.count[along] = keep;
            }
        }
    }

    /// Its surface: one step of u and v for each face, bicubic.
    pub fn surface(&self, pieces: &Pieces) -> SplineSurface {
        let [n, m] = self.count;
        let mut breaks: [Vec<f64>; 2] = [vec![0.0, n as f64], vec![0.0, m as f64]];
        for a in 0..n {
            for b in 0..m {
                let (face, first) = self.cell(a, b);
                for &(depth, i, j) in pieces.of[face as usize].keys() {
                    let parts = 1u32 << depth;
                    let (i, j) = turned((i, j), parts, first);
                    for (list, from, step) in [(0, a, i), (1, b, j)] {
                        let at = |k: u32| from as f64 + f64::from(k) / f64::from(parts);
                        breaks[list].extend([at(step), at(step + 1)]);
                    }
                }
            }
        }
        let cap = 1.0 / f64::from(1u32 << pieces.depth);
        let is_cap = |a: usize, b: usize, corner: usize| {
            let (face, first) = self.cell(a, b);
            pieces.special[face as usize][(first + corner) % 4]
        };
        let low = is_cap(0, 0, 0);
        let right = is_cap(n - 1, 0, 1);
        let high = is_cap(n - 1, m - 1, 2);
        let left = is_cap(0, m - 1, 3);
        let rounded = [
            [(low || left).then_some(cap), (right || high).then_some(n as f64 - cap)],
            [(low || right).then_some(cap), (left || high).then_some(m as f64 - cap)],
        ];
        let knots = [0, 1].map(|k| {
            breaks[k].sort_by(f64::total_cmp);
            breaks[k].dedup();
            let last = breaks[k].len() - 1;
            let times = |(i, t): (usize, &f64)| match i {
                _ if i == 0 || i == last => 4,
                // Beside a cap only the slopes go on evenly
                _ if rounded[k].contains(&Some(*t)) => 2,
                _ => 1,
            };
            breaks[k].iter().enumerate().flat_map(|(i, t)| vec![*t; times((i, t))]).collect::<Vec<f64>>()
        });
        // The widest step under each point: the piece there says best where the point is
        let widest = knots.each_ref().map(|knots| {
            let step = |k: &usize| knots[k + 1] - knots[*k];
            let best = |i: usize| (i..i + 4).max_by(|a, b| step(a).total_cmp(&step(b))).unwrap_or(i);
            (0..knots.len() - 4).map(best).collect::<Vec<usize>>()
        });
        let mut points = Vec::with_capacity(widest[0].len() * widest[1].len());
        for (i, &k) in widest[0].iter().enumerate() {
            for (j, &l) in widest[1].iter().enumerate() {
                let middle = [(knots[0][k] + knots[0][k + 1]) * 0.5, (knots[1][l] + knots[1][l + 1]) * 0.5];
                let (piece, from, size) = self.piece(pieces, middle);
                let polar = |k: usize, at: usize| [1, 2, 3].map(|s| (knots[k][at + s] - from[k]) / size);
                points.push(piece.polar(polar(0, i), polar(1, j)));
            }
        }
        let [knots_u, knots_v] = knots;
        SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() }
    }

    /// The piece at a place, where it begins, and how wide it is.
    fn piece(&self, pieces: &Pieces, at: [f64; 2]) -> (Bezier, [f64; 2], f64) {
        let [a, b] = [0, 1].map(|k| (at[k] as usize).min(self.count[k] - 1));
        let (face, first) = self.cell(a, b);
        let (u, v) = (at[0] - a as f64, at[1] - b as f64);
        let mut found = None;
        for depth in 0..=31 {
            let parts = 1u32 << depth;
            let (i, j) = ((u * f64::from(parts)) as u32, (v * f64::from(parts)) as u32);
            let key: Key = {
                // From the directions of the group to those of the face
                let (i, j) = turned((i, j), parts, (4 - first) % 4);
                (depth, i, j)
            };
            if let Some(piece) = pieces.of[face as usize].get(&key) {
                let size = 1.0 / f64::from(parts);
                found =
                    Some((piece.turned(first), [a as f64 + f64::from(i) * size, b as f64 + f64::from(j) * size], size));
                break;
            }
        }
        // `pieces` leaves no place without one
        found.unwrap_or((Bezier([num::Vec3::ZERO; 16]), [a as f64, b as f64], 1.0))
    }

    /// The edges of the net around it, side by side: the number of the edge and the point where it begins.
    pub fn border(&self, pieces: &Pieces) -> [Vec<(u32, u32)>; 4] {
        [0, 1, 2, 3].map(|side| {
            let row = self.side(side).into_iter().map(|(face, first)| {
                let at = (first + side) % 4;
                (pieces.net.sides(face)[at], pieces.net.face(face)[at])
            });
            row.collect()
        })
    }
}

/// The number of a piece of a face among `parts` by `parts`, when the face is seen from another corner.
fn turned((i, j): (u32, u32), parts: u32, first: usize) -> (u32, u32) {
    let last = parts - 1;
    match first {
        0 => (i, j),
        1 => (j, last - i),
        2 => (last - i, last - j),
        _ => (last - j, i),
    }
}
