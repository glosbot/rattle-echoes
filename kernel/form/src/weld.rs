// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points and edges that become one, edges cut open, and edges, points and faces taken away.

use crate::cage::{Cage, edge};
use crate::choose::{beside, chosen_faces};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Where the point lies into which several are welded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeldAt {
    /// Where the first point of the group was.
    #[default]
    First,
    /// In the middle of the group.
    Middle,
}

/// A cage whose points were renumbered.
#[derive(Clone, Debug, PartialEq)]
pub struct Welded {
    /// The new cage.
    pub cage: Cage,
    /// The new number of each old point, `None` for one that is gone.
    pub points: Vec<Option<u32>>,
}

/// Takes out the points that no face uses and the sharpness of edges that are not there any more, and numbers the rest in
/// their old order. The result passes `check`.
pub(crate) fn tidy(cage: Cage) -> Result<Welded> {
    let used: BTreeSet<u32> = cage.faces.iter().flatten().copied().collect();
    let mut points = vec![None; cage.points.len()];
    let mut result = Cage::default();
    for &i in &used {
        points[i as usize] = Some(result.points.len() as u32);
        result.points.push(cage.points[i as usize]);
    }
    let new = |i: u32| points.get(i as usize).copied().flatten();
    result.faces = cage.faces.iter().map(|f| f.iter().filter_map(|&i| new(i)).collect()).collect();
    let edges = result.edge_faces();
    for (&[a, b], &sharp) in &cage.creases {
        if let (Some(a), Some(b)) = (new(a), new(b))
            && edges.contains_key(&edge(a, b))
        {
            result.creases.insert(edge(a, b), sharp);
        }
    }
    result.corners = cage.corners.iter().filter_map(|(&i, &s)| Some((new(i)?, s))).collect();
    result.check()?;
    Ok(Welded { cage: result, points })
}

/// Gives an edge or a point the sharpness, unless it has a larger one.
fn raise<K: Ord>(all: &mut BTreeMap<K, f64>, at: K, sharp: f64) {
    let now = all.entry(at).or_insert(sharp);
    *now = now.max(sharp);
}

/// Makes each group of points one point, which gets the smallest number of the group. A corner that follows itself in a
/// face falls away, and so does a face that keeps fewer than three; where sharp edges or points come together the larger
/// sharpness stays. Refused: a point in two groups, and a result that is no cage (an edge of three faces, a face with a
/// corner twice, two faces on each other).
pub fn weld_points(cage: &Cage, groups: &[Vec<u32>], at: WeldAt) -> Result<Welded> {
    cage.check()?;
    if groups.is_empty() {
        return Err(Error::refused("no points are chosen"));
    }
    let mut to: Vec<u32> = (0..cage.points.len() as u32).collect();
    let mut places = cage.points.clone();
    let mut taken = BTreeSet::new();
    for group in groups {
        if let Some(i) = group.iter().find(|i| **i as usize >= cage.points.len()) {
            return Err(Error::refused(format!("point {i} is not in the cage")));
        }
        if let Some(i) = group.iter().find(|i| !taken.insert(**i)) {
            return Err(Error::refused(format!("point {i} is named twice")));
        }
        let Some(&kept) = group.iter().min() else {
            return Err(Error::refused("a group of points to weld is empty"));
        };
        places[kept as usize] = match at {
            WeldAt::First => cage.points[group[0] as usize],
            WeldAt::Middle => {
                group.iter().fold(Vec3::ZERO, |sum, &i| sum + cage.points[i as usize]) / group.len() as f64
            }
        };
        group.iter().for_each(|&i| to[i as usize] = kept);
    }
    let mut result = Cage { points: places, ..Cage::default() };
    let mut known = BTreeSet::new();
    for face in &cage.faces {
        let mut corners: Vec<u32> = face.iter().map(|&i| to[i as usize]).collect();
        corners.dedup();
        while corners.len() > 1 && corners.first() == corners.last() {
            corners.pop();
        }
        if corners.len() < 3 {
            continue;
        }
        let mut set = corners.clone();
        set.sort_unstable();
        if !known.insert(set) {
            return Err(Error::refused("after welding two faces would lie on each other"));
        }
        result.faces.push(corners);
    }
    for (&[a, b], &sharp) in &cage.creases {
        let (a, b) = (to[a as usize], to[b as usize]);
        if a != b {
            raise(&mut result.creases, edge(a, b), sharp);
        }
    }
    for (&i, &sharp) in &cage.corners {
        raise(&mut result.corners, to[i as usize], sharp);
    }
    let mut welded = tidy(result)?;
    welded.points = to.iter().map(|&i| welded.points[i as usize]).collect();
    Ok(welded)
}

