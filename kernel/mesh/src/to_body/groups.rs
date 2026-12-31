// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which patches of a mesh become one face, and on which surface it lies.

use super::find::{Fits, Region, STRAIGHT, is_row, regions};
use super::parts::Parts;
use super::planes::{Flat, Patch, patch, share};
use super::round::Round;
use super::settle::renumber;
use num::Vec3;

/// The surface of a face to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skin {
    Flat(Flat),
    /// The material is on the outer side when it is true.
    Round(Round, bool),
    /// None of the known kinds.
    Free,
}

impl Skin {
    /// How far a point lies above the surface as seen from outside of the body, and the normal there. A free one is
    /// everywhere.
    pub fn beside(&self, p: Vec3) -> Option<(f64, Vec3)> {
        match self {
            Skin::Flat(flat) => Some((flat.above(p), flat.normal)),
            Skin::Round(round, hollow) => {
                let (beside, out) = round.beside(p);
                Some(if *hollow { (-beside, -out) } else { (beside, out) })
            }
            Skin::Free => None,
        }
    }
}

/// Triangles that become one face.
#[derive(Clone, Debug)]
pub struct Group {
    pub skin: Skin,
    pub patches: Vec<u32>,
}

/// Fewer flat patches than this that bend gently into each other stay flat faces, as the sides of a low roof do.
const FEW: usize = 8;
/// A patch with so many corners is no facet of a bent skin, and neither is one so many times larger than those around it.
const CORNERS: usize = 7;
const LARGE: f64 = 25.0;

/// Every patch in one group; also the group of each patch.
pub fn groups(parts: &Parts, round: bool, free: bool) -> (Vec<Group>, Vec<u32>) {
    let count = parts.patches.len();
    let (mut regions, mut of) = if round { regions(parts) } else { (Vec::new(), vec![None; count]) };
    if free {
        drop_chance(parts, &mut regions, &mut of);
    }
    let mut groups: Vec<Group> = regions
        .into_iter()
        .map(|region| Group { skin: Skin::Round(region.round, region.hollow), patches: region.patches })
        .collect();
    slivers(parts, &mut groups, &mut of);
    let plates = plates(parts, &mut groups, &mut of);
    if free {
        bent(parts, &plates, &mut groups, &mut of);
    }
    for (flat, patches) in plates {
        if of[patches[0] as usize].is_none() {
            patches.iter().for_each(|&p| of[p as usize] = Some(groups.len() as u32));
            groups.push(Group { skin: Skin::Flat(flat), patches });
        }
    }
    let of = of.into_iter().map(|of| of.unwrap_or(0)).collect();
    (groups, of)
}

/// A few sides of a free skin can lie on a round surface by chance. When most sides beside them, into which they bend
/// gently, belong to nothing, they go to the free skin, too. So does a single row of sides around an axis, such as those that
/// meet in the top of an egg, when it is no longer than what is beside it, and sides that show too little of the surface.
fn drop_chance(parts: &Parts, regions: &mut Vec<Region>, of: &mut [Option<u32>]) {
    loop {
        let stays = |(number, region): (usize, &Region)| {
            let own = |p: u32| of[p as usize] == Some(number as u32);
            let around = || region.patches.iter().flat_map(|&p| parts.gentle(p)).filter(|&p| !own(p));
            let loose: Vec<u32> = around().filter(|&p| of[p as usize].is_none()).collect();
            let mean =
                |all: &[u32]| all.iter().map(|&p| parts.patches[p as usize].area).sum::<f64>() / all.len() as f64;
            let is_small = || is_row(parts, region) && mean(&region.patches) < STRAIGHT * mean(&loose);
            loose.len() < 3
                || 2 * loose.len() < around().count()
                || region.patches.len() >= FEW && !is_small() && !is_vague(parts, region)
        };
        let stays: Vec<bool> = regions.iter().enumerate().map(stays).collect();
        if stays.iter().all(|stays| *stays) {
            return;
        }
        let mut stays = stays.into_iter();
        renumber(regions, of, |_| stays.next().unwrap_or(true));
    }
}

