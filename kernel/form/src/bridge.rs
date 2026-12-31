// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Holes that are closed, and two holes that are joined by a tube of faces.

use crate::cage::{Cage, edge};
use crate::choose::{chosen_faces, edges_between};
use crate::divide::Changed;
use crate::weld::{best_turn, tidy};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// The most rows of faces along a tube.
const MOST_ROWS: u32 = 1000;

/// How a hole is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    /// One face with all points of the rim.
    #[default]
    Face,
    /// Triangles around a new point in the middle of the rim.
    Fan,
    /// Faces with four corners from side to side, for a rim with an even number of points, four or more. Of the ways to
    /// lay them the one with the shortest rungs is taken.
    Strips,
}

/// Closes the hole inside a rim, given by its number in `Cage::rims`. The new faces look to the side that the faces
/// around look to. New edges are smooth; the edges of the old rim stay as sharp as `creases` says, so a rim without a
/// sharpness is smooth then.
pub fn fill_hole(cage: &Cage, rim: usize, fill: Fill) -> Result<Changed> {
    cage.check()?;
    let rims = cage.rims();
    let Some(walked) = rims.get(rim) else {
        return Err(Error::refused(format!("the cage has {} rims, numbered from 0", rims.len())));
    };
    // A new face walks against the faces beside it
    let round: Vec<u32> = walked.iter().rev().copied().collect();
    let n = round.len();
    let mut result = cage.clone();
    match fill {
        Fill::Face => {
            let set: BTreeSet<u32> = round.iter().copied().collect();
            if cage.faces.iter().any(|f| f.len() == n && f.iter().all(|i| set.contains(i))) {
                return Err(Error::refused("the new face would lie on the one face that has this rim"));
            }
            result.faces.push(round);
        }
        Fill::Fan => {
            let middle = result.points.len() as u32;
            let sum = round.iter().fold(Vec3::ZERO, |sum, &i| sum + cage.points[i as usize]);
            result.points.push(sum / n as f64);
            result.faces.extend((0..n).map(|i| vec![round[i], round[(i + 1) % n], middle]));
        }
        Fill::Strips => {
            if !n.is_multiple_of(2) || n < 4 {
                return Err(Error::refused(format!("strips need a rim with an even number of points, not {n}")));
            }
            let edges = cage.edge_faces();
            let half = n / 2;
            let at = |i: usize| round[i % n];
            // Rung i joins the points s + i and s - 1 - i; the first and the last lie on the rim
            let rungs = |s: usize| (1..half - 1).map(move |i| [at(s + i), at(s + n - 1 - i)]);
            let length = |s: usize| {
                rungs(s)
                    .map(|[a, b]| {
                        let d = cage.points[a as usize] - cage.points[b as usize];
                        d.dot(d)
                    })
                    .sum::<f64>()
            };
            let best = (0..n)
                .filter(|&s| rungs(s).all(|[a, b]| !edges.contains_key(&edge(a, b))))
                .map(|s| (length(s), s))
                .min_by(|x, y| x.0.total_cmp(&y.0));
            let Some((_, s)) = best else {
                return Err(Error::refused("every way to lay strips uses an edge that the cage has already"));
            };
            for i in 0..half - 1 {
                result.faces.push(vec![at(s + i), at(s + i + 1), at(s + n - 2 - i), at(s + n - 1 - i)]);
            }
        }
    }
    result.check()?;
    let points = (cage.points.len() as u32..result.points.len() as u32).collect();
    let faces = (cage.faces.len() as u32..result.faces.len() as u32).collect();
    Ok(Changed { cage: result, points, faces })
}

/// One end of a bridge.
#[derive(Clone, Copy, Debug)]
pub enum End<'a> {
    /// A patch of faces, which is taken out; its border is the end.
    Faces(&'a [u32]),
    /// A rim of an open cage, by its number in `Cage::rims`.
    Rim(usize),
}