/// Welds all points that are no farther apart than a distance (mm, above 0), also through further points between them,
/// each group into its middle, see `weld_points`. Where nothing is that near the cage comes back as it was.
pub fn weld_near(cage: &Cage, distance: f64) -> Result<Welded> {
    cage.check()?;
    if !(distance > 0.0 && distance.is_finite()) {
        return Err(Error::refused("points are welded within a distance above 0"));
    }
    fn root(of: &mut [u32], mut i: u32) -> u32 {
        while of[i as usize] != i {
            of[i as usize] = of[of[i as usize] as usize];
            i = of[i as usize];
        }
        i
    }
    let n = cage.points.len();
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by(|&a, &b| cage.points[a as usize].x.total_cmp(&cage.points[b as usize].x));
    let mut of: Vec<u32> = (0..n as u32).collect();
    let mut steps = 0usize;
    for (k, &a) in order.iter().enumerate() {
        let p = cage.points[a as usize];
        for &b in &order[k + 1..] {
            let q = cage.points[b as usize];
            if q.x - p.x > distance {
                break;
            }
            steps += 1;
            if steps > 100_000_000 {
                return Err(Error::limit("welding among more than a hundred million pairs of near points"));
            }
            if (q - p).length() <= distance {
                let (x, y) = (root(&mut of, a), root(&mut of, b));
                of[x.max(y) as usize] = x.min(y);
            }
        }
    }
    let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for i in 0..n as u32 {
        groups.entry(root(&mut of, i)).or_default().push(i);
    }
    let groups: Vec<Vec<u32>> = groups.into_values().filter(|g| g.len() > 1).collect();
    if groups.is_empty() {
        return Ok(Welded { cage: cage.clone(), points: (0..n as u32).map(Some).collect() });
    }
    weld_points(cage, &groups, WeldAt::Middle)
}

/// Cuts the net open along edges: their two faces get points of their own wherever the cut parts the faces around a
/// point. Old points keep their numbers, the copies are new; both sides are as sharp as the edge was, and so are the
/// copies of a sharp point. Refused: an edge of a rim, and edges that the cut leaves whole (one edge alone inside).
pub fn unweld_edges(cage: &Cage, edges: &[[u32; 2]]) -> Result<Cage> {
    cage.check()?;
    if edges.is_empty() {
        return Err(Error::refused("no edges are chosen"));
    }
    let all = cage.edge_faces();
    let mut cut = BTreeSet::new();
    for &e in edges {
        if beside(&all, e)?.len() != 2 {
            return Err(Error::refused(format!("the edge {}-{} lies at a rim and is open already", e[0], e[1])));
        }
        cut.insert(edge(e[0], e[1]));
    }
    let mut at: Vec<Vec<u32>> = vec![Vec::new(); cage.points.len()];
    for (number, face) in cage.faces.iter().enumerate() {
        face.iter().for_each(|&i| at[i as usize].push(number as u32));
    }
    let mut result = cage.clone();
    for &p in &cut.iter().flatten().copied().collect::<BTreeSet<u32>>() {
        // The faces around the point fall into groups that hang together through edges that are not cut
        let mut waiting: BTreeSet<u32> = at[p as usize].iter().copied().collect();
        let mut first = true;
        while let Some(start) = waiting.pop_first() {
            let mut group = vec![start];
            let mut k = 0;
            while let Some(&face) = group.get(k) {
                k += 1;
                for n in [cage.after(face, p), cage.before(face, p)] {
                    if cut.contains(&edge(p, n)) {
                        continue;
                    }
                    for &other in &all[&edge(p, n)] {
                        if waiting.remove(&other) {
                            group.push(other);
                        }
                    }
                }
            }
            if std::mem::take(&mut first) {
                continue;
            }
            let copy = result.points.len() as u32;
            result.points.push(cage.points[p as usize]);
            if let Some(&sharp) = cage.corners.get(&p) {
                result.corners.insert(copy, sharp);
            }
            for &face in &group {
                result.faces[face as usize].iter_mut().filter(|c| **c == p).for_each(|c| *c = copy);
            }
        }
    }
    let now = result.edge_faces();
    for &[a, b] in &cut {
        for &face in &all[&[a, b]] {
            let new = |i: u32| {
                let k = cage.faces[face as usize].iter().position(|c| *c == i).unwrap_or(0);
                result.faces[face as usize][k]
            };
            let side = edge(new(a), new(b));
            if now[&side].len() != 1 {
                return Err(Error::refused(format!("cutting the edge {a}-{b} alone leaves it whole")));
            }
            if let Some(&sharp) = cage.creases.get(&[a, b]) {
                result.creases.insert(side, sharp);
            }
        }
    }
    // Sharp edges that only moved with their face
    for (&[a, b], &sharp) in &cage.creases {
        if cut.contains(&[a, b]) {
            continue;
        }
        let face = all[&[a, b]][0] as usize;
        let new = |i: u32| {
            let k = cage.faces[face].iter().position(|c| *c == i).unwrap_or(0);
            result.faces[face][k]
        };
        let side = edge(new(a), new(b));
        result.creases.remove(&[a, b]);
        result.creases.insert(side, sharp);
    }
    Ok(tidy(result)?.cage)
}

