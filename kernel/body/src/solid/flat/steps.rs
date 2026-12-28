// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the wall back where a skin ends a little above the one that goes on.
//!
//! Facets cannot show a wall that is lower than they lie beside their surfaces, so the border runs along the edge of the
//! upper skin like any other. Here it is opened again: its points become two, one at the edge and one at the foot of the
//! wall, both at their exact places.

use super::piece::Mark;
use super::skins::{Skins, Spot};
use super::{APART, DISTANCE};
use crate::Mesh;
use crate::solid::shape::NONE;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// A triangle beside a point: the two other corners in their order, and its number.
type Side = (u32, u32, usize);

/// How a point of the border becomes two.
struct Split {
    /// The triangles that belong to the upper point.
    upper: BTreeSet<usize>,
    /// The two places, above and below.
    places: [Vec3; 2],
    /// Where the wall ends at another face: the far point of the edge beside it, whether that edge comes from there, and
    /// the surface of that face.
    end: Option<(u32, bool, u32)>,
}

/// The mesh with its walls. `spot` tells what lies at a point; `marks` and `copied` grow with the triangles and points.
pub fn opened<'a>(
    skins: &Skins,
    mut mesh: Mesh,
    mut marks: Vec<Mark>,
    spot: impl Fn(u32) -> Option<&'a Spot>,
) -> Option<(Mesh, Vec<Mark>, Vec<u32>)> {
    let mut beside: BTreeMap<u32, Vec<Side>> = BTreeMap::new();
    let is_step = |point: u32| spot(point).is_some_and(|spot| !spot.ending.is_empty() && !spot.flush);
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            if is_step(corners[k]) {
                beside.entry(corners[k]).or_default().push((corners[(k + 1) % 3], corners[(k + 2) % 3], t));
            }
        }
    }
    // Between which triangles a wall has to stand, by the way of the edge in the upper one
    let mut walls: Vec<([u32; 2], u32)> = Vec::new();
    let mut splits: BTreeMap<u32, Split> = BTreeMap::new();
    let mut back: Vec<(u32, Vec3)> = Vec::new();
    for (&point, sides) in &beside {
        let own = spot(point)?;
        let fan = in_order(sides)?;
        let count = fan.len();
        // The rim that the edge to a neighbour runs along, if a skin ends there above the one that stays
        let rim = |i: usize| {
            let surfaces = [fan[(i + count - 1) % count].2, fan[i].2].map(|t| mesh.surfaces[t]);
            let other = spot(fan[i].0)?;
            if own.ending.contains(&surfaces[0]) == own.ending.contains(&surfaces[1]) || other.ending.is_empty() {
                return None;
            }
            let middle = (mesh.points[point as usize] + mesh.points[fan[i].0 as usize]) * 0.5;
            let is_on = |rim: &u32| skins.off(*rim, middle).is_some_and(|(off, _)| off.abs() <= DISTANCE);
            // Where a face lies in the rim already, it is the wall
            let is_missing = |rim: &u32| !surfaces.contains(rim) && other.rims.contains(rim) && is_on(rim);
            own.rims.iter().copied().find(is_missing)
        };
        let steps: Vec<(usize, u32)> = (0..count).filter_map(|i| Some((i, rim(i)?))).collect();
        let is_upper = |i: usize| own.ending.contains(&mesh.surfaces[fan[i % count].2]);
        for &(i, rim) in &steps {
            if is_upper(i) {
                walls.push(([point, fan[i].0], rim));
            } else if !is_step(fan[i].0) {
                // Nobody looks at that point: both skins are one there already
                walls.push(([fan[i].0, point], rim));
            }
        }
        let run = |from: usize, to: usize| (from..if to > from { to } else { to + count }).map(|i| i % count);
        let (lower, end): (Vec<usize>, _) = match steps[..] {
            [] => {
                // Its wall stands already, so it belongs to that and not to the foot
                let on: BTreeSet<u32> = fan.iter().map(|side| mesh.surfaces[side.2]).collect();
                back.push((point, skins.on(&on, mesh.points[point as usize])?));
                continue;
            }
            [(a, _), (b, _)] => (if is_upper(a) { run(b, a).collect() } else { run(a, b).collect() }, None),
            [(a, rim)] => {
                // The lower skin up to the face at which the wall ends: the one that goes on from the wall in the same
                // surface, if there is one
                let on = |i: usize| mesh.surfaces[fan[i % count].2];
                let goes_on = fan.iter().any(|side| mesh.surfaces[side.2] == rim);
                let is_end = |i: usize, from: usize| if goes_on { on(i) == rim } else { on(i) != on(from) };
                if is_upper(a) {
                    let first = (1..count).find(|back| is_end(a + count - 1 - back, a + count - 1))?;
                    let cut = (a + count - first) % count;
                    (run(cut, a).collect(), Some((fan[cut].0, false, on(cut + count - 1))))
                } else {
                    let length = (1..count).find(|step| is_end(a + step, a))?;
                    let cut = (a + length) % count;
                    (run(a, cut).collect(), Some((fan[cut].0, true, on(cut))))
                }
            }
            _ => return None,
        };
        if end.is_some_and(|(.., surface)| own.ending.contains(&surface)) {
            // Both skins cross there, and the wall runs out
            continue;
        }
        let rim = steps[0].1;
        let lower: BTreeSet<usize> = lower.into_iter().map(|i| fan[i].2).collect();
        let upper: BTreeSet<usize> = fan.iter().map(|side| side.2).filter(|t| !lower.contains(t)).collect();
        let place = |triangles: &BTreeSet<usize>, more: Option<u32>| {
            let on: BTreeSet<u32> = triangles.iter().map(|&t| mesh.surfaces[t]).chain(more).collect();
            let on: Vec<u32> = on.into_iter().filter(|surface| *surface != rim).chain([rim]).collect();
            if on.len() > 3 { None } else { skins.place(&on, mesh.points[point as usize], 10.0 * APART) }
        };
        let places = [place(&upper, None)?, place(&lower, end.map(|end| end.2))?];
        splits.insert(point, Split { upper, places, end });
    }
    back.into_iter().for_each(|(point, place)| mesh.points[point as usize] = place);
    let mut copied = Vec::new();
    let mut above: BTreeMap<u32, u32> = BTreeMap::new();
    for (&point, split) in &splits {
        let new = mesh.points.len() as u32;
        mesh.points.push(split.places[0]);
        mesh.points[point as usize] = split.places[1];
        copied.push(point);
        above.insert(point, new);
        for &t in &split.upper {
            let corner = mesh.triangles[t].iter_mut().find(|corner| **corner == point)?;
            *corner = new;
        }
    }
    let mut add = |corners: [u32; 3], surface: u32| {
        mesh.triangles.push(corners);
        mesh.surfaces.push(surface);
        marks.push(Mark { clear: true, from: NONE });
    };
    for (&point, split) in &splits {
        if let Some((far, comes, surface)) = split.end {
            add(if comes { [point, far, above[&point]] } else { [above[&point], far, point] }, surface);
        }
    }
    for ([u, v], rim) in walls {
        let [top_u, top_v] = [u, v].map(|point| above.get(&point).copied().unwrap_or(point));
        if top_v != v {
            add([u, v, top_v], rim);
        }
        if top_u != u {
            add([u, top_v, top_u], rim);
        }
    }
    Some((mesh, marks, copied))
}

/// The triangles around a point, each after the one with which it shares an edge.
fn in_order(sides: &[Side]) -> Option<Vec<Side>> {
    let after: BTreeMap<u32, Side> = sides.iter().map(|side| (side.0, *side)).collect();
    let mut fan = vec![*sides.first()?];
    while fan.len() < sides.len() {
        fan.push(*after.get(&fan.last()?.1)?);
    }
    (fan.last()?.1 == fan[0].0 && after.len() == sides.len()).then_some(fan)
}
