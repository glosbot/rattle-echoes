// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Growing out of a cage: extrusion of faces and of the edges of a rim.

use crate::cage::{Cage, edge};
use crate::crossing::uncrossed;
use crate::pull::chosen_faces;
use crate::thick::{angle_at, offset_way};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The most rows of one extrusion.
const MOST_STEPS: u32 = 1000;

/// Where extruded faces go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// All by this vector, in millimetres.
    Along(Vec3),
    /// Each along the normals, this many millimetres, outwards when positive. Where faces move together, each plane
    /// keeps the distance (least squares).
    Normal(f64),
}

/// Which edges of an extrusion are made sharp for ever.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Creased {
    /// The edges where the new wall begins.
    pub foot: bool,
    /// The edges where the new wall ends.
    pub rim: bool,
}

/// What an extrusion of faces gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Extruded {
    /// The new cage. Old faces keep their numbers, the walls follow.
    pub cage: Cage,
    /// The numbers of the faces that moved.
    pub faces: Vec<u32>,
}

/// What an extrusion of edges gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Grown {
    /// The new cage. Old points and faces keep their numbers.
    pub cage: Cage,
    /// The edges of the new rim, one for each chosen edge in the order of the numbers of the faces.
    pub edges: Vec<[u32; 2]>,
    /// The numbers of the new faces.
    pub faces: Vec<u32>,
}

fn usable(way: Way, steps: u32) -> Result<()> {
    let good = match way {
        Way::Along(v) => v.is_finite() && v.length() > 0.0,
        Way::Normal(d) => d.is_finite() && d != 0.0,
    };
    if !good {
        return Err(Error::refused("the way of an extrusion has to be finite and not 0"));
    }
    if steps == 0 {
        return Err(Error::refused("an extrusion has at least one step"));
    }
    if steps > MOST_STEPS {
        return Err(Error::limit(format!("an extrusion in more than {MOST_STEPS} steps")));
    }
    Ok(())
}

/// The cage with the chosen faces extruded. Faces that share edges move together: a tube of `steps` rows of quads
/// arises around the border of each such group, the inner points of a group just move and keep their numbers. The old
/// points of a border stay at the foot of the tube. Faces that meet in a point only move each for itself there.
///
/// Sharp edges and points inside a group move with it; those on a border stay at the foot, and the new edges are smooth
/// unless `creased` says otherwise.
///
/// Refused: a group without a border (all faces of a closed piece), and a cage whose surface then goes through itself or
/// touches itself, as far as [`crate::crossing`] sees it.
pub fn extrude_faces(cage: &Cage, faces: &[u32], way: Way, steps: u32, creased: Creased) -> Result<Extruded> {
    extrude(cage, faces, way, steps, creased, true)
}

/// Like `extrude_faces`, but every chosen face for itself: each gets its own tube, and two chosen faces that shared an
/// edge get a wall each on it.
pub fn extrude_each(cage: &Cage, faces: &[u32], way: Way, steps: u32, creased: Creased) -> Result<Extruded> {
    extrude(cage, faces, way, steps, creased, false)
}

fn extrude(cage: &Cage, faces: &[u32], way: Way, steps: u32, creased: Creased, together: bool) -> Result<Extruded> {
    let chosen = chosen_faces(cage, faces)?;
    usable(way, steps)?;
    let beside = cage.edge_faces();
    let joined = |a: u32, b: u32| {
        let both = &beside[&edge(a, b)];
        together && both.len() == 2 && both.iter().all(|f| chosen.contains(f))
    };
    if together {
        closed_groups(cage, &chosen, &joined)?;
    }
    // The chosen faces around each point
    let mut around: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut valence = vec![0; cage.points.len()];
    for (f, face) in cage.faces.iter().enumerate() {
        for &p in face {
            valence[p as usize] += 1;
            if chosen.contains(&(f as u32)) {
                around.entry(p).or_default().push(f as u32);
            }
        }
    }
    let rim: BTreeSet<u32> = beside.iter().filter(|(_, f)| f.len() == 1).flat_map(|(e, _)| *e).collect();
    let mut result = cage.clone();
    // The column of points of a border point in each fan of chosen faces, from foot to top
    let mut columns: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    let mut inner: BTreeSet<u32> = BTreeSet::new();
    for (&p, here) in &around {
        let mut left: BTreeSet<u32> = here.iter().copied().collect();
        while let Some(first) = left.pop_first() {
            let mut fan = vec![first];
            let mut at = 0;
            while let Some(&f) = fan.get(at) {
                at += 1;
                for other in [cage.after(f, p), cage.before(f, p)] {
                    if joined(p, other) {
                        for &g in &beside[&edge(p, other)] {
                            if left.remove(&g) {
                                fan.push(g);
                            }
                        }
                    }
                }
            }
            let is_inner = together && fan.len() == valence[p as usize] && !rim.contains(&p);
            let step = match way {
                Way::Along(v) => v,
                Way::Normal(d) => {
                    let planes: Result<Vec<_>> = fan
                        .iter()
                        .map(|&f| {
                            let n = cage
                                .normal(f)
                                .ok_or_else(|| Error::refused(format!("face {f} of the cage has no area")))?;
                            let corners = &cage.faces[f as usize];
                            let at = corners.iter().position(|c| *c == p).unwrap_or(0);
                            Ok((n, angle_at(cage, corners, at)))
                        })
                        .collect();
                    offset_way(&planes?, d, p)?
                }
            };
            let from = cage.points[p as usize];
            if is_inner {
                result.points[p as usize] = from + step;
                inner.insert(p);
                continue;
            }
            let mut column = vec![p];
            for k in 1..=steps {
                column.push(result.points.len() as u32);
                result.points.push(from + step * (f64::from(k) / f64::from(steps)));
            }
            for &f in &fan {
                columns.insert((p, f), column.clone());
            }
        }
    }
    let top = |p: u32, f: u32| columns.get(&(p, f)).and_then(|c| c.last().copied()).unwrap_or(p);
    for &f in &chosen {
        result.faces[f as usize] = cage.faces[f as usize].iter().map(|&p| top(p, f)).collect();
    }
    // Sharp edges inside a group move with it; all others stay where they are
    for (&[a, b], &s) in &cage.creases {
        if joined(a, b) {
            let f = beside[&[a, b]][0];
            result.creases.remove(&[a, b]);
            result.creases.insert(edge(top(a, f), top(b, f)), s);
        }
    }
    for &f in &chosen {
        for [a, b] in cage.sides(f) {
            if joined(a, b) {
                continue;
            }
            let (Some(left), Some(right)) = (columns.get(&(a, f)), columns.get(&(b, f))) else {
                return Err(Error::broken("a border of an extrusion without its points"));
            };
            for k in 0..steps as usize {
                result.faces.push(vec![left[k], right[k], right[k + 1], left[k + 1]]);
            }
            if creased.foot {
                result.creases.insert(edge(a, b), f64::INFINITY);
            }
            if creased.rim {
                result.creases.insert(edge(top(a, f), top(b, f)), f64::INFINITY);
            }
        }
    }
    result.check()?;
    uncrossed(&result, "the extruded cage")?;
    Ok(Extruded { cage: result, faces: chosen.into_iter().collect() })
}

