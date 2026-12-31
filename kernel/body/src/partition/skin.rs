// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of a result without the lines that only the way there has left in them.
//!
//! In a flat face the triangles are made anew between its corners. Faces that several bodies of the result share are
//! made once, so all of them have the same triangles there. Round faces stay as they are.

use super::flat::fill;
use super::pool::{Pool, to_segment};
use crate::Mesh;
use crate::solid::bounds::Bounds;
use crate::solid::meet::Groups;
use crate::solid::part::{loose, separate};
use crate::solid::patch::Soup;
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// No body.
pub const NOBODY: u32 = u32::MAX;

/// A triangle of the result.
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub corners: [u32; 3],
    /// The bodies in front of it and behind it, `NOBODY` for none. A sheet has its own number on both sides.
    pub owners: [u32; 2],
    pub surface: u32,
}

/// A side of the tiles: its ends, and the tiles there with "runs from the first end to the second".
struct Side {
    ends: [u32; 2],
    tiles: Vec<(u32, bool)>,
}

fn sides(tiles: &[Tile]) -> Vec<Side> {
    let mut all: Vec<(u64, u32, bool)> = Vec::with_capacity(3 * tiles.len());
    for (i, tile) in tiles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tile.corners[k], tile.corners[(k + 1) % 3]);
            all.push((u64::from(a.min(b)) << 32 | u64::from(a.max(b)), i as u32, a < b));
        }
    }
    all.sort_unstable();
    let ends = |both: u64| [(both >> 32) as u32, both as u32];
    let same = all.chunk_by(|a, b| a.0 == b.0);
    same.map(|same| Side { ends: ends(same[0].0), tiles: same.iter().map(|s| (s.1, s.2)).collect() }).collect()
}

/// Tiles that have an owner on one side only look away from it, so that neighbours of one face run the same way.
fn turned(tile: Tile) -> Tile {
    let [front, back] = tile.owners;
    if front == back || back < front {
        return tile;
    }
    let [a, b, c] = tile.corners;
    Tile { corners: [a, c, b], owners: [back, front], ..tile }
}

/// Twice the area of a triangle.
pub fn area(t: &[Vec3; 3]) -> f64 {
    (t[1] - t[0]).cross(t[2] - t[0]).length()
}

/// The same faces with as few triangles in flat ones as their borders need.
pub fn simpler(pool: &mut Pool, surfaces: &[Surface], tiles: Vec<Tile>) -> Vec<Tile> {
    let is_flat = |tile: &Tile| matches!(surfaces.get(tile.surface as usize), Some(Surface::Plane { .. }));
    // Round faces stay as they are. Only their tiles that can have a side in common with a flat one are looked at
    let (mut on_flat, mut on_round) = (vec![false; pool.points.len()], vec![false; pool.points.len()]);
    for tile in &tiles {
        let on = if is_flat(tile) { &mut on_flat } else { &mut on_round };
        tile.corners.iter().for_each(|&point| on[point as usize] = true);
    }
    let (tiles, mut round): (Vec<Tile>, Vec<Tile>) = tiles
        .into_iter()
        .map(turned)
        .partition(|tile| is_flat(tile) || tile.corners.iter().filter(|&&point| on_flat[point as usize]).count() > 1);
    let mut pinned: BTreeSet<u32> =
        (0..on_flat.len() as u32).filter(|&point| on_flat[point as usize] && on_round[point as usize]).collect();
    // A face that cannot be made anew stays as it is, and its neighbours have to know that
    for _ in 0..8 {
        match attempt(pool, surfaces, &tiles, &pinned) {
            Ok(done) => {
                round.extend(done);
                return round;
            }
            Err(more) => pinned.extend(more),
        }
    }
    round.extend(tiles);
    round
}

/// A line between two faces: its points, and the ones that are kept.
struct Chain {
    /// For each face the number of its tiles that run along the line, and of those that run against it.
    patches: BTreeMap<u32, [u32; 2]>,
    kept: Vec<u32>,
}

