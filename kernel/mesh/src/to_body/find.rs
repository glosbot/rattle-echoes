// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds the round surfaces of a mesh: from a guess at one patch it goes on to all patches around that fit.

use super::guess::{bent_rings, guesses, walls};
use super::parts::Parts;
use super::round::{Kind, Round};
use super::settle::{renumber, settle, straighten};
use num::Vec3;

/// Patches on one round surface.
#[derive(Clone, Debug)]
pub struct Region {
    pub round: Round,
    /// The material is on the outer side, as at the wall of a hole.
    pub hollow: bool,
    pub patches: Vec<u32>,
    /// In mm².
    pub area: f64,
    /// So near lie its own points.
    pub tight: f64,
}

/// So many patches are taken in each round before the surface is laid anew, and so many times the usual distance they may
/// have from it.
const ROUNDS: [(usize, f64); 4] = [(6, 8.0), (24, 4.0), (120, 2.0), (usize::MAX, 1.0)];

/// A guess that so many patches fit is also tried without steps.
const ENOUGH: usize = 24;

/// A straight part of an outline is so many times longer than the steps of a bent one.
pub const STRAIGHT: f64 = 4.0;

/// All round surfaces, and for each patch the number of its region.
pub fn regions(parts: &Parts) -> (Vec<Region>, Vec<Option<u32>>) {
    let count = parts.patches.len();
    let mut of: Vec<Option<u32>> = vec![None; count];
    let mut regions: Vec<Region> = Vec::new();
    let mut tried = vec![false; count];
    let mut order: Vec<u32> = (0..count as u32).collect();
    order.sort_by(|&a, &b| parts.patches[b as usize].area.total_cmp(&parts.patches[a as usize].area).then(a.cmp(&b)));
    for seed in order {
        if of[seed as usize].is_some() || tried[seed as usize] {
            continue;
        }
        let free = |p: u32| of[p as usize].is_none();
        let Some(region) = best(parts, seed, &free) else {
            // What does not fit around this patch will hardly do around the next one
            tried[seed as usize] = true;
            if parts.gentle(seed).count() > 4 {
                parts.gentle(seed).for_each(|p| tried[p as usize] = true);
            }
            continue;
        };
        region.patches.iter().for_each(|&p| of[p as usize] = Some(regions.len() as u32));
        regions.push(region);
    }
    settle(parts, &mut regions, &mut of);
    straighten(parts, &mut regions, &mut of);
    // One that has given all of it away is gone
    renumber(&mut regions, &mut of, |region| !region.patches.is_empty());
    drop_rows(parts, &mut regions, &mut of);
    (regions, of)
}

/// The surface through this patch that covers most; a simpler one when it covers nearly as much.
fn best(parts: &Parts, seed: u32, free: &impl Fn(u32) -> bool) -> Option<Region> {
    let mut best: Option<Region> = None;
    let take = |round: Round, best: &mut Option<Region>| {
        if best
            .as_ref()
            .is_some_and(|b| b.round.kind == round.kind && b.patches.len() > 60 && b.patches.contains(&seed))
        {
            return;
        }
        if let Some(region) = grown(parts, seed, round, free)
            && best.as_ref().is_none_or(|old| region.area > 1.01 * old.area)
        {
            *best = Some(region);
        }
    };
    for round in guesses(parts, seed, free) {
        take(round, &mut best);
    }
    if best.as_ref().is_none_or(|b| b.patches.len() < 12) {
        for round in walls(parts, seed, free).into_iter().chain(bent_rings(parts, seed, free)) {
            take(round, &mut best);
        }
    }
    best
}

/// How a patch fits to a surface.
pub struct Fits<'a> {
    parts: &'a Parts,
    round: Round,
    hollow: bool,
    /// Corners that a cut has left on the flat sides may lie this far inside.
    deep: f64,
}

