// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tools of edges that go on into each other, joined to one before the body is cut. So a chain of many short edges needs
//! one cut and not one for each, and no two ends of tools lie in the same place.

use super::SAME;
use super::corner::{Corners, Joint};
use body::{Body, Mesh};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// The tools with those of each chain in one, as far as their ends lie on each other: those of a line and of an arc may
/// have other corners outside of the body. `of` says for each tool to which edge of the step it belongs, and tools
/// without one stay as they are.
pub(super) fn welded(tools: Vec<(bool, Body)>, of: &[Option<usize>], corners: &Corners, air: u32) -> Vec<(bool, Body)> {
    let place: BTreeMap<usize, usize> =
        of.iter().enumerate().filter_map(|(place, edge)| Some(((*edge)?, place))).collect();
    let places = |pair: [usize; 2]| match pair.map(|edge| place.get(&edge).copied()) {
        [Some(one), Some(other)] => Some([one.min(other), one.max(other)]),
        _ => None,
    };
    let meets = |[one, other]: &[usize; 2]| tools[*one].0 == tools[*other].0;
    let ends = |joint: &Joint| joint.ends.map(|end| end.0);
    let joints: BTreeSet<[usize; 2]> =
        corners.joints.iter().filter_map(|joint| places(ends(joint))).filter(meets).collect();
    let mut result: Vec<Option<(bool, Body)>> = vec![None; tools.len()];
    for chain in groups(tools.len(), &joints) {
        let own: Vec<[usize; 2]> = joints.iter().filter(|joint| chain.contains(&joint[0])).copied().collect();
        let mut parts = vec![(chain, own)];
        if weld(&tools, &parts[0].0, &parts[0].1, air).is_none() {
            // Those that do close, two by two
            let closing: BTreeSet<[usize; 2]> = parts[0]
                .1
                .iter()
                .filter(|joint| weld(&tools, &joint[..], &[**joint], air).is_some())
                .copied()
                .collect();
            let inside = groups(tools.len(), &closing).into_iter().filter(|part| parts[0].0.contains(&part[0]));
            let with = |part: Vec<usize>| {
                let own = closing.iter().filter(|joint| part.contains(&joint[0])).copied().collect();
                (part, own)
            };
            parts = inside.map(with).collect();
        }
        for (part, own) in parts {
            if let Some(whole) = weld(&tools, &part, &own, air) {
                result[part[0]] = Some((tools[part[0]].0, whole));
            } else {
                part.iter().for_each(|number| result[*number] = Some(tools[*number].clone()));
            }
        }
    }
    result.into_iter().flatten().collect()
}

/// The numbers up to `count` in groups that hang together by these joints, each in rising order.
fn groups(count: usize, joints: &BTreeSet<[usize; 2]>) -> Vec<Vec<usize>> {
    let mut beside = vec![Vec::new(); count];
    for [one, other] in joints {
        beside[*one].push(*other);
        beside[*other].push(*one);
    }
    let mut seen = vec![false; count];
    let mut found = Vec::new();
    for first in 0..count {
        let (mut open, mut group) = (vec![first], Vec::new());
        while let Some(at) = open.pop() {
            if !std::mem::replace(&mut seen[at], true) {
                group.push(at);
                open.extend(&beside[at]);
            }
        }
        if !group.is_empty() {
            group.sort_unstable();
            found.push(group);
        }
    }
    found
}

/// One body of several whose ends lie on each other. `chosen` are their places among the tools, and `joints` the
/// pairs of them that belong together, the smaller number first. `None` if one of those does not close.
fn weld(tools: &[(bool, Body)], chosen: &[usize], joints: &[[usize; 2]], air: u32) -> Option<Body> {
    if let [one] = chosen {
        return Some(tools[*one].1.clone());
    }
    let parts: Vec<(usize, &Body)> = chosen.iter().map(|number| (*number, &tools[*number].1)).collect();
    let mut all: Vec<(Vec3, usize)> = Vec::new();
    let mut firsts = Vec::new();
    for (number, part) in &parts {
        firsts.push(all.len());
        all.extend(part.mesh.points.iter().map(|p| (*p, *number)));
    }
    // Points of different parts in the same place are one
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*a].0.x.total_cmp(&all[*b].0.x));
    let mut same: Vec<usize> = (0..all.len()).collect();
    for (k, &one) in order.iter().enumerate() {
        if same[one] != one {
            continue;
        }
        for &other in order[k + 1..].iter().take_while(|other| all[**other].0.x - all[one].0.x < SAME) {
            if same[other] == other && all[one].1 != all[other].1 && (all[one].0 - all[other].0).length() < SAME {
                same[other] = one;
            }
        }
    }
    let mut sides: BTreeMap<[usize; 3], [usize; 3]> = BTreeMap::new();
    let mut kept: Vec<([usize; 3], u32)> = Vec::new();
    // Which part each open side comes from, and which parts closed one between them
    let mut owner: BTreeMap<[usize; 3], usize> = BTreeMap::new();
    let mut closed = BTreeSet::new();
    for ((number, part), first) in parts.iter().zip(firsts) {
        for (triangle, surface) in part.mesh.triangles.iter().zip(&part.mesh.surfaces) {
            let corners = triangle.map(|point| same[first + point as usize]);
            if *surface != air {
                kept.push((corners, *surface));
                continue;
            }
            let mut key = corners;
            key.sort_unstable();
            // The end of one tool and the beginning of the next one look at each other and go away
            if sides.remove(&key).is_some() {
                closed.extend(owner.remove(&key).map(|other| [other, *number]));
            } else {
                sides.insert(key, corners);
                owner.insert(key, *number);
            }
        }
    }
    // Every joint has to close as a whole. Else two ends lie on each other with different triangles, or the tools cross
    if joints.iter().any(|joint| !closed.contains(joint)) {
        return None;
    }
    let mut shared = BTreeSet::new();
    shared.extend((0..all.len()).filter(|point| same[*point] != *point).map(|point| same[point]));
    if sides.keys().any(|side| side.iter().all(|corner| shared.contains(corner))) {
        return None;
    }
    kept.extend(sides.into_values().map(|corners| (corners, air)));
    let mut mesh = Mesh::default();
    let mut numbers = BTreeMap::new();
    for (corners, surface) in kept {
        let triangle = corners.map(|corner| {
            *numbers.entry(corner).or_insert_with(|| {
                mesh.points.push(all[corner].0);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(triangle);
        mesh.surfaces.push(surface);
    }
    mesh.check().ok()?;
    Some(Body { mesh, solid: true })
}