fn attempt(
    pool: &mut Pool,
    surfaces: &[Surface],
    tiles: &[Tile],
    pinned: &BTreeSet<u32>,
) -> Result<Vec<Tile>, BTreeSet<u32>> {
    let is_flat = |t: u32| matches!(surfaces.get(tiles[t as usize].surface as usize), Some(Surface::Plane { .. }));
    let sides = sides(tiles);
    let mut patch = Groups::new(tiles.len());
    let mut edges: Vec<&Side> = Vec::new();
    for side in &sides {
        if let [(a, one), (b, other)] = side.tiles[..]
            && one != other
            && is_flat(a)
            && tiles[a as usize].surface == tiles[b as usize].surface
            && tiles[a as usize].owners == tiles[b as usize].owners
        {
            patch.join(a, b);
        } else {
            edges.push(side);
        }
    }
    // The points that have to stay: those of round faces, and where not exactly two edges meet
    let mut fixed: BTreeSet<u32> = pinned.clone();
    for (t, tile) in tiles.iter().enumerate() {
        if !is_flat(t as u32) {
            fixed.extend(tile.corners);
        }
    }
    let mut beside: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (i, side) in edges.iter().enumerate() {
        for end in side.ends {
            beside.entry(end).or_default().push(i as u32);
        }
    }
    fixed.extend(beside.iter().filter(|(_, edges)| edges.len() != 2).map(|(point, _)| *point));
    let mut chains = Vec::new();
    let mut seen = vec![false; edges.len()];
    let starts = |fixed_only: bool| {
        let fixed = &fixed;
        beside.iter().filter(move |(point, _)| !fixed_only || fixed.contains(point))
    };
    for (&start, own) in starts(true).chain(starts(false)) {
        for &first in own {
            if seen[first as usize] {
                continue;
            }
            seen[first as usize] = true;
            let side = edges[first as usize];
            let mut points = vec![start, side.ends[usize::from(side.ends[0] == start)]];
            let mut last = first;
            loop {
                let at = points[points.len() - 1];
                if at == start || fixed.contains(&at) {
                    break;
                }
                let next = beside[&at].iter().copied().find(|&i| i != last).unwrap_or(last);
                if seen[next as usize] {
                    break;
                }
                seen[next as usize] = true;
                last = next;
                let ends = edges[next as usize].ends;
                points.push(ends[usize::from(ends[0] == at)]);
            }
            let mut patches: BTreeMap<u32, [u32; 2]> = BTreeMap::new();
            let along = side.ends[0] == start;
            for &(t, forward) in &side.tiles {
                patches.entry(patch.of(t)).or_default()[usize::from(forward != along)] += 1;
            }
            chains.push(Chain { patches, kept: straightened(pool, points, &fixed) });
        }
    }
    let mut members: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for t in 0..tiles.len() as u32 {
        members.entry(patch.of(t)).or_default().push(t);
    }
    let mut around: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut stays: BTreeSet<u32> = fixed.clone();
    for (i, chain) in chains.iter().enumerate() {
        stays.extend(chain.kept.iter().copied());
        for &patch in chain.patches.keys() {
            around.entry(patch).or_default().push(i);
        }
    }
    let (mut done, mut failed) = (Vec::with_capacity(tiles.len()), BTreeSet::new());
    for (root, own) in members {
        let points: BTreeSet<u32> = own.iter().flat_map(|&t| tiles[t as usize].corners).collect();
        if points.iter().all(|point| stays.contains(point)) && points.iter().all(|point| beside.contains_key(point)) {
            // Its border is as before
            done.extend(own.iter().map(|&t| tiles[t as usize]));
            continue;
        }
        let (mut border, mut ties, mut on_border) = (Vec::new(), Vec::new(), BTreeSet::new());
        for &i in around.get(&root).into_iter().flatten() {
            let chain = &chains[i];
            let [along, against] = chain.patches[&root];
            for ends in chain.kept.windows(2) {
                let (a, b) = (ends[0], ends[1]);
                on_border.extend([a, b]);
                border.extend((0..along).map(|_| (a, b)));
                border.extend((0..against).map(|_| (b, a)));
                if along > 0 && against > 0 {
                    ties.push((a, b));
                }
            }
        }
        let in_ties: BTreeSet<u32> = ties.iter().flat_map(|&(a, b)| [a, b]).collect();
        let inner: Vec<u32> = points
            .iter()
            .copied()
            .filter(|point| in_ties.contains(point) || stays.contains(point) && !on_border.contains(point))
            .collect();
        let normal = own.iter().fold(Vec3::ZERO, |sum, &t| {
            let [a, b, c] = tiles[t as usize].corners.map(|i| pool.at(i));
            sum + (b - a).cross(c - a)
        });
        let count = pool.points.len();
        let made = fill(pool, normal, &border, &inner, &ties);
        let area = |triangles: &mut dyn Iterator<Item = [u32; 3]>| -> f64 {
            triangles
                .map(|t| {
                    let [a, b, c] = t.map(|i| pool.at(i));
                    (b - a).cross(c - a).length()
                })
                .sum()
        };
        match made {
            // A border that is folded by rounding can be filled twice in places
            Ok((made, None))
                if pool.points.len() == count && {
                    let (old, new) =
                        (area(&mut own.iter().map(|&t| tiles[t as usize].corners)), area(&mut made.iter().copied()));
                    let size = points.iter().map(|&i| (pool.at(i) - pool.middle).length()).fold(0.0, f64::max);
                    (old - new).abs() <= 1e-9 * old + 8.0 * pool.reach * size
                } =>
            {
                let like = tiles[own[0] as usize];
                done.extend(made.into_iter().map(|corners| Tile { corners, ..like }));
            }
            _ => failed.extend(points),
        }
    }
    if failed.is_empty() { Ok(done) } else { Err(failed) }
}