impl Fits<'_> {
    pub fn new(parts: &Parts, round: Round, seed: u32) -> Fits<'_> {
        let (_, out) = round.beside(parts.middle(seed));
        let mut deep: f64 = 0.0;
        for &t in &parts.patches[seed as usize].triangles {
            let [a, b, c] = parts.net.corners(t);
            let middles = [(a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0, (a + b + c) / 3.0];
            deep = middles.iter().fold(deep, |deep, p| deep.max(round.beside(*p).0.abs()));
        }
        Fits { parts, round, hollow: out.dot(parts.normal(seed)) < 0.0, deep: 1.1 * deep }
    }

    /// How far the corners of a patch lie from it: the farthest one, and the farthest of those that lie on it.
    pub fn far(&self, patch: u32) -> [f64; 2] {
        let all = || self.parts.places(patch).map(|p| self.round.beside(p).0.abs());
        [all().fold(0.0, f64::max), all().filter(|far| *far <= self.parts.near).fold(0.0, f64::max)]
    }

    /// Whether a patch can be a piece of it.
    pub fn takes(&self, patch: u32, near: f64) -> bool {
        let normal = self.parts.normal(patch);
        let small = self.parts.is_sliver(patch);
        // Half of the angle to the next side, and a little more
        let least = (0.6 * self.parts.bend).cos();
        // Corners that a cut has left lie on sides that are parallel to the axis; the next row of a free skin is not
        let lean = normal.dot(self.round.axis).abs();
        let slanted = self.round.kind == Kind::Cylinder && !small && lean > slack(self.parts, patch).min(0.01);
        let deep = if slanted { near } else { self.deep.max(near) };
        self.parts.places(patch).all(|p| {
            let (beside, out) = self.round.beside(p);
            let facing = out.dot(normal) * if self.hollow { -1.0 } else { 1.0 };
            let above = if self.round.kind == Kind::Ring { self.deep.max(near) } else { near };
            beside <= above && beside >= -deep && (small || facing >= least || self.round.local(p).1 <= near)
        })
    }
}

/// The angle by which the normal of a patch may be wrong, because its corners are.
fn slack(parts: &Parts, patch: u32) -> f64 {
    1e-6 + 4.0 * parts.near / parts.patches[patch as usize].area.sqrt().max(parts.near)
}

/// The region that a guess leads to, when there is enough of it to be sure.
fn grown(parts: &Parts, seed: u32, guess: Round, free: &impl Fn(u32) -> bool) -> Option<Region> {
    let slow = grown_from(parts, seed, guess, Vec::new(), &ROUNDS, free);
    // A few small sides of a large circle say less than a good guess
    let first = reached(parts, &Fits::new(parts, guess, seed), seed, usize::MAX, parts.near, free);
    if first.len() < ENOUGH || slow.as_ref().is_some_and(|slow| slow.patches.len() >= first.len()) {
        return slow;
    }
    let fast = grown_from(parts, seed, guess, first, &[], free);
    let area = |region: &Option<Region>| region.as_ref().map_or(0.0, |region| region.area);
    if area(&fast) > area(&slow) { fast } else { slow }
}

fn grown_from(
    parts: &Parts,
    seed: u32,
    guess: Round,
    mut patches: Vec<u32>,
    rounds: &[(usize, f64)],
    free: &impl Fn(u32) -> bool,
) -> Option<Region> {
    let mut round = guess;
    for &(most, times) in rounds {
        let near = parts.near * times;
        patches = reached(parts, &Fits::new(parts, round, seed), seed, most, near, free);
        if patches.len() < 3 {
            return None;
        }
        round = round.near(&on(parts, &round, &patches, near))?;
    }
    // The surface changes with the patches, and the patches with the surface
    for _ in 0..6 {
        let next = reached(parts, &Fits::new(parts, round, seed), seed, usize::MAX, parts.near, free);
        let same = next.len() == patches.len();
        patches = next;
        if patches.len() < 3 {
            return None;
        }
        if same {
            break;
        }
        round = round.near(&on(parts, &round, &patches, parts.near))?;
    }
    // Patches of a neighbour into which the surface goes over smoothly are near it, too, but not as near as its own
    let mut tight = parts.near;
    for _ in 0..4 {
        (round, tight) = fitted(parts, &round, &patches)?;
        let next = reached(parts, &Fits::new(parts, round, seed), seed, usize::MAX, tight, free);
        if next.len() < 3 {
            break;
        }
        patches = next;
    }
    let points = on(parts, &round, &patches, parts.near);
    if !is_sure(parts, &round, &patches, &points) {
        return None;
    }
    patches.sort_unstable();
    let area = patches.iter().map(|&p| parts.patches[p as usize].area).sum();
    Some(Region { round, hollow: Fits::new(parts, round, seed).hollow, patches, area, tight })
}