/// Joins two rims with the same number of points, given by their numbers in `rims`, into one line of edges: their points
/// are welded in pairs, turned so that the sum of the squared distances of the pairs is smallest. `at` says where they
/// meet; `First` leaves the rim `a` where it is.
pub fn merge_rims(cage: &Cage, a: usize, b: usize, at: WeldAt) -> Result<Welded> {
    cage.check()?;
    let rims = cage.rims();
    let (Some(first), Some(second)) = (rims.get(a), rims.get(b)) else {
        return Err(Error::refused(format!("the cage has {} rims, numbered from 0", rims.len())));
    };
    if a == b {
        return Err(Error::refused("a rim cannot be joined with itself"));
    }
    if first.len() != second.len() {
        return Err(Error::refused(format!(
            "the two rims have {} and {} points; only equal numbers can be joined",
            first.len(),
            second.len()
        )));
    }
    if first.iter().any(|i| second.contains(i)) {
        return Err(Error::refused("the two rims share a point"));
    }
    let k = best_turn(cage, first, second);
    let n = first.len();
    let groups: Vec<Vec<u32>> = (0..n).map(|i| vec![first[i], second[(k + n - i) % n]]).collect();
    weld_points(cage, &groups, at)
}

/// The turn `k` for which the points `a[i]` and `b[k - i]`, which face each other across a gap, are nearest, by the sum
/// of the squared distances; the smallest of equals. Both chains have the same length, above 0.
pub(crate) fn best_turn(cage: &Cage, a: &[u32], b: &[u32]) -> usize {
    let n = a.len();
    let sum = |k: usize| {
        let gap = |i: usize| cage.points[a[i] as usize] - cage.points[b[(k + n - i) % n] as usize];
        (0..n).map(|i| gap(i).dot(gap(i))).sum::<f64>()
    };
    (0..n).map(|k| (sum(k), k)).min_by(|x, y| x.0.total_cmp(&y.0)).map_or(0, |x| x.1)
}

/// Joins two edges that lie at rims into one. The ends are paired so that the two faces look to the same side; `at` says
/// where the edge lies (`First`: where the edge `a` is). Edges with a common end are zipped together there.
pub fn merge_edges(cage: &Cage, a: [u32; 2], b: [u32; 2], at: WeldAt) -> Result<Welded> {
    cage.check()?;
    let edges = cage.edge_faces();
    // The edge as its one face walks it
    let walked = |e: [u32; 2]| {
        let &[face] = beside(&edges, e)? else {
            return Err(Error::refused(format!("the edge {}-{} does not lie at a rim", e[0], e[1])));
        };
        Ok(if cage.after(face, e[0]) == e[1] { e } else { [e[1], e[0]] })
    };
    let (first, second) = (walked(a)?, walked(b)?);
    if edge(a[0], a[1]) == edge(b[0], b[1]) {
        return Err(Error::refused("an edge cannot be joined with itself"));
    }
    let groups: Vec<Vec<u32>> = [[first[0], second[1]], [first[1], second[0]]]
        .into_iter()
        .filter(|[x, y]| x != y)
        .map(|g| g.to_vec())
        .collect();
    if groups.iter().flatten().collect::<BTreeSet<_>>().len() != 2 * groups.len() {
        return Err(Error::refused("these two edges cannot be joined: a point would be welded twice"));
    }
    weld_points(cage, &groups, at)
}