/// The points of a chain without those in the middle of straight pieces. A closed one keeps the point that is farthest
/// from its start in any case.
fn straightened(pool: &Pool, points: Vec<u32>, fixed: &BTreeSet<u32>) -> Vec<u32> {
    let mut points = points;
    let last = points.len() - 1;
    let far = |points: &[u32], from: usize| {
        let start = pool.at(points[from]);
        let far = |i: usize| (pool.at(points[i]) - start).length();
        (0..points.len()).max_by(|&i, &j| far(i).total_cmp(&far(j)).then(j.cmp(&i))).unwrap_or(0)
    };
    let mut kept = vec![false; points.len()];
    let mut open = Vec::new();
    if points[0] == points[last] {
        if !fixed.contains(&points[0]) {
            // It may begin in the middle of a side: the farthest point is a corner
            let corner = far(&points, 0);
            points.pop();
            points.rotate_left(corner % last);
            points.push(points[0]);
        }
        let middle = far(&points, 0);
        kept[middle] = true;
        open.extend([(0, middle), (middle, last)]);
    } else {
        open.push((0, last));
    }
    (kept[0], kept[last]) = (true, true);
    while let Some((from, to)) = open.pop() {
        let (a, b) = (pool.at(points[from]), pool.at(points[to]));
        let off = |i: usize| to_segment(pool.at(points[i]), a, b).0;
        let most = (from + 1..to).max_by(|&i, &j| off(i).total_cmp(&off(j)).then(j.cmp(&i)));
        if let Some(most) = most.filter(|&i| off(i) > pool.reach) {
            kept[most] = true;
            open.extend([(from, most), (most, to)]);
        }
    }
    if points[0] == points[last] && kept.iter().filter(|kept| **kept).count() < 4 {
        // Two ways between two points: a face without an area, which has to stay closed all the same
        kept = vec![true; points.len()];
    }
    points.into_iter().zip(kept).filter(|(_, kept)| *kept).map(|(point, _)| point).collect()
}

/// Takes out pairs of triangles that have the same corners and look away from each other. A flat face that was made anew
/// can have a corner cut off by three points of a round border, where the round face beside it has the same triangle.
/// Without the two the skin is as closed as before.
fn without_thin_walls(soup: &mut Soup) {
    let sorted = |t: &[u32; 3]| {
        let mut corners = *t;
        corners.sort_unstable();
        corners
    };
    let like = |t: &[u32; 3], other: &[u32; 3]| (0..3).any(|k| [t[k], t[(k + 1) % 3], t[(k + 2) % 3]] == *other);
    let mut order: Vec<usize> = (0..soup.triangles.len()).collect();
    order.sort_by_key(|&i| (sorted(&soup.triangles[i]), i));
    let mut gone = vec![false; order.len()];
    for same in order.chunk_by(|&a, &b| sorted(&soup.triangles[a]) == sorted(&soup.triangles[b])) {
        if let [a, b] = *same
            && !like(&soup.triangles[a], &soup.triangles[b])
        {
            (gone[a], gone[b]) = (true, true);
        }
    }
    let mut left = gone.iter().map(|gone| !gone);
    soup.triangles.retain(|_| left.next().unwrap_or(true));
    let mut left = gone.iter().map(|gone| !gone);
    soup.surfaces.retain(|_| left.next().unwrap_or(true));
}

/// The closed skin of a body of the result.
pub fn solid(pool: &Pool, tiles: &[Tile], owner: u32) -> Result<Mesh, String> {
    // Only the points of this body, in their order
    let mut used: Vec<u32> = tiles.iter().flat_map(|tile| tile.corners).collect();
    used.sort_unstable();
    used.dedup();
    let points: Vec<Vec3> = used.iter().map(|&i| pool.at(i)).collect();
    let mut soup = Soup { changed: vec![true; points.len()], points, ..Soup::default() };
    for tile in tiles {
        let [a, b, c] = tile.corners.map(|i| used.partition_point(|&other| other < i) as u32);
        match tile.owners {
            [front, back] if front == back => continue,
            [_, back] if back == owner => soup.triangles.push([a, b, c]),
            [front, _] if front == owner => soup.triangles.push([a, c, b]),
            _ => continue,
        }
        soup.surfaces.push(tile.surface);
    }
    without_thin_walls(&mut soup);
    separate(soup, None)
}

