// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two round surfaces go over into each other smoothly, the first one found takes some patches of the other. Here
//! each patch at a border goes to the surface that it lies on best.

use super::find::{Fits, Region, fitted};
use super::parts::Parts;

/// Moves patches between neighbouring regions, and into them, and lays the surfaces anew.
pub fn settle(parts: &Parts, regions: &mut Vec<Region>, of: &mut [Option<u32>]) {
    for _ in 0..4 {
        let fits: Vec<Fits> = regions.iter().map(|region| Fits::new(parts, region.round, region.patches[0])).collect();
        let mut changed = false;
        // A whole region that lies on a larger one beside it is a piece of that
        for one in 0..regions.len() {
            let mut beside: Vec<u32> = regions[one]
                .patches
                .iter()
                .flat_map(|&p| &parts.beside[p as usize])
                .filter_map(|b| of[b.patch as usize])
                .collect();
            beside.sort_unstable();
            beside.dedup();
            let holds = |&&two: &&u32| {
                two as usize != one
                    && regions[two as usize].area > regions[one].area
                    && regions[one].patches.iter().all(|&p| fits[two as usize].takes(p, parts.near))
            };
            if let Some(&two) = beside.iter().find(holds) {
                let patches = std::mem::take(&mut regions[one].patches);
                patches.iter().for_each(|&p| of[p as usize] = Some(two));
                regions[two as usize].patches.extend(patches);
                regions[two as usize].area += std::mem::take(&mut regions[one].area);
                changed = true;
            }
        }
        for patch in 0..of.len() as u32 {
            let own = of[patch as usize];
            let mut best = own.map(|r| (fits[r as usize].far(patch)[0], r));
            for other in parts.beside[patch as usize].iter().filter_map(|b| of[b.patch as usize]) {
                if Some(other) == own || !fits[other as usize].takes(patch, parts.near) {
                    continue;
                }
                let [far, on_it] = fits[other as usize].far(patch);
                // A patch without a surface may belong to a flat face
                if own.is_none() && on_it > regions[other as usize].tight {
                    continue;
                }
                if best.is_none_or(|(least, _)| far < 0.5 * least && least > 1e-9 * parts.net.size) {
                    best = Some((far, other));
                }
            }
            if let Some((_, next)) = best.filter(|(_, next)| Some(*next) != own) {
                of[patch as usize] = Some(next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
        regions.iter_mut().for_each(|region| region.patches.clear());
        for (patch, of) in of.iter().enumerate() {
            if let Some(region) = of {
                regions[*region as usize].patches.push(patch as u32);
            }
        }
        renumber(regions, of, |region| !region.patches.is_empty());
        for region in regions.iter_mut() {
            region.area = region.patches.iter().map(|&p| parts.patches[p as usize].area).sum();
            if let Some(new) = fitted(parts, &region.round, &region.patches) {
                (region.round, region.tight) = new;
            }
        }
    }
}

/// Where a patch lies on both surfaces as well as their own ones do, only the numbers of the points have decided. It goes
/// to the surface with which it has the longer border, so that borders are straight.
pub fn straighten(parts: &Parts, regions: &mut [Region], of: &mut [Option<u32>]) {
    let fits: Vec<Fits> = regions.iter().map(|region| Fits::new(parts, region.round, region.patches[0])).collect();
    for _ in 0..8 {
        let mut changed = false;
        for patch in 0..of.len() as u32 {
            let Some(own) = of[patch as usize] else { continue };
            let border = |region: u32| {
                let beside = parts.beside[patch as usize].iter().filter(|b| of[b.patch as usize] == Some(region));
                beside.map(|b| b.long).sum::<f64>()
            };
            let to = |r: u32| {
                let least = 2.0 * regions[r as usize].tight.min(parts.near);
                fits[r as usize].takes(patch, parts.near) && fits[r as usize].far(patch)[0] <= least
            };
            let others = parts.beside[patch as usize].iter().filter_map(|b| of[b.patch as usize]).filter(|&r| r != own);
            let best = others.map(|r| (border(r), r)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((long, other)) = best
                && long > 1.01 * border(own)
                && to(own)
                && to(other)
            {
                of[patch as usize] = Some(other);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    regions.iter_mut().for_each(|region| region.patches.clear());
    for (patch, of) in of.iter().enumerate() {
        if let Some(region) = of {
            regions[*region as usize].patches.push(patch as u32);
        }
    }
}

/// Leaves out regions, and gives the others new numbers.
pub fn renumber(regions: &mut Vec<Region>, of: &mut [Option<u32>], mut stays: impl FnMut(&Region) -> bool) {
    let mut number = 0;
    let mut numbers: Vec<Option<u32>> = Vec::new();
    regions.retain(|region| {
        let stays = stays(region);
        numbers.push(stays.then_some(number));
        number += u32::from(stays);
        stays
    });
    of.iter_mut().for_each(|of| *of = of.and_then(|r| numbers[r as usize]));
}