/// Merges the faces on both sides of each edge; with `dissolve` the ends of these edges that are left with two edges are
/// taken out as well (not sharp points, and not where a face would keep fewer than three corners). The merged face gets the
/// smallest of their numbers, the others move up. Refused: an edge of a rim, and faces whose union is not a disc with
/// one simple border (a ring, an edge between them that was not named).
pub fn erase_edges(cage: &Cage, edges: &[[u32; 2]], dissolve: bool) -> Result<Welded> {
    cage.check()?;
    if edges.is_empty() {
        return Err(Error::refused("no edges are chosen"));
    }
    let all = cage.edge_faces();
    let mut gone = BTreeSet::new();
    for &e in edges {
        if beside(&all, e)?.len() != 2 {
            return Err(Error::refused(format!("the edge {}-{} lies at a rim; delete its face instead", e[0], e[1])));
        }
        gone.insert(edge(e[0], e[1]));
    }
    let mut faces: Vec<Option<Vec<u32>>> = cage.faces.iter().cloned().map(Some).collect();
    let mut seen = BTreeSet::new();
    for &start in gone.iter().flat_map(|e| &all[e]) {
        if !seen.insert(start) {
            continue;
        }
        let mut group = vec![start];
        let mut k = 0;
        while let Some(&face) = group.get(k) {
            k += 1;
            for [a, b] in cage.sides(face) {
                if gone.contains(&edge(a, b)) {
                    for &other in &all[&edge(a, b)] {
                        if seen.insert(other) {
                            group.push(other);
                        }
                    }
                }
            }
        }
        group.sort_unstable();
        let merged = union(cage, &group, &gone)?;
        group.iter().for_each(|&f| faces[f as usize] = None);
        faces[group[0] as usize] = Some(merged);
    }
    let mut result = Cage { faces: faces.into_iter().flatten().collect(), ..cage.clone() };
    result.creases.retain(|e, _| !gone.contains(e));
    let sets: BTreeSet<Vec<u32>> = result
        .faces
        .iter()
        .map(|f| {
            let mut set = f.clone();
            set.sort_unstable();
            set
        })
        .collect();
    if sets.len() != result.faces.len() {
        return Err(Error::refused("after erasing two faces would lie on each other"));
    }
    if dissolve {
        for &p in &gone.iter().flatten().copied().collect::<BTreeSet<u32>>() {
            take_out(&mut result, p);
        }
    }
    tidy(result)
}

/// The one face that a group of faces makes without the edges between them.
fn union(cage: &Cage, group: &[u32], gone: &BTreeSet<[u32; 2]>) -> Result<Vec<u32>> {
    let sides: BTreeSet<[u32; 2]> = group.iter().flat_map(|&f| cage.sides(f)).collect();
    let mut next = BTreeMap::new();
    let mut inner = BTreeSet::new();
    let mut count = 0;
    for &[a, b] in &sides {
        if sides.contains(&[b, a]) {
            if !gone.contains(&edge(a, b)) {
                return Err(Error::refused(format!("erasing these edges would also take away the edge {a}-{b}")));
            }
            inner.insert(edge(a, b));
        } else {
            count += 1;
            if next.insert(a, b).is_some() {
                return Err(Error::refused("the faces to merge only touch in a point of their border"));
            }
        }
    }
    let points: BTreeSet<u32> = sides.iter().flatten().copied().collect();
    // Points minus edges plus faces is 1 for a disc and for nothing else that has one border
    let euler = points.len() as i64 - (inner.len() + count) as i64 + group.len() as i64;
    let Some((&first, _)) = next.first_key_value() else {
        return Err(Error::refused("the faces to merge have no border"));
    };
    let mut face = vec![first];
    let mut at = next[&first];
    while at != first && face.len() <= count {
        face.push(at);
        let Some(&following) = next.get(&at) else { break };
        at = following;
    }
    if face.len() != count || euler != 1 {
        return Err(Error::refused("the faces to merge do not make a disc with one border"));
    }
    // Begin where the face with the smallest number began, when that corner is left
    if let Some(k) = cage.faces[group[0] as usize].iter().find_map(|p| face.iter().position(|q| q == p)) {
        face.rotate_left(k);
    }
    Ok(face)
}