/// The tiles as surface bodies. Where not exactly two of them meet at a side, they come apart; the others are turned so
/// that neighbours look to the same side, and a sheet looks the way that most of it did.
///
/// A part that is nowhere wider than the reach is none: it lies between borders that touch. Without it they can meet.
pub fn sheets(pool: &Pool, tiles: &[Tile]) -> Vec<Mesh> {
    let mut tiles = tiles.to_vec();
    loop {
        let found = parts(&tiles);
        let is_thin = |part: &Vec<usize>| {
            let corners: Vec<[Vec3; 3]> = part.iter().map(|&t| tiles[t].corners.map(|i| pool.at(i))).collect();
            let Bounds { low, high } = Bounds::of(corners.as_flattened());
            corners.iter().map(area).sum::<f64>() / 2.0 <= pool.reach * (high - low).length()
        };
        let mut gone: Vec<usize> = found.0.iter().filter(|part| is_thin(part)).flatten().copied().collect();
        if gone.is_empty() {
            return apart(pool, &tiles, found);
        }
        gone.sort_unstable();
        let all = std::mem::take(&mut tiles);
        let kept = all.into_iter().enumerate().filter(|(t, _)| gone.binary_search(t).is_err());
        tiles.extend(kept.map(|(_, tile)| tile));
    }
}

/// The tiles of each part that hangs together, which of all tiles have to be turned around, and the corners that belong
/// to one point of the result.
fn parts(tiles: &[Tile]) -> (Vec<Vec<usize>>, Vec<bool>, Groups) {
    let mut near: Vec<Vec<(u32, bool, [u32; 2])>> = vec![Vec::new(); tiles.len()];
    let sides = sides(tiles);
    for side in &sides {
        if let [(a, one), (b, other)] = side.tiles[..] {
            near[a as usize].push((b, one == other, side.ends));
            near[b as usize].push((a, one == other, side.ends));
        }
    }
    // Corners that belong to one point of the result
    let mut corner = Groups::new(3 * tiles.len());
    let mut turn: Vec<Option<bool>> = vec![None; tiles.len()];
    let mut parts = Vec::new();
    for first in 0..tiles.len() {
        if turn[first].is_some() {
            continue;
        }
        turn[first] = Some(false);
        let mut part = vec![first];
        let mut next = 0;
        while let Some(&t) = part.get(next) {
            next += 1;
            for &(other, against, ends) in &near[t] {
                let wanted = turn[t].unwrap_or(false) != against;
                match turn[other as usize] {
                    None => {
                        turn[other as usize] = Some(wanted);
                        part.push(other as usize);
                    }
                    // A band with one side only is cut open here
                    Some(known) if known != wanted => continue,
                    Some(_) => {}
                }
                for end in ends {
                    let of = |t: usize| (0..3).find(|&k| tiles[t].corners[k] == end).unwrap_or(0);
                    corner.join((3 * t + of(t)) as u32, (3 * other as usize + of(other as usize)) as u32);
                }
            }
        }
        parts.push(part);
    }
    (parts, turn.into_iter().map(|turn| turn == Some(true)).collect(), corner)
}

/// Each part as a mesh of its own.
fn apart(pool: &Pool, tiles: &[Tile], (parts, turn, mut corner): (Vec<Vec<usize>>, Vec<bool>, Groups)) -> Vec<Mesh> {
    let mut meshes = Vec::new();
    for mut part in parts {
        part.sort_unstable();
        let mut soup = Soup::default();
        let mut number: BTreeMap<u32, u32> = BTreeMap::new();
        let area = |t: usize| {
            let [a, b, c] = tiles[t].corners.map(|i| pool.at(i));
            (b - a).cross(c - a).length()
        };
        let (mut same, mut other) = (0.0, 0.0);
        part.iter().for_each(|&t| if turn[t] { other += area(t) } else { same += area(t) });
        for &t in &part {
            let own = [0, 1, 2].map(|k| {
                *number.entry(corner.of((3 * t + k) as u32)).or_insert_with(|| {
                    soup.points.push(pool.at(tiles[t].corners[k]));
                    soup.points.len() as u32 - 1
                })
            });
            let turned = turn[t] != (other > same);
            soup.triangles.push(if turned { [own[0], own[2], own[1]] } else { own });
            soup.surfaces.push(tiles[t].surface);
        }
        meshes.push(loose(soup));
    }
    meshes
}