/// Whether the sides turn so little, by about 15 degrees to each side, and lie so loosely on their round surface that many
/// others would fit as well.
fn is_vague(parts: &Parts, region: &Region) -> bool {
    let normals = region.patches.iter().map(|&p| parts.patches[p as usize].flat.normal);
    let mean = normals.fold(Vec3::ZERO, |sum, normal| sum + normal).length() / region.patches.len() as f64;
    mean > 0.99 && region.tight > 0.05 * parts.near
}

/// Triangles that are only a line have no plane of their own, and points that scatter can leave a single patch out: they
/// go to a neighbour on whose surface they lie.
fn slivers(parts: &Parts, groups: &mut [Group], of: &mut [Option<u32>]) {
    for patch in 0..parts.patches.len() as u32 {
        if of[patch as usize].is_some() || !parts.is_sliver(patch) {
            continue;
        }
        let holds = |&group: &u32| {
            let skin = groups[group as usize].skin;
            parts.places(patch).all(|p| skin.beside(p).is_some_and(|(beside, _)| beside.abs() <= 2.0 * parts.near))
        };
        let beside = parts.beside[patch as usize].iter().filter_map(|b| of[b.patch as usize]);
        if let Some(group) = nearest(parts, groups, patch, beside.filter(holds)) {
            of[patch as usize] = Some(group);
            groups[group as usize].patches.push(patch);
        }
    }
}

/// The group on whose surface the corners of a patch lie best.
fn nearest(parts: &Parts, groups: &[Group], patch: u32, among: impl Iterator<Item = u32>) -> Option<u32> {
    let far = |group: u32| {
        let skin = groups[group as usize].skin;
        parts.places(patch).filter_map(|p| skin.beside(p)).map(|(far, _)| far.abs()).fold(0.0, f64::max)
    };
    among
        .map(|group| (far(group), group))
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, group)| group)
}

/// The patches that are left, those within `near` of one plane together. A lone facet that a round surface beside it would
/// take, if its points were no more exact than that, goes there.
fn plates(parts: &Parts, groups: &mut [Group], of: &mut [Option<u32>]) -> Vec<(Flat, Vec<u32>)> {
    let area = |p: &u32| parts.patches[*p as usize].area;
    let mut order: Vec<u32> = (0..of.len() as u32).filter(|&p| of[p as usize].is_none()).collect();
    order.sort_by(|a, b| area(b).total_cmp(&area(a)).then(a.cmp(b)));
    let mut seen: Vec<bool> = of.iter().map(Option::is_some).collect();
    let mut plates: Vec<Patch> = Vec::new();
    let mut members: Vec<Vec<u32>> = Vec::new();
    for first in order {
        if std::mem::replace(&mut seen[first as usize], true) {
            continue;
        }
        let seed = parts.patches[first as usize].flat;
        let fits = |p: u32| {
            let looks = parts.is_sliver(p) || parts.normal(p).dot(seed.normal) > 0.0;
            looks && parts.places(p).all(|q| seed.above(q).abs() <= parts.near)
        };
        let (mut all, mut next) = (vec![first], 0);
        while next < all.len() {
            for beside in &parts.beside[all[next] as usize] {
                if !seen[beside.patch as usize] && fits(beside.patch) {
                    seen[beside.patch as usize] = true;
                    all.push(beside.patch);
                }
            }
            next += 1;
        }
        let triangles: Vec<u32> =
            all.iter().flat_map(|&p| parts.patches[p as usize].triangles.iter().copied()).collect();
        if triangles.len() <= 2 && all.iter().all(|&p| adopted(parts, groups, of, p)) {
            continue;
        }
        plates.push(patch(&parts.net, triangles, parts.near));
        members.push(all);
    }
    share(&parts.net, &mut plates, parts.near);
    plates.into_iter().map(|plate| plate.flat).zip(members).collect()
}

