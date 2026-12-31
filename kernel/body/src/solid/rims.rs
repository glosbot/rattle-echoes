// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges of faces that cross at a small angle.
//!
//! Facets lie up to 0.002 mm beside their surfaces. Where two faces cross at an angle of 0.05, as at the rim of a thin
//! lens, their facets cross 0.04 mm beside the exact edge, and the body is as much too small. The surfaces tell where the
//! edge is, so its points go there. A small rim also gets more points where its chords lie as far beside it: facets are
//! only as short as their surfaces ask for.

use super::beneath::sides_of;
use crate::Mesh;
use crate::measure::{Ground, settle};
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Up to this sine of the angle between two faces their edge is looked at. At a larger one its points lie within 0.01 mm.
const SMALL: f64 = 0.2;

/// So often the sides of a rim are halved at most.
const HALVED: usize = 6;

/// Twice the area of a triangle, along its normal.
fn across(points: &[Vec3], t: &[u32; 3]) -> Vec3 {
    let [a, b, c] = t.map(|corner| points[corner as usize]);
    (b - a).cross(c - a)
}

/// Brings such edges onto both surfaces.
pub fn onto_edges(surfaces: &[Surface], mesh: &mut Mesh) {
    move_points(surfaces, mesh);
    for _ in 0..HALVED {
        if !halved(surfaces, mesh) {
            break;
        }
    }
}

/// Divides the sides whose middle lies too far beside the edge, each triangle once at most. Whether there was one.
fn halved(surfaces: &[Surface], mesh: &mut Mesh) -> bool {
    let sides = sides_of(mesh);
    let mut grounds: BTreeMap<u32, Ground> = BTreeMap::new();
    let mut used: BTreeSet<u32> = BTreeSet::new();
    let mut new: Vec<([u32; 3], u32)> = Vec::new();
    for same in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2) {
        let both = [same[0].2, same[1].2];
        let pair = both.map(|t| mesh.surfaces[t as usize]);
        if pair[0] == pair[1] || both.iter().any(|t| used.contains(t)) {
            continue;
        }
        let [n, m] = both.map(|t| across(&mesh.points, &mesh.triangles[t as usize]));
        let ends = [same[0].0, same[0].1].map(|end| mesh.points[end as usize]);
        let long = (ends[1] - ends[0]).length();
        if long <= 2.0 * geom::DISTANCE || n.cross(m).length() > SMALL * n.length() * m.length() {
            continue;
        }
        for number in pair {
            if let Some(surface) = surfaces.get(number as usize) {
                grounds.entry(number).or_insert_with(|| Ground::new(surface));
            }
        }
        let (Some(one), Some(two)) = (grounds.get(&pair[0]), grounds.get(&pair[1])) else { continue };
        let middle = (ends[0] + ends[1]) / 2.0;
        let Some(settled) = settle(&[one, two], middle, long / 4.0) else { continue };
        let off = (settled.point - middle).length();
        if off <= geom::DISTANCE || off > long / 2.0 {
            continue;
        }
        let place = mesh.points.len() as u32;
        mesh.points.push(settled.point);
        let halves = both.map(|t| {
            let t = mesh.triangles[t as usize];
            let k = (0..3).find(|&k| t[k] != same[0].0 && t[k] != same[0].1).unwrap_or(0);
            let [tip, a, b] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
            [[tip, a, place], [tip, place, b]]
        });
        let is_right = |(halves, whole): (&[[u32; 3]; 2], Vec3)| {
            halves.iter().all(|half| {
                let own = across(&mesh.points, half);
                own.dot(whole) > 0.5 * own.length() * whole.length()
            })
        };
        if !halves.iter().zip([n, m]).all(is_right) {
            mesh.points.pop();
            continue;
        }
        for ((t, halves), surface) in both.into_iter().zip(halves).zip(pair) {
            used.insert(t);
            mesh.triangles[t as usize] = halves[0];
            new.push((halves[1], surface));
        }
    }
    for (t, surface) in &new {
        mesh.triangles.push(*t);
        mesh.surfaces.push(*surface);
    }
    !new.is_empty()
}

/// Moves the points of such edges onto both surfaces, where no triangle turns over by it.
fn move_points(surfaces: &[Surface], mesh: &mut Mesh) {
    let sides = sides_of(mesh);
    // The two surfaces at each point, none where there are more
    let mut found: BTreeMap<u32, Option<[u32; 2]>> = BTreeMap::new();
    for same in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2) {
        let [one, two] = [same[0].2 as usize, same[1].2 as usize];
        let pair = [mesh.surfaces[one].min(mesh.surfaces[two]), mesh.surfaces[one].max(mesh.surfaces[two])];
        if pair[0] == pair[1] {
            continue;
        }
        let (n, m) = (across(&mesh.points, &mesh.triangles[one]), across(&mesh.points, &mesh.triangles[two]));
        let small = n.cross(m).length() <= SMALL * n.length() * m.length();
        for end in [same[0].0, same[0].1] {
            let known = found.entry(end).or_insert(Some(pair));
            if !small || *known != Some(pair) {
                *known = None;
            }
        }
    }
    let mut grounds: BTreeMap<u32, Ground> = BTreeMap::new();
    let mut places: BTreeMap<u32, Vec3> = BTreeMap::new();
    for (corner, pair) in found.into_iter().filter_map(|(corner, pair)| Some((corner, pair?))) {
        for number in pair {
            if let Some(surface) = surfaces.get(number as usize) {
                grounds.entry(number).or_insert_with(|| Ground::new(surface));
            }
        }
        let (Some(one), Some(two)) = (grounds.get(&pair[0]), grounds.get(&pair[1])) else { continue };
        let from = mesh.points[corner as usize];
        // Nearer than the facets are exact there is nothing to gain
        if let Some(settled) = settle(&[one, two], from, 0.0)
            && (settled.point - from).length() > geom::DISTANCE
        {
            places.insert(corner, settled.point);
        }
    }
    if places.is_empty() {
        return;
    }
    let near: Vec<[u32; 3]> =
        mesh.triangles.iter().filter(|t| t.iter().any(|corner| places.contains_key(corner))).copied().collect();
    let old = mesh.points.clone();
    // A point that stays can hold its neighbours back, each round at least one
    while !places.is_empty() {
        places.iter().for_each(|(&corner, &place)| mesh.points[corner as usize] = place);
        let turned = near.iter().filter(|t| {
            let (before, after) = (across(&old, t), across(&mesh.points, t));
            after.dot(before) <= 0.5 * after.length() * before.length()
        });
        let back: Vec<u32> = turned.flatten().copied().filter(|corner| places.contains_key(corner)).collect();
        if back.is_empty() {
            return;
        }
        for corner in back {
            places.remove(&corner);
            mesh.points[corner as usize] = old[corner as usize];
        }
    }
}