/// Refuses a group of joined chosen faces that has no border.
fn closed_groups(cage: &Cage, chosen: &BTreeSet<u32>, joined: &dyn Fn(u32, u32) -> bool) -> Result<()> {
    let beside = cage.edge_faces();
    let mut left = chosen.clone();
    while let Some(first) = left.pop_first() {
        let mut group = vec![first];
        let mut at = 0;
        let mut border = false;
        while let Some(&f) = group.get(at) {
            at += 1;
            for [a, b] in cage.sides(f) {
                if !joined(a, b) {
                    border = true;
                    continue;
                }
                for &g in &beside[&edge(a, b)] {
                    if left.remove(&g) {
                        group.push(g);
                    }
                }
            }
        }
        if !border {
            return Err(Error::refused("the chosen faces are a whole closed piece: there is no border to grow from"));
        }
    }
    Ok(())
}

/// The cage with rows of quads grown out of edges of its rim: the ends of the chosen edges go by `way` (millimetres)
/// in `steps` rows. An edge that is not at the rim is refused. Sharp edges and points stay at the foot.
pub fn extrude_edges(cage: &Cage, edges: &[[u32; 2]], way: Vec3, steps: u32, creased: Creased) -> Result<Grown> {
    cage.check()?;
    usable(Way::Along(way), steps)?;
    if edges.is_empty() {
        return Err(Error::refused("no edges are chosen"));
    }
    let beside = cage.edge_faces();
    let mut chosen = BTreeMap::new();
    for &[a, b] in edges {
        match beside.get(&edge(a, b)).map(Vec::as_slice) {
            Some(&[face]) => chosen.insert((face, edge(a, b)), ()),
            Some(_) => return Err(Error::refused(format!("the edge {a}-{b} is not at the rim"))),
            None => return Err(Error::refused(format!("the edge {a}-{b} is not in the cage"))),
        };
    }
    let mut result = cage.clone();
    let mut columns: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for p in chosen.keys().flat_map(|(_, e)| *e).collect::<BTreeSet<_>>() {
        let mut column = vec![p];
        for k in 1..=steps {
            column.push(result.points.len() as u32);
            result.points.push(cage.points[p as usize] + way * (f64::from(k) / f64::from(steps)));
        }
        columns.insert(p, column);
    }
    let mut new_edges = Vec::new();
    let mut new_faces = Vec::new();
    for &(face, ends) in chosen.keys() {
        // The way the face walks the edge
        let [a, b] = if cage.after(face, ends[0]) == ends[1] { ends } else { [ends[1], ends[0]] };
        let (left, right) = (&columns[&a], &columns[&b]);
        for k in 0..steps as usize {
            new_faces.push(result.faces.len() as u32);
            result.faces.push(vec![right[k], left[k], left[k + 1], right[k + 1]]);
        }
        let last = edge(left[steps as usize], right[steps as usize]);
        new_edges.push(last);
        if creased.foot {
            result.creases.insert(ends, f64::INFINITY);
        }
        if creased.rim {
            result.creases.insert(last, f64::INFINITY);
        }
    }
    result.check()?;
    Ok(Grown { cage: result, edges: new_edges, faces: new_faces })
}
