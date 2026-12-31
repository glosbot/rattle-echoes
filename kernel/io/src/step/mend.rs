// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two faults of whole bodies that the faces of a file can have: a solid whose faces all look into it, and a surface body
//! with more than two faces at an edge. Both are mended, and `Step::repairs` says so.

use crate::exact::{Body, Face, Loop, Shell, Side};
use body::Shapes;
use geom::Surface;
use num::Vec3;
use std::collections::BTreeMap;

/// A normal that leads this much along a direction, or against it, says something about it.
const CLEAR: f64 = 0.01;
/// Places this close to the farthest one in a direction are the farthest, too, in millimetres.
const FARTHEST: f64 = 1e-6;
/// So many places of each edge are looked at.
const PLACES: u32 = 4;

/// Turns every face of a solid that looks inwards, as OpenCascade does. `true` when it was turned.
///
/// At the farthest places of a body in the six directions of the axes the faces look outwards. Where they seem not to,
/// `body::faces` has the last word: only a solid that it refuses as it is, and takes turned round, is turned.
pub fn turn_outwards(body: &mut Body) -> bool {
    if !body.solid || !looks_inwards(body) {
        return false;
    }
    let makes = |body: &Body| body::faces::body(&mut Shapes::default(), body).is_ok();
    let mut turned = body.clone();
    turned.faces.iter_mut().for_each(turn);
    let better = !makes(body) && makes(&turned);
    if better {
        *body = turned;
    }
    better
}

/// The face with its other side outwards.
fn turn(face: &mut Face) {
    face.flipped = !face.flipped;
    for border in &mut face.loops {
        if let Loop::Edges(sides) = border {
            sides.reverse();
            sides.iter_mut().for_each(|side| side.forward = !side.forward);
        }
    }
}

/// Whether the outer shell seems to be inside out. A guess: it may say so of a body that is not.
fn looks_inwards(body: &Body) -> bool {
    let Some(outer) = body.shells.first() else { return false };
    let mut places: Vec<(Vec3, &Face)> = Vec::new();
    for face in outer.faces.iter().map(|&number| &body.faces[number as usize]) {
        for border in &face.loops {
            match border {
                Loop::Corner(corner) => places.push((body.corners[*corner as usize], face)),
                Loop::Edges(sides) => {
                    for Side { edge, .. } in sides {
                        let curve = &body.edges[*edge as usize].curve;
                        let at = |i: u32| curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(PLACES);
                        places.extend((0..PLACES).map(|i| (curve.curve.point(at(i)), face)));
                    }
                }
            }
        }
    }
    if places.is_empty() {
        // Whole surfaces: the normals of a ball and a ring look out of them
        return outer.faces.iter().all(|&number| body.faces[number as usize].flipped);
    }
    let (mut good, mut bad) = (0, 0);
    for way in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
        let farthest = places.iter().map(|(p, _)| p.dot(way)).fold(f64::NEG_INFINITY, f64::max);
        let out = places.iter().filter(|(p, _)| p.dot(way) >= farthest - FARTHEST).filter_map(|&(p, face)| {
            let foot = face.surface.nearest(p);
            let normal = face.surface.normal(foot.u, foot.v)?;
            Some(if face.flipped { -normal.dot(way) } else { normal.dot(way) })
        });
        let (least, most) = out.fold((0.0f64, 0.0f64), |(least, most), one| (least.min(one), most.max(one)));
        if most > CLEAR {
            good += 1;
        } else if least < -CLEAR {
            bad += 1;
        }
    }
    bad > good
}

