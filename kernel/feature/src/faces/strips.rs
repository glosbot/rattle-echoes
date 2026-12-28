// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closes the gap of roundings and bevels: each of them shrinks across its length to one edge between the two faces beside
//! it, and the small faces in the corners shrink to one point.
//!
//! Which borders of such a face run along it is seen where it passes smoothly into its neighbours, as a rounding does.
//! For a bevel the longest pair counts first, and then the others are tried.

use super::gap::finish;
use super::parts::{Parts, Side, apart, middle_of, place};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// So many ways to shrink a group of faces are worked out.
const WAYS: usize = 48;
/// Of so many ways for one face.
const EACH: usize = 6;

/// How a face shrinks.
#[derive(Clone, Debug)]
enum Way {
    /// To one corner.
    Point,
    /// To the edge between what lies along both sides. Each side runs in the direction in which the face walks it.
    Edge { sides: [Vec<Side>; 2], closed: bool },
}

/// The bodies that can come out, each with its new edges, and why others did not.
pub(super) type Found = (Vec<(Parts, Vec<Seam>)>, Option<Error>);

/// The ways that were found to close the gap of a group of faces, the best first, and for each way the new edges.
pub(super) fn close(parts: &Parts, group: &BTreeSet<usize>) -> Result<Found> {
    let owners = parts.owners();
    let outside = |side: Side| owners.get(&side.back()).map(|owner| owner.0).filter(|face| !group.contains(face));
    let mut choices: Vec<(usize, Vec<Way>)> = Vec::new();
    for face in group {
        let mut ways = ways(parts, *face, &outside)?;
        if ways.is_empty() {
            return Err(Error::refused(format!("face {face} does not lie between two others that could meet")));
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        ways.truncate(EACH);
        choices.push((*face, ways.into_iter().map(|(_, way)| way).collect()));
    }
    // The best for all, then another one for a single face, then for two
    let mut picks: Vec<Vec<usize>> = vec![vec![0; choices.len()]];
    for i in 0..choices.len() {
        for k in 1..choices[i].1.len() {
            let mut pick = picks[0].clone();
            pick[i] = k;
            picks.push(pick);
        }
    }
    for one in 1..picks.len() {
        for two in one + 1..picks.len() {
            let pick: Vec<usize> = picks[one].iter().zip(&picks[two]).map(|(a, b)| *a.max(b)).collect();
            if picks.len() < WAYS && !picks.contains(&pick) {
                picks.push(pick);
            }
        }
    }
    let (mut found, mut why) = (Vec::new(), None);
    for pick in picks.into_iter().take(WAYS) {
        let ways: Vec<(usize, &Way)> = choices.iter().zip(&pick).map(|((face, ways), i)| (*face, &ways[*i])).collect();
        match shrunk(parts, &ways, &outside) {
            Ok(done) => found.push(done),
            Err(error) => {
                why.get_or_insert(error);
            }
        }
    }
    Ok((found, why))
}

/// How one face can shrink, each with how unlikely it is.
fn ways(parts: &Parts, face: usize, outside: &dyn Fn(Side) -> Option<usize>) -> Result<Vec<(f64, Way)>> {
    let loops = &parts.face(face)?.loops;
    let all_outside = |border: &[Side]| border.iter().all(|side| outside(*side).is_some());
    if let [one, two] = &loops[..] {
        let closed = all_outside(one) && all_outside(two);
        let way = Way::Edge { sides: [one.clone(), two.clone()], closed: true };
        return Ok(if closed { vec![(0.0, way)] } else { Vec::new() });
    }
    let [border] = &loops[..] else { return Ok(Vec::new()) };
    let count = border.len();
    let length = |side: &Side| parts.edges[side.edge].curve.as_ref().map_or(0.0, |curve| curve.length());
    let smooth: Vec<bool> =
        border.iter().map(|side| outside(*side).is_some_and(|other| parts.smooth(side.edge, [face, other]))).collect();
    let whole: f64 = border.iter().map(length).sum();
    let mut result = Vec::new();
    let inner = border.iter().filter(|side| outside(**side).is_none()).count();
    if count > 1 {
        let unlikely = if inner == count { 0.0 } else { 5.0 * (count - inner) as f64 };
        result.push((unlikely, Way::Point));
    }
    // An end is one edge, or the corner before an edge
    let ends: Vec<(usize, bool)> = (0..count).flat_map(|i| [(i, true), (i, false)]).collect();
    for (k, &(i, one)) in ends.iter().enumerate() {
        for &(j, two) in &ends[k + 1..] {
            let between = |from: usize, edge: bool, to: usize| -> Vec<Side> {
                let first = if edge { from + 1 } else { from };
                let steps = (to + count - first % count) % count;
                (0..steps).map(|s| border[(first + s) % count]).collect()
            };
            if i == j {
                continue;
            }
            let sides = [between(i, one, j), between(j, two, i)];
            if sides.iter().any(|side| side.is_empty() || !all_outside(side)) {
                continue;
            }
            let mut unlikely = 0.0;
            for (at, edge) in [(i, one), (j, two)] {
                if edge {
                    unlikely += length(&border[at]) / whole + if smooth[at] { 10.0 } else { 0.0 };
                } else {
                    unlikely += 0.5;
                }
            }
            let sharp = (0..count).filter(|n| !smooth[*n] && ![(i, one), (j, two)].contains(&(*n, true))).count();
            if smooth.contains(&true) {
                unlikely += 3.0 * sharp as f64;
            }
            result.push((unlikely, Way::Edge { sides, closed: false }));
        }
    }
    Ok(result)
}

/// A new edge along a face that shrinks.
#[derive(Clone, Copy, Debug)]
pub(super) struct Seam {
    pub edge: usize,
    /// The face that has shrunk to it.
    pub face: usize,
    between: [usize; 2],
}

/// One face after the other along a side: its number, and the corner where it ends and the next one begins, with the share
/// of the whole length up to there.
fn runs(parts: &Parts, side: &[Side], outside: &dyn Fn(Side) -> Option<usize>) -> Vec<(usize, Vec<Side>, f64)> {
    let length = |side: &Side| parts.edges[side.edge].curve.as_ref().map_or(0.0, |curve| curve.length());
    let whole: f64 = side.iter().map(length).sum();
    let (mut result, mut past): (Vec<(usize, Vec<Side>, f64)>, f64) = (Vec::new(), 0.0);
    for own in side {
        past += length(own) / whole.max(1e-9);
        let Some(face) = outside(*own) else { continue };
        match result.last_mut() {
            Some((last, sides, end)) if *last == face => {
                sides.push(*own);
                *end = past;
            }
            _ => result.push((face, vec![*own], past)),
        }
    }
    result
}

fn shrunk(
    parts: &Parts,
    ways: &[(usize, &Way)],
    outside: &dyn Fn(Side) -> Option<usize>,
) -> Result<(Parts, Vec<Seam>)> {
    let mut own = parts.clone();
    let along: BTreeSet<usize> = ways
        .iter()
        .filter_map(|(_, way)| if let Way::Edge { sides, .. } = way { Some(sides) } else { None })
        .flat_map(|sides| sides.iter().flatten().map(|side| side.edge))
        .collect();
    // Corners become one when an edge between them shrinks
    let mut group: Vec<usize> = (0..parts.corners.len()).collect();
    fn root(group: &[usize], mut i: usize) -> usize {
        while group[i] != i {
            i = group[i];
        }
        i
    }
    let mut moved: BTreeSet<usize> = BTreeSet::new();
    let mut shrinking: BTreeSet<usize> = BTreeSet::new();
    for (face, _) in ways {
        for side in parts.face(*face)?.loops.iter().flatten() {
            moved.extend([parts.from(*side), parts.to(*side)]);
            if !along.contains(&side.edge) {
                shrinking.insert(side.edge);
                let (a, b) = (root(&group, parts.from(*side)), root(&group, parts.to(*side)));
                group[a.max(b)] = a.min(b);
            }
        }
    }
    // What takes the place of each side of a neighbour
    let mut instead: BTreeMap<Side, Vec<Side>> = BTreeMap::new();
    let mut seams: Vec<Seam> = Vec::new();
    for (face, way) in ways {
        let Way::Edge { sides: [one, two], closed } = way else { continue };
        let near = |p: Vec3| {
            // Between both sides, where the new edge will pass
            let nearest = |side: &[Side]| {
                let places = side.iter().filter_map(|side| parts.edges[side.edge].curve.as_ref());
                let places = places.map(|curve| curve.curve.point(curve.nearest(p)));
                places.min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length()))
            };
            match (nearest(one), nearest(two)) {
                (Some(a), Some(b)) => (a + b) * 0.5,
                _ => p,
            }
        };
        let back: Vec<Side> = two.iter().rev().copied().collect();
        let (mut left, mut right) = (runs(parts, one, outside), runs(parts, &back, outside));
        if *closed && (left.len() > 1 || right.len() > 1) {
            if left.len() > 1 && right.len() > 1 {
                return Err(Error::missing("a closed bevel or rounding with several faces on both sides", "feature"));
            }
            // The border begins in the middle of a run: the first face comes again at the end
            for runs in [&mut left, &mut right] {
                if runs.len() > 2 && runs[0].0 == runs[runs.len() - 1].0 {
                    let last = runs.pop();
                    runs[0].1.splice(0..0, last.into_iter().flat_map(|run| run.1));
                }
            }
        }
        let first = parts.from(one[0]);
        let mut at = if *closed && left.len() == 1 && right.len() > 1 {
            // Seen backwards, a side ends where the face begins to walk it
            parts.to(right[0].1[0])
        } else if *closed && left.len() > 1 {
            parts.from(left[0].1[0])
        } else {
            first
        };
        let begin = at;
        let last = if *closed { begin } else { parts.to(one[one.len() - 1]) };
        let (mut i, mut j) = (0, 0);
        loop {
            let (a, b) = (&left[i], &right[j]);
            let ends = [i + 1 == left.len(), j + 1 == right.len()];
            let step = match ends {
                [true, true] => None,
                [true, false] => Some(1),
                [false, true] => Some(0),
                _ => Some(usize::from(b.2 < a.2)),
            };
            let to = match step {
                None => last,
                Some(0) => parts.to(a.1[a.1.len() - 1]),
                Some(_) => parts.from(b.1[b.1.len() - 1]),
            };
            let run = match (left.len(), right.len()) {
                (1, 1) => Some(&one[..]),
                (_, 1) => Some(&a.1[..]),
                (1, _) => Some(&b.1[..]),
                _ => None,
            };
            let middle = match run {
                Some(run) => middle_of(parts, run[run.len() / 2]),
                None => (parts.corners[at] + parts.corners[to]) * 0.5,
            };
            let edge = own.edge(at, to, near(middle));
            if *closed && at == to {
                // Only to show the direction
                let old = &parts.edges[one[0].edge].curve;
                own.edges[edge].curve = old.as_ref().map(|c| if one[0].forward { c.clone() } else { c.reversed() });
                own.edges[edge].stale = true;
            }
            seams.push(Seam { edge, face: *face, between: [a.0, b.0] });
            // The neighbour on the first side walks it backwards
            instead.entry(a.1[0].back()).or_default().insert(0, Side { edge, forward: false });
            instead.entry(b.1[0].back()).or_default().push(Side { edge, forward: true });
            at = to;
            match step {
                None => break,
                Some(0) => i += 1,
                Some(_) => j += 1,
            }
        }
        own.faces[*face] = None;
    }
    for (face, _) in ways {
        own.faces[*face] = None;
    }
    // The neighbours get the new edges
    for number in 0..own.faces.len() {
        let Some(face) = &mut own.faces[number] else { continue };
        let gone = |side: &Side| along.contains(&side.edge) || shrinking.contains(&side.edge);
        if !face.loops.iter().flatten().any(gone) {
            continue;
        }
        own.changed.insert(number);
        for border in &mut face.loops {
            let new = |side: &Side| {
                if gone(side) { instead.get(side).cloned().unwrap_or_default() } else { vec![*side] }
            };
            *border = border.iter().flat_map(new).collect();
        }
        face.loops.retain(|border| !border.is_empty());
    }
    // The corners go to where all faces around them meet
    let mut around: BTreeMap<usize, (BTreeSet<usize>, Vec<Vec3>)> = BTreeMap::new();
    for corner in &moved {
        around.entry(root(&group, *corner)).or_default().1.push(parts.corners[*corner]);
    }
    let mut touched: BTreeSet<usize> = seams.iter().map(|seam| seam.edge).collect();
    for (number, face) in own.faces.iter().enumerate() {
        for side in face.iter().flat_map(|face| face.loops.iter().flatten()) {
            for corner in [own.edges[side.edge].start, own.edges[side.edge].end] {
                if moved.contains(&corner) {
                    around.entry(root(&group, corner)).or_default().0.insert(number);
                    touched.insert(side.edge);
                }
            }
        }
    }
    for edge in &touched {
        let edge = &mut own.edges[*edge];
        (edge.start, edge.end) = (root(&group, edge.start), root(&group, edge.end));
    }
    for (corner, (faces, places)) in &around {
        if faces.len() < 2 {
            continue;
        }
        let middle = places.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / places.len() as f64;
        let mut surfaces = Vec::new();
        for face in faces {
            surfaces.push(&own.face(*face)?.surface);
        }
        let found = own.room.corners(&surfaces, middle).first().copied();
        let found = found.ok_or_else(|| {
            let names: Vec<String> = faces.iter().map(usize::to_string).collect();
            Error::refused(format!("faces {} do not meet in a corner near {}", names.join(", "), place(middle)))
        })?;
        own.corners[*corner] = found;
    }
    for seam in &seams {
        let [a, b] = seam.between;
        if own.face(a)?.surface.same(&own.face(b)?.surface).is_some() {
            return Err(apart(seam.between, own.edges[seam.edge].near));
        }
    }
    finish(&mut own, &touched, false)?;
    Ok((own, seams))
}