/// The surface anew from those corners that lie on it best, and how near these are: points that belong to a neighbour do not
/// count.
pub fn fitted(parts: &Parts, round: &Round, patches: &[u32]) -> Option<(Round, f64)> {
    let points = on(parts, round, patches, parts.near);
    let mut far: Vec<f64> = points.iter().map(|p| round.beside(*p).0.abs()).collect();
    far.sort_by(f64::total_cmp);
    let tight = (6.0 * far.get(far.len() / 2)?).max(0.01 * parts.near).min(parts.near);
    Some((round.near(&on(parts, round, patches, tight))?, tight))
}

/// The patches that hang together with the first one and fit.
fn reached(parts: &Parts, fits: &Fits, seed: u32, most: usize, near: f64, free: &impl Fn(u32) -> bool) -> Vec<u32> {
    if !fits.takes(seed, near) {
        return Vec::new();
    }
    let mut seen = std::collections::HashSet::from([seed]);
    let (mut all, mut next) = (vec![seed], 0);
    while next < all.len() && all.len() < most {
        for other in parts.gentle(all[next]) {
            if free(other) && seen.insert(other) && fits.takes(other, near) {
                all.push(other);
            }
        }
        next += 1;
    }
    all
}

/// The corners of these patches that lie on the surface, each once.
fn on(parts: &Parts, round: &Round, patches: &[u32], near: f64) -> Vec<Vec3> {
    let mut corners: Vec<u32> = patches.iter().flat_map(|&p| parts.corners[p as usize].iter().copied()).collect();
    corners.sort_unstable();
    corners.dedup();
    corners.into_iter().map(|c| parts.point(c)).filter(|p| round.beside(*p).0.abs() <= near).collect()
}

/// Whether the points could not as well lie on many other surfaces of the kind: a cylinder goes through any three lines, a
/// ring through any three circles.
fn is_sure(parts: &Parts, round: &Round, patches: &[u32], points: &[Vec3]) -> bool {
    // Cuts leave corners on flat sides, but most sides still have some that lie on the surface
    let holds = |&&p: &&u32| parts.places(p).filter(|q| round.beside(*q).0.abs() <= parts.near).count() >= 2;
    if patches.iter().filter(holds).count() * 2 < patches.len() {
        return false;
    }
    // A piece that bends no more than its points scatter could be flat
    let flat = parts.patches[patches[0] as usize].flat;
    if points.iter().map(|p| flat.above(*p).abs()).fold(0.0, f64::max) < 10.0 * parts.near {
        return false;
    }
    let x = super::round::any_across(round.axis);
    let y = round.axis.cross(x);
    let turns = || points.iter().map(|p| (*p - round.at).dot(y).atan2((*p - round.at).dot(x))).collect();
    // A few flat sides have to be the sides of a prism or a pyramid: many skins have three that a cylinder passes nearly
    let even = |most: usize| {
        let lean = |p: u32| parts.normal(p).dot(round.axis);
        let first = if round.kind == Kind::Cylinder { 0.0 } else { lean(patches[0]) };
        patches.len() >= most
            || patches.iter().all(|&p| parts.is_sliver(p) || (lean(p) - first).abs() <= slack(parts, p).min(0.01))
    };
    match round.kind {
        Kind::Cylinder => patches.len() >= 3 && points.len() >= 8 && settled(turns()) && even(16),
        Kind::Cone => {
            patches.len() >= 4
                && points.len() >= 6
                && steps(turns()) >= 5
                && even(16)
                && goes_round(turns(), 1.2 * parts.bend)
        }
        Kind::Ball => patches.len() >= 4 && points.len() >= 8 && !in_two_planes(parts, patches, points),
        Kind::Ring => {
            let tube = points.iter().map(|p| round.local(*p)).map(|(_, far, height)| height.atan2(far - round.radius));
            patches.len() >= 6 && points.len() >= 12 && steps(turns()) >= 3 && settled(tube.collect())
        }
    }
}

/// Whether all points lie in two planes that are parallel to a flat neighbour: a ball goes through the two circles at the
/// ends of every cylinder and cone.
fn in_two_planes(parts: &Parts, patches: &[u32], points: &[Vec3]) -> bool {
    let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / points.len() as f64;
    let mut cloud = [[0.0; 3]; 3];
    points.iter().for_each(|p| super::small::add_square(&mut cloud, *p - middle, 1.0));
    let own = super::small::axes(cloud).map(|(_, way)| way);
    let beside = patches.iter().flat_map(|&p| &parts.beside[p as usize]);
    let mut ways: Vec<Vec3> =
        beside.filter(|b| parts.corners[b.patch as usize].len() > 4).map(|b| parts.normal(b.patch)).collect();
    ways.truncate(50);
    ways.extend(own);
    ways.iter().any(|way| {
        let heights = || points.iter().map(|p| p.dot(*way));
        let (low, high) = (heights().fold(f64::MAX, f64::min), heights().fold(f64::MIN, f64::max));
        heights().all(|h| (h - low).min(high - h) <= 4.0 * parts.near)
    })
}

