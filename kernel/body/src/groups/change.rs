// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Meshes with some of their triangles, and groups made of others.

use super::beside::Neighbours;
use super::{chosen, sound};
use crate::Mesh;
use crate::solid::part::picked;
use num::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

/// The mesh with these triangles only, in their old order, and with the points that they need. The part of a closed skin is
/// open where the rest was.
pub fn only(mesh: &Mesh, triangles: &[u32]) -> Result<Mesh> {
    sound(mesh)?;
    Ok(picked(mesh, &chosen(mesh, triangles)?))
}

/// The mesh without these triangles, and without the points that nothing needs any more.
pub fn without(mesh: &Mesh, triangles: &[u32]) -> Result<Mesh> {
    sound(mesh)?;
    let mut stays = vec![true; mesh.triangles.len()];
    chosen(mesh, triangles)?.iter().for_each(|&t| stays[t as usize] = false);
    let rest: Vec<u32> = (0..mesh.triangles.len() as u32).filter(|&t| stays[t as usize]).collect();
    Ok(picked(mesh, &rest))
}

/// Several groups as one. They need not touch each other, and a triangle that is in two of them is there once.
pub fn combined(groups: &[Vec<u32>]) -> Vec<u32> {
    let mut all = groups.concat();
    all.sort_unstable();
    all.dedup();
    all
}

/// The mesh with the number of the group in place of the surface of each triangle, so that a body has a face for each
/// group. Every triangle has to be in exactly one of them.
pub fn numbered(mesh: &Mesh, groups: &[Vec<u32>]) -> Result<Mesh> {
    sound(mesh)?;
    Ok(Mesh { surfaces: owners(mesh, groups)?, ..mesh.clone() })
}

/// The group of each triangle.
fn owners(mesh: &Mesh, groups: &[Vec<u32>]) -> Result<Vec<u32>> {
    let count = mesh.triangles.len();
    let mut owner = vec![u32::MAX; count];
    for (number, group) in (0..).zip(groups) {
        for &t in group {
            let place = owner.get_mut(t as usize);
            let place =
                place.ok_or_else(|| Error::argument(format!("groups: triangle {t} of a mesh that has {count}")))?;
            if *place != u32::MAX {
                return Err(Error::argument(format!("groups: triangle {t} is in two groups")));
            }
            *place = number;
        }
    }
    match owner.iter().position(|&group| group == u32::MAX) {
        Some(t) => Err(Error::argument(format!("groups: triangle {t} is in no group"))),
        None => Ok(owner),
    }
}

/// The area of each group, in mm².
pub fn areas(mesh: &Mesh, groups: &[Vec<u32>]) -> Result<Vec<f64>> {
    sound(mesh)?;
    let area = |t: &u32| {
        let corners = mesh.triangles.get(*t as usize);
        let corners = corners.ok_or_else(|| Error::argument(format!("groups: there is no triangle {t}")))?;
        let [a, b, c] = corners.map(|corner| mesh.points[corner as usize]);
        Ok((b - a).cross(c - a).length() / 2.0)
    };
    groups.iter().map(|group| group.iter().map(area).sum()).collect()
}

/// Groups without small ones: as long as one has an area below `smallest`, in mm², the smallest of all goes to the
/// neighbour with which it has the longest border. A small one without a neighbour stays. Every triangle has to be in
/// exactly one group before, and is so afterwards.
pub fn large_only(mesh: &Mesh, groups: &[Vec<u32>], smallest: f64) -> Result<Vec<Vec<u32>>> {
    if !(smallest >= 0.0 && smallest.is_finite()) {
        return Err(Error::argument(format!("groups: a smallest area of {smallest}")));
    }
    let beside = Neighbours::new(mesh)?;
    let owner = owners(mesh, groups)?;
    let mut area = areas(mesh, groups)?;
    let mut border: Vec<BTreeMap<u32, f64>> = vec![BTreeMap::new(); groups.len()];
    for (t, corners) in (0..).zip(&mesh.triangles) {
        let points = corners.map(|corner| mesh.points[corner as usize]);
        let own = owner[t as usize];
        for (side, other) in beside.of(t).filter(|(_, other)| owner[*other as usize] != own) {
            let length = (points[(side + 1) % 3] - points[side]).length();
            *border[own as usize].entry(owner[other as usize]).or_insert(0.0) += length;
        }
    }
    let mut members: Vec<Vec<u32>> = groups.to_vec();
    let key = |area: f64, group: u32| (area.to_bits(), group);
    let mut small: BTreeSet<(u64, u32)> =
        (0..).zip(&area).filter(|(_, area)| **area < smallest).map(|(group, &area)| key(area, group)).collect();
    while let Some((_, group)) = small.pop_first() {
        let own = std::mem::take(&mut border[group as usize]);
        // Of equally long borders the one with the lowest group
        let longest = own.iter().fold(None, |best: Option<(u32, f64)>, (&other, &length)| {
            if best.is_none_or(|(_, most)| length > most) { Some((other, length)) } else { best }
        });
        let Some((to, _)) = longest else { continue };
        small.remove(&key(area[to as usize], to));
        area[to as usize] += area[group as usize];
        let moved = std::mem::take(&mut members[group as usize]);
        members[to as usize].extend(moved);
        for (other, length) in own {
            border[other as usize].remove(&group);
            if other != to {
                *border[other as usize].entry(to).or_insert(0.0) += length;
                *border[to as usize].entry(other).or_insert(0.0) += length;
            }
        }
        if area[to as usize] < smallest {
            small.insert(key(area[to as usize], to));
        }
    }
    members.retain(|group| !group.is_empty());
    members.iter_mut().for_each(|group| group.sort_unstable());
    members.sort_unstable_by_key(|group| group[0]);
    Ok(members)
}