/// Gives a patch to a round neighbour on which it lies within `near`, if there is one.
fn adopted(parts: &Parts, groups: &mut [Group], of: &mut [Option<u32>], patch: u32) -> bool {
    let beside = parts.gentle(patch).filter_map(|p| of[p as usize]);
    let takes = |&group: &u32| {
        let Skin::Round(round, _) = groups[group as usize].skin else { return false };
        Fits::new(parts, round, groups[group as usize].patches[0]).takes(patch, parts.near)
    };
    let found = nearest(parts, groups, patch, beside.filter(takes));
    if let Some(group) = found {
        of[patch as usize] = Some(group);
        groups[group as usize].patches.push(patch);
    }
    found.is_some()
}

/// Patches that are left and bend gently into each other are one free surface.
fn bent(parts: &Parts, plates: &[(Flat, Vec<u32>)], groups: &mut Vec<Group>, of: &mut [Option<u32>]) {
    let area = |p: &u32| parts.patches[*p as usize].area;
    let mut facet = vec![false; of.len()];
    for (_, own) in plates {
        if of[own[0] as usize].is_some() {
            continue;
        }
        let mut corners: Vec<u32> = own.iter().flat_map(|&p| parts.corners[p as usize].iter().copied()).collect();
        corners.sort_unstable();
        corners.dedup();
        let around: Vec<u32> = own
            .iter()
            .flat_map(|&p| parts.gentle(p))
            .filter(|&p| of[p as usize].is_none() && !own.contains(&p))
            .collect();
        let mean = around.iter().map(area).sum::<f64>() / around.len().max(1) as f64;
        if corners.len() < CORNERS || own.iter().map(area).sum::<f64>() < LARGE * mean {
            own.iter().for_each(|&p| facet[p as usize] = true);
        }
    }
    let mut seen = vec![false; of.len()];
    let mut found = Vec::new();
    for first in 0..of.len() as u32 {
        if !facet[first as usize] || seen[first as usize] {
            continue;
        }
        seen[first as usize] = true;
        let (mut all, mut next) = (vec![first], 0);
        while next < all.len() {
            for other in parts.gentle(all[next]) {
                if facet[other as usize] && !std::mem::replace(&mut seen[other as usize], true) {
                    all.push(other);
                }
            }
            next += 1;
        }
        if all.len() >= FEW {
            found.push(all);
        }
    }
    for mut patches in found {
        patches.sort_unstable();
        patches.iter().for_each(|&p| of[p as usize] = Some(groups.len() as u32));
        groups.push(Group { skin: Skin::Free, patches });
    }
}

/// Neighbours that got the same surface become one group.
pub fn unite(parts: &Parts, groups: &mut Vec<Group>, of: &mut [u32]) {
    let mut joined = crate::unclean::Groups::new(groups.len());
    for (patch, beside) in parts.beside.iter().enumerate() {
        for other in beside {
            let (a, b) = (of[patch], of[other.patch as usize]);
            let (one, two) = (groups[a as usize].skin, groups[b as usize].skin);
            if a != b && matches!(one, Skin::Round(..)) && same(&one, &two, parts.near) {
                joined.join(a, b);
            }
        }
    }
    let mut numbers = std::collections::BTreeMap::new();
    let mut made: Vec<Group> = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        let number = *numbers.entry(joined.of(i as u32)).or_insert(made.len());
        if number == made.len() {
            made.push(group.clone());
        } else {
            made[number].patches.extend(&group.patches);
        }
        group.patches.iter().for_each(|&p| of[p as usize] = number as u32);
    }
    *groups = made;
}

fn same(a: &Skin, b: &Skin, near: f64) -> bool {
    let (Skin::Round(a, one), Skin::Round(b, two)) = (a, b) else { return false };
    let d = b.at - a.at;
    let along = d.dot(a.axis);
    let place = match a.kind {
        super::round::Kind::Cylinder => (d - a.axis * along).length(),
        super::round::Kind::Cone => return false,
        _ => d.length(),
    };
    let turned = if a.kind == super::round::Kind::Ball { 0.0 } else { a.axis.cross(b.axis).length() };
    let sizes = (a.radius - b.radius).abs().max((a.second - b.second).abs());
    a.kind == b.kind && one == two && place.max(sizes) <= near && turned * a.radius <= near
}
