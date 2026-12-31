// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which borders belong to one face of a ball or a tube.

use body::exact::{Loop, Side};
use num::{Error, Result, Vec3};

/// A piece of such a border, with the face on its left, seen from outside.
#[derive(Clone, Debug)]
pub(super) struct Ring {
    pub start: u32,
    pub end: u32,
    pub sides: Vec<Side>,
    /// The normals along it.
    pub normals: Vec<Vec3>,
}

/// The borders of each face, from all pieces on one ball or tube.
pub(super) fn faces_of(pieces: &[Ring]) -> Result<Vec<Vec<Loop>>> {
    let closed = joined(pieces)?;
    // Two borders belong to one face unless a third one, or one of the two, has them on different sides
    let count = closed.len();
    let mut sides = vec![vec![true; count]; count];
    for (i, ring) in closed.iter().enumerate() {
        for (j, other) in closed.iter().enumerate() {
            sides[i][j] = i == j || is_left(&ring.normals, other.normals[other.normals.len() / 2]);
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..count {
        let fits = |group: &&mut Vec<usize>| {
            let first = group[0];
            sides[i][first] && sides[first][i] && (0..count).all(|k| sides[k][i] == sides[k][first])
        };
        match groups.iter_mut().find(fits) {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    let ring = |i: &usize| Loop::Edges(closed[*i].sides.clone());
    Ok(groups.iter().map(|group| group.iter().map(ring).collect()).collect())
}

/// The pieces in rings.
fn joined(pieces: &[Ring]) -> Result<Vec<Ring>> {
    let mut left: Vec<Ring> = pieces.to_vec();
    let mut closed = Vec::new();
    while let Some(mut ring) = left.pop() {
        while ring.end != ring.start {
            let ends = |piece: &Ring| piece.start == ring.end;
            // Where several begin, the one that turns least away from the last
            let last = ring.normals[ring.normals.len() - 1];
            let gap = |piece: &Ring| (piece.normals[0] - last).length();
            let next =
                (0..left.len()).filter(|i| ends(&left[*i])).min_by(|a, b| gap(&left[*a]).total_cmp(&gap(&left[*b])));
            let next = next.ok_or_else(|| Error::broken("a hull: a face of a ball whose border is open"))?;
            let next = left.swap_remove(next);
            ring.end = next.end;
            ring.sides.extend(next.sides);
            ring.normals.extend(next.normals);
        }
        closed.push(ring);
    }
    Ok(closed)
}

/// Whether a normal lies to the left of a closed way, seen from outside. A way that stays in one place has everything on
/// its left.
fn is_left(way: &[Vec3], n: Vec3) -> bool {
    let steps = || way.iter().zip(way.iter().cycle().skip(1));
    let longest = steps().max_by(|(a, b), (c, d)| (**b - **a).length().total_cmp(&(**d - **c).length()));
    let Some((a, b)) = longest.filter(|(a, b)| (**b - **a).length() > 1e-9) else { return true };
    // A place just left of the way, and how often the shortest line from there crosses it
    let left = a.cross(*b);
    let middle = *a + *b;
    let start = middle.unit().and_then(|m| (m + left * (1e-3 / left.length()) * (*b - *a).length()).unit());
    let Some(start) = start else { return true };
    let normal = start.cross(n);
    let crossings = steps().filter(|(a, b)| {
        let (one, two) = (a.dot(normal), b.dot(normal));
        if (one < 0.0) == (two < 0.0) {
            return false;
        }
        // Where the step crosses the great circle, and whether that lies between both places
        let at = **a * (two / (two - one)) - **b * (one / (two - one));
        start.cross(at).dot(normal) >= 0.0 && at.cross(n).dot(normal) >= 0.0
    });
    crossings.count().is_multiple_of(2)
}