/// Joins two holes or two patches of faces by a tube of faces with four corners, in `rows` faces from end to end (1 to
/// 1000, the points between lie on straight lines). Both borders have the same number of points. Of the turns of the tube
/// against itself the one with the shortest ways is taken, and `twist` moves it on by so many points. Within one part of a
/// cage this makes a handle; two parts (`Cage::together`) become one.
///
/// The points that stay are renumbered in their old order, the faces that stay keep their order, and the tube comes last;
/// `points` are those between the ends. Sharpness stays on the edges of both borders, new edges are smooth. Refused: a
/// patch whose border is not one simple chain, ends that share a point or a face, and a tube that would use an edge of the
/// cage a third time.
pub fn bridge(cage: &Cage, a: End, b: End, rows: u32, twist: i32) -> Result<Changed> {
    cage.check()?;
    if rows == 0 || rows > MOST_ROWS {
        return Err(Error::refused(format!("a bridge has 1 to {MOST_ROWS} rows of faces")));
    }
    let rims = cage.rims();
    let mut gone = BTreeSet::new();
    // The border of an end in the order in which the faces of the tube walk it
    let mut border = |end: End| -> Result<Vec<u32>> {
        match end {
            End::Rim(number) => {
                let Some(rim) = rims.get(number) else {
                    return Err(Error::refused(format!("the cage has {} rims, numbered from 0", rims.len())));
                };
                Ok(rim.iter().rev().copied().collect())
            }
            End::Faces(faces) => {
                for f in chosen_faces(cage, faces)? {
                    if !gone.insert(f) {
                        return Err(Error::refused("the two ends of a bridge share a face"));
                    }
                }
                let chains = edges_between(cage, faces)?;
                let [chain] = &chains[..] else {
                    return Err(Error::refused("the border of an end of a bridge is one closed chain"));
                };
                if chain.points.iter().collect::<BTreeSet<_>>().len() != chain.points.len() {
                    return Err(Error::refused("the border of an end of a bridge passes a point twice"));
                }
                Ok(chain.points.clone())
            }
        }
    };
    let (first, second) = (border(a)?, border(b)?);
    let n = first.len();
    if second.len() != n {
        return Err(Error::refused(format!(
            "the two ends of a bridge have {n} and {} points; they need the same number",
            second.len()
        )));
    }
    if first.iter().any(|i| second.contains(i)) {
        return Err(Error::refused("the two ends of a bridge share a point"));
    }
    let turn = (best_turn(cage, &first, &second) as i64 + i64::from(twist)).rem_euclid(n as i64) as usize;
    let mut result = cage.clone();
    let kept = (0..cage.faces.len() as u32).filter(|f| !gone.contains(f));
    result.faces = kept.map(|f| cage.faces[f as usize].clone()).collect();
    let old_faces = result.faces.len() as u32;
    // Rows of points from the first end to the second, the second one turned to face the first
    let mut ring = first.clone();
    let far: Vec<u32> = (0..n).map(|i| second[(turn + n - i) % n]).collect();
    for row in 1..=rows {
        let next: Vec<u32> = if row == rows {
            far.clone()
        } else {
            let part = f64::from(row) / f64::from(rows);
            (0..n)
                .map(|i| {
                    let (from, to) = (cage.points[first[i] as usize], cage.points[far[i] as usize]);
                    result.points.push(from + (to - from) * part);
                    result.points.len() as u32 - 1
                })
                .collect()
        };
        for i in 0..n {
            let j = (i + 1) % n;
            result.faces.push(vec![ring[i], ring[j], next[j], next[i]]);
        }
        ring = next;
    }
    let made = result.points.len();
    let welded = tidy(result)?;
    let points = (cage.points.len()..made).filter_map(|i| welded.points[i]).collect();
    let faces = (old_faces..welded.cage.faces.len() as u32).collect();
    Ok(Changed { cage: welded.cage, points, faces })
}
