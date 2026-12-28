// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Some of the areas between curves, put together to larger ones.

use crate::Area;
use crate::enclosed::areas_in;
use crate::finder::Finder;
use crate::groups::Groups;
use geom::Segment;
use num::{Error, Result};

/// What some of the areas that curves enclose cover together. `areas` are places in the list that
/// [`enclosed`](crate::enclosed) gives for the same curves, in any order, also more than once.
///
/// - Areas that share a part of a border become one. Those that only meet in points stay apart. One that shares nothing
///   comes back as `enclosed` gives it.
/// - They come in the order of `areas`, each with the first of those that it covers.
/// - Their borders keep the rules of `enclosed`, and one more: a piece of one curve that lies on others counts for nothing
///   where another one goes on at both of its ends, or where two others cross that go on, one at either end. It does not
///   matter which comes first.
///
/// To [`join`](crate::join) the borders of these areas is not the same. Where curves nearly meet, as at a slot that ends
/// 0.000005 mm beside the wall of another, [`closed`](crate::closed) gives each area corners of its own, and the wall
/// comes back in two parts. Here only the corners that are left in the end are closed, so the wall stays as it was drawn.
///
/// Refused: a place that the list does not have.
pub fn together(curves: &[(u32, Segment)], areas: &[usize]) -> Result<Vec<(usize, Area)>> {
    let sides = vec![[0; 2]; curves.len()];
    areas_in(curves, &sides, &[], "the curves of a sketch", |finder| put_together(finder, areas))?
}

/// `None` when the net contradicts itself.
fn put_together(finder: &Finder, wanted: &[usize]) -> Option<Result<Vec<(usize, Area)>>> {
    let net = finder.net;
    let rings = net.rings()?;
    let nesting = finder.nesting(&rings)?;
    let mut all = finder.numbered(&rings, &nesting, |_| true)?;
    if let Some(wrong) = wanted.iter().find(|&&number| number >= all.len()) {
        let count = all.len();
        return Some(Err(Error::refused(format!("there is no area {wrong}: these curves enclose {count}"))));
    }

    // Of each ring, the area inside of which it runs: where that is first in `wanted`.
    let mut inside: Vec<Option<u32>> = vec![None; rings.len()];
    for (place, &number) in wanted.iter().enumerate().rev() {
        inside[all[number].0] = Some(place as u32);
    }
    for &(outside, around) in &nesting.parts {
        if let (Some(outside), Some(around)) = (outside, around) {
            inside[outside] = inside[around];
        }
    }
    // Of each step, the ring that it belongs to.
    let mut left = vec![0; 2 * net.pieces.len()];
    for (i, ring) in rings.iter().enumerate() {
        ring.steps.iter().for_each(|&step| left[step as usize] = i);
    }
    let mut is_strip = nesting.thin;
    nesting.inside.iter().for_each(|&ring| is_strip[ring] = true);
    all.iter().for_each(|&(ring, _)| is_strip[ring] = false);
    fill_strips(&left, &is_strip, &mut inside);

    let mut groups = Groups::new(wanted.len());
    let (mut pieces, mut inside_step) = (Vec::new(), Vec::new());
    for (piece, sides) in net.pieces.iter().zip(left.chunks_exact(2)) {
        match [inside[sides[0]], inside[sides[1]]] {
            [Some(one), Some(other)] => groups.join(one, other),
            [None, None] => {}
            sides => {
                pieces.push(*piece);
                inside_step.extend(sides);
            }
        }
    }
    let first_of: Vec<u32> = (0..wanted.len() as u32).map(|place| groups.of(place)).collect();
    // How many areas there are in each group.
    let mut count = vec![0; wanted.len()];
    let mut found: Vec<Option<Area>> = vec![None; wanted.len()];
    for (ring, area) in all.drain(..) {
        if let Some(place) = inside[ring] {
            let first = first_of[place as usize] as usize;
            count[first] += 1;
            found[first] = Some(area);
        }
    }

    // Those with several areas anew, from the pieces that are left.
    let net = net.with(pieces);
    let rings = net.rings()?;
    let group = |step: u32| inside_step[step as usize].map(|place| first_of[place as usize] as usize);
    if rings.iter().any(|ring| ring.steps.iter().any(|&step| group(step) != group(ring.steps[0]))) {
        return None;
    }
    let whole = Finder { net: &net, goes_on: true, ..*finder };
    let is_made = |step: u32| group(step).is_some_and(|first| count[first] > 1);
    let made = whole.numbered(&rings, &whole.nesting(&rings)?, |ring| is_made(ring.steps[0]))?;
    if made.len() != count.iter().filter(|&&count| count > 1).count() {
        return None;
    }
    for (ring, area) in made {
        found[group(rings[ring].steps[0])?] = Some(area);
    }
    let found = found.into_iter().enumerate();
    Some(Ok(found.filter_map(|(place, area)| Some((wanted[place], area?))).collect()))
}

/// A strip too thin to be an area does not part the areas along it: with two of them beside it, it belongs to both.
/// Strips side by side count as one. `left` has the ring of each step.
fn fill_strips(left: &[usize], is_strip: &[bool], inside: &mut [Option<u32>]) {
    let mut strips = Groups::new(inside.len());
    for sides in left.chunks_exact(2) {
        if is_strip[sides[0]] && is_strip[sides[1]] {
            strips.join(sides[0] as u32, sides[1] as u32);
        }
    }
    // One of the areas beside each strip, and whether there are others.
    let mut beside: Vec<Option<(u32, bool)>> = vec![None; inside.len()];
    for sides in left.chunks_exact(2) {
        for (strip, other) in [(sides[0], sides[1]), (sides[1], sides[0])] {
            if is_strip[strip]
                && !is_strip[other]
                && let Some(area) = inside[other]
            {
                let beside = &mut beside[strips.of(strip as u32) as usize];
                *beside = Some(beside.map_or((area, false), |(one, others)| (one, others || one != area)));
            }
        }
    }
    for (strip, inside) in inside.iter_mut().enumerate().filter(|&(strip, _)| is_strip[strip]) {
        if let Some((area, true)) = beside[strips.of(strip as u32) as usize] {
            *inside = Some(area);
        }
    }
}