/// Takes a point with two edges out of its faces; the edge that joins its neighbours is as sharp as the sharper one.
/// Leaves it where it is when it is sharp itself, has other edges, or a face would be spoiled.
fn take_out(cage: &mut Cage, p: u32) {
    if cage.corners.contains_key(&p) {
        return;
    }
    let edges = cage.edge_faces();
    let ends: Vec<u32> = edges.keys().filter(|e| e.contains(&p)).map(|e| e[0] + e[1] - p).collect();
    let [a, b] = ends[..] else { return };
    let around: Vec<usize> = (0..cage.faces.len()).filter(|&f| cage.faces[f].contains(&p)).collect();
    if edges.contains_key(&edge(a, b)) || around.iter().any(|&f| cage.faces[f].len() < 4) {
        return;
    }
    around.iter().for_each(|&f| cage.faces[f].retain(|c| *c != p));
    let sharp = [a, b].iter().filter_map(|&n| cage.creases.remove(&edge(p, n))).reduce(f64::max);
    if let Some(sharp) = sharp {
        cage.creases.insert(edge(a, b), sharp);
    }
}

/// Makes all faces around a point one face, for each of the points. A point inside the cage is gone then; one at a rim is
/// cut off the rim as well. Refused where the faces around do not make one face, see `erase_edges`.
pub fn erase_points(cage: &Cage, points: &[u32]) -> Result<Welded> {
    cage.check()?;
    if points.is_empty() {
        return Err(Error::refused("no points are chosen"));
    }
    if let Some(i) = points.iter().find(|i| **i as usize >= cage.points.len()) {
        return Err(Error::refused(format!("point {i} is not in the cage")));
    }
    let chosen: BTreeSet<u32> = points.iter().copied().collect();
    let all = cage.edge_faces();
    let edges: Vec<[u32; 2]> = all
        .iter()
        .filter(|(e, faces)| faces.len() == 2 && e.iter().any(|i| chosen.contains(i)))
        .map(|(e, _)| *e)
        .collect();
    let rim: BTreeSet<u32> = all
        .iter()
        .filter(|(_, faces)| faces.len() == 1)
        .flat_map(|(e, _)| e.iter().copied())
        .filter(|i| chosen.contains(i))
        .collect();
    let merged = if edges.is_empty() {
        Welded { cage: cage.clone(), points: (0..cage.points.len() as u32).map(Some).collect() }
    } else {
        erase_edges(cage, &edges, false)?
    };
    let mut result = merged.cage;
    for &p in &rim {
        let Some(p) = merged.points[p as usize] else { continue };
        for face in result.faces.iter_mut().filter(|f| f.contains(&p)) {
            if face.len() < 4 {
                return Err(Error::refused("cutting this point off the rim would leave a face with two corners"));
            }
            face.retain(|c| *c != p);
        }
    }
    let welded = tidy(result)?;
    let points = merged.points.iter().map(|p| p.and_then(|p| welded.points[p as usize])).collect();
    Ok(Welded { cage: welded.cage, points })
}

/// Takes faces away and opens the cage there. Points that no face uses go with them. Refused when no face would be left,
/// and where the faces that stay would only hang together in a point.
pub fn delete_faces(cage: &Cage, faces: &[u32]) -> Result<Welded> {
    cage.check()?;
    let gone = chosen_faces(cage, faces)?;
    if gone.len() == cage.faces.len() {
        return Err(Error::refused("no face of the cage would be left"));
    }
    let kept = (0..cage.faces.len() as u32).filter(|f| !gone.contains(f));
    tidy(Cage { faces: kept.map(|f| cage.faces[f as usize].clone()).collect(), ..cage.clone() })
}
