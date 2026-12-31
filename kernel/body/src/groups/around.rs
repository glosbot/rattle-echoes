// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From one triangle to those around it, and the way around a group.

use super::beside::{Neighbours, normals};
use super::{Limit, chosen, sound};
use crate::Mesh;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// The group of `by_angle` that a triangle belongs to, found from there without a look at the others.
pub fn grow(mesh: &Mesh, seed: u32, angle: f64) -> Result<Vec<u32>> {
    let limit = Limit::new(angle)?;
    spread(mesh, seed, |normals, from, to| limit.holds(normals[from as usize], normals[to as usize]))
}

/// What hangs together around a triangle and turns away from it by less than an angle, in radians, above 0 and at most π.
/// Here every triangle is compared with the first one, so that it ends on a bend where `grow` goes on: a cap of a ball,
/// or the part of a skin that looks upwards.
pub fn grow_flat(mesh: &Mesh, seed: u32, angle: f64) -> Result<Vec<u32>> {
    let limit = Limit::new(angle)?;
    spread(mesh, seed, |normals, _, to| limit.holds(normals[seed as usize], normals[to as usize]))
}

fn spread(mesh: &Mesh, seed: u32, hold: impl Fn(&[Vec3], u32, u32) -> bool) -> Result<Vec<u32>> {
    let beside = Neighbours::new(mesh)?;
    if seed as usize >= mesh.triangles.len() {
        let count = mesh.triangles.len();
        return Err(Error::argument(format!("groups: triangle {seed} of a mesh that has {count}")));
    }
    let normals = normals(mesh, &beside);
    let mut taken = vec![false; mesh.triangles.len()];
    taken[seed as usize] = true;
    let mut found = vec![seed];
    let mut next = 0;
    while let Some(&from) = found.get(next) {
        next += 1;
        for (_, to) in beside.of(from) {
            if !taken[to as usize] && hold(&normals, from, to) {
                taken[to as usize] = true;
                found.push(to);
            }
        }
    }
    found.sort_unstable();
    Ok(found)
}

/// The closed ways around some triangles, as numbers of points: the group lies to the left of each way, seen from
/// outside. A group with a hole has two, a closed skin none. The first way begins at the side of the lowest triangle.
///
/// Neighbours that look to different sides, as in a mesh that needs repair, have a border between them.
pub fn borders(mesh: &Mesh, triangles: &[u32]) -> Result<Vec<Vec<u32>>> {
    sound(mesh)?;
    let own = chosen(mesh, triangles)?;
    let beside = Neighbours::new(mesh)?;
    let mut inside = vec![false; mesh.triangles.len()];
    own.iter().for_each(|&t| inside[t as usize] = true);
    let side = |t: u32, k: usize| {
        let corners = mesh.triangles[t as usize];
        (corners[k], corners[(k + 1) % 3])
    };
    // The triangle of the group behind a side and the side of it there, where the two look to the same side
    let behind = |t: u32, k: usize| {
        let (a, b) = side(t, k);
        let mut there = beside.of(t).filter(|&(own, other)| own == k && inside[other as usize]).map(|(_, other)| other);
        let (first, more) = (there.next(), there.next().is_some());
        let first = first.filter(|_| !more)?;
        (0..3).find(|&k| side(first, k) == (b, a)).map(|k| (first, k))
    };
    let mut open: BTreeSet<(u32, usize)> = BTreeSet::new();
    for &t in &own {
        open.extend((0..3).filter(|&k| behind(t, k).is_none()).map(|k| (t, k)));
    }
    let mut ways = Vec::new();
    while let Some(first) = open.pop_first() {
        let mut way = vec![side(first.0, first.1).0];
        let mut last = first;
        loop {
            // Around the point at its end, through the group, to the next side without a neighbour
            let mut next = (last.0, (last.1 + 1) % 3);
            while let Some((t, k)) = behind(next.0, next.1) {
                next = (t, (k + 1) % 3);
            }
            if next == first || !open.remove(&next) {
                break;
            }
            way.push(side(next.0, next.1).0);
            last = next;
        }
        ways.push(way);
    }
    Ok(ways)
}