/// Whether so many places along a circle can only come from a circle: five of them, or four at equal steps. Four that lie
/// evenly to both sides of a middle are always on a circle, as the ends of a wall between two roundings.
fn settled(mut all: Vec<f64>) -> bool {
    let count = steps(all.clone());
    all.sort_by(f64::total_cmp);
    let mut ways: Vec<f64> = all.windows(2).map(|pair| pair[1] - pair[0]).filter(|way| *way > 2e-3).collect();
    ways.sort_by(f64::total_cmp);
    count >= 5 || count == 4 && ways[2] < 1.05 * ways[0]
}

/// Whether angles follow each other with small steps, but for one gap where the surface is open: around the tip of a flat
/// roof there may be only six sides.
fn goes_round(mut all: Vec<f64>, most: f64) -> bool {
    all.sort_by(f64::total_cmp);
    let last = all[0] + std::f64::consts::TAU;
    all.push(last);
    all.windows(2).filter(|pair| pair[1] - pair[0] > most).count() <= 1
}

/// How many different numbers there are.
fn steps(mut all: Vec<f64>) -> usize {
    all.sort_by(f64::total_cmp);
    1 + all.windows(2).filter(|pair| pair[1] - pair[0] > 2e-3).count()
}

/// Whether a region is one row of flat sides around an axis.
pub fn is_row(parts: &Parts, region: &Region) -> bool {
    let heights = on(parts, &region.round, &region.patches, parts.near);
    let heights = heights.iter().map(|p| region.round.local(*p).2 / parts.net.size).collect();
    matches!(region.round.kind, Kind::Cone | Kind::Cylinder) && steps(heights) <= 2
}

/// Every row of flat sides around an axis is a piece of a cone. Where four and more of them follow each other with small
/// bends in between, it is no row of cones but one turned surface of a free shape: such regions go. One that is much longer
/// than the others stays: the straight part of the outline.
fn drop_rows(parts: &Parts, regions: &mut Vec<Region>, of: &mut [Option<u32>]) {
    let row: Vec<bool> = regions.iter().map(|region| is_row(parts, region)).collect();
    let same = |a: &Round, b: &Round| {
        let d = b.at - a.at;
        a.axis.cross(b.axis).length() < 1e-3 && (d - a.axis * d.dot(a.axis)).length() < 1e-3 * parts.net.size
    };
    let mut groups = crate::unclean::Groups::new(regions.len());
    for (i, region) in regions.iter().enumerate().filter(|(i, _)| row[*i]) {
        for beside in region.patches.iter().flat_map(|&p| &parts.beside[p as usize]) {
            if let Some(j) = of[beside.patch as usize]
                && row[j as usize]
                && beside.angle < parts.bend / 2.0
                && same(&region.round, &regions[j as usize].round)
            {
                groups.join(i as u32, j);
            }
        }
    }
    let tops: Vec<u32> = (0..regions.len() as u32).map(|i| groups.of(i)).collect();
    let long = |region: &Region| {
        let points = on(parts, &region.round, &region.patches, parts.near);
        let line = points.iter().map(|p| region.round.local(*p)).map(|(_, far, height)| (height, far));
        let ends = line.fold(None, |ends: Option<[(f64, f64); 2]>, at| {
            let [low, high] = ends.unwrap_or([at; 2]);
            Some([if at.0 < low.0 { at } else { low }, if at.0 > high.0 { at } else { high }])
        });
        ends.map_or(0.0, |[low, high]| (high.0 - low.0).hypot(high.1 - low.1))
    };
    let long: Vec<f64> = regions.iter().map(long).collect();
    let stays = tops.iter().zip(&long).map(|(top, own)| {
        let mut all: Vec<f64> = tops.iter().zip(&long).filter(|(t, _)| *t == top).map(|(_, long)| *long).collect();
        all.sort_by(f64::total_cmp);
        all.len() < 4 || *own > STRAIGHT * all[all.len() / 2]
    });
    let stays: Vec<bool> = stays.collect();
    let mut stays = stays.into_iter();
    renumber(regions, of, |_| stays.next().unwrap_or(true));
}