/// Turns the borders of faces of a surface body that walk an edge the same way as their neighbour. OpenCascade writes
/// some faces so, and on a surface that closes, borders the wrong way round mean the other part of it. Of two halves that
/// disagree the one is wrong whose surfaces close in more ways. The answer holds the numbers of the turned faces.
pub fn agree_sheet(body: &mut Body, shell: &Shell) -> Vec<u32> {
    let mut walks: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
    for &face in &shell.faces {
        for border in &body.faces[face as usize].loops {
            if let Loop::Edges(sides) = border {
                sides.iter().for_each(|side| walks.entry(side.edge).or_default().push((face, side.forward)));
            }
        }
    }
    // Neighbours, and whether they agree
    let mut neighbours: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
    for walks in walks.values() {
        if let [(a, a_forward), (b, b_forward)] = walks[..]
            && a != b
        {
            neighbours.entry(a).or_default().push((b, a_forward != b_forward));
            neighbours.entry(b).or_default().push((a, a_forward != b_forward));
        }
    }
    let ways = |face: u32| match &body.faces[face as usize].surface {
        Surface::Torus { .. } => 3,
        Surface::Sphere { .. } => 2,
        Surface::Spline(spline) => u32::from(spline.is_closed_u()) + u32::from(spline.is_closed_v()),
        Surface::Cylinder { .. } | Surface::Cone { .. } => 1,
        Surface::Plane { .. } => 0,
    };
    let mut side: BTreeMap<u32, bool> = BTreeMap::new();
    let mut wrong = Vec::new();
    'groups: for &first in &shell.faces {
        if side.contains_key(&first) || !neighbours.contains_key(&first) {
            continue;
        }
        side.insert(first, false);
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let face = group[next];
            next += 1;
            for &(other, same) in &neighbours[&face] {
                let expected = side[&face] == same;
                match side.get(&other) {
                    None => {
                        side.insert(other, expected);
                        group.push(other);
                    }
                    // A band with one side, such as that of Möbius: nothing is wrong that can be turned
                    Some(&known) if known != expected => continue 'groups,
                    Some(_) => {}
                }
            }
        }
        let (one, other): (Vec<u32>, Vec<u32>) = group.iter().partition(|face| side[*face]);
        let weight =
            |half: &[u32]| (half.len(), usize::MAX - half.iter().map(|&face| ways(face) as usize).sum::<usize>());
        if !one.is_empty() && weight(&one) != weight(&other) {
            wrong.extend(if weight(&one) < weight(&other) { one } else { other });
        }
    }
    for &face in &wrong {
        for border in &mut body.faces[face as usize].loops {
            if let Loop::Edges(sides) = border {
                sides.reverse();
                sides.iter_mut().for_each(|side| side.forward = !side.forward);
            }
        }
    }
    wrong
}

/// The faces of a shell in groups in which no edge has more than two of them. One group, the shell itself, for a shell
/// without such an edge.
pub fn apart(body: &Body, shell: &Shell) -> Vec<Shell> {
    let sides = |face: u32| {
        let borders = body.faces[face as usize].loops.iter();
        borders.flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] })
    };
    // The walks along each edge
    let mut walks: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
    for &face in &shell.faces {
        for side in sides(face) {
            walks.entry(side.edge).or_default().push((face, side.forward));
        }
    }
    let is_bad = |walks: &[(u32, bool)]| walks.len() > 2;
    if !walks.values().any(|walks| is_bad(walks)) {
        return vec![shell.clone()];
    }
    let mut taken: BTreeMap<u32, bool> = shell.faces.iter().map(|&face| (face, false)).collect();
    let mut result = Vec::new();
    for &first in &shell.faces {
        if taken[&first] {
            continue;
        }
        let mut group = vec![first];
        taken.insert(first, true);
        let mut next = 0;
        while next < group.len() {
            // Neighbours across edges that two faces share as they should
            for side in sides(group[next]) {
                let walks = &walks[&side.edge];
                if is_bad(walks) {
                    continue;
                }
                for &(other, _) in walks {
                    if !taken[&other] {
                        taken.insert(other, true);
                        group.push(other);
                    }
                }
            }
            next += 1;
        }
        // Two faces of a group can still meet at a bad edge: then each stands for itself
        let mut used = BTreeMap::<u32, usize>::new();
        group.iter().for_each(|&face| sides(face).for_each(|side| *used.entry(side.edge).or_default() += 1));
        let clashes = |face: &u32| {
            sides(*face).any(|side| {
                let here: Vec<(u32, bool)> =
                    walks[&side.edge].iter().copied().filter(|walk| group.contains(&walk.0)).collect();
                used[&side.edge] > 1 && is_bad(&here)
            })
        };
        let (alone, rest): (Vec<u32>, Vec<u32>) = group.iter().partition(|face| clashes(face));
        result.extend(alone.into_iter().map(|face| Shell { closed: false, faces: vec![face] }));
        if !rest.is_empty() {
            result.push(Shell { closed: false, faces: rest });
        }
    }
    result
}
