// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the result of an operation together from what each body keeps.
//!
//! Triangles that are far from the other body stay as they are. Around the places where the bodies meet, only the
//! borders of what is kept count at first: pieces of edges and of the lines where the bodies cross, each with a
//! direction. There, points in the same place become one, borders that run back and forth cancel out, and flat
//! neighbours of the same surface become one area. Then every area gets new triangles. As every step changes a piece of
//! border on both of its sides at once, the result is closed again.

use super::bounds::{Bounds, Tree};
use super::fill::{Border, fill_or_overlap};
use super::meet::Meeting;
use super::shape::NONE;
use geom::Surface;
use num::{Vec2, Vec3};

/// What a body gives to the result: its surface, `base` + `per_depth` times where it is once inside the other body, and
/// so on. Negative means turned around.
#[derive(Clone, Copy)]
pub struct Keep {
    pub base: i32,
    pub per_depth: i32,
    /// Give everything a second time, turned around. The surfaces of the triangles are then marked, see `BEHIND`.
    pub doubled: bool,
}

/// Added to the surface of a triangle that is given twice: this one looks the way it did in its body, so what it belongs
/// to lies behind it. No table has so many surfaces.
pub const BEHIND: u32 = 1 << 30;
/// The same for the triangle that was turned around.
pub const FRONT: u32 = 1 << 29;

/// Triangles that share points. Where the result touches itself, an edge may have more than two of them.
#[derive(Default)]
pub struct Soup {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub surfaces: Vec<u32>,
    /// The points around which something has changed.
    pub changed: Vec<bool>,
}

/// A piece of border of a patch, from a to b if `count` is positive. Always a < b.
#[derive(Clone, Copy, Debug)]
struct Piece {
    a: u32,
    b: u32,
    patch: u32,
    count: i32,
    /// It stays as an edge even if it has the same patch on both sides.
    wall: bool,
}

impl Piece {
    fn new(from: u32, to: u32, patch: u32, count: i32, wall: bool) -> Piece {
        if from < to {
            Piece { a: from, b: to, patch, count, wall }
        } else {
            Piece { a: to, b: from, patch, count: -count, wall }
        }
    }
}

/// At first a triangle, later a flat area with the plane of its largest triangle.
struct Patch {
    corners: [Vec3; 3],
    /// Where the triangle looks in the result. Not of length 1 but twice as long as the triangle's area.
    normal: Vec3,
    surface: u32,
    /// The surface of what looks the other way in the result.
    back: u32,
    doubled: bool,
}

/// The surfaces are those that the triangles name. They may be missing: then only the way that a triangle looks tells to
/// which side of a skin it belongs.
pub fn assemble(meeting: &Meeting, keep: [Keep; 2], surfaces: &[Surface], tolerance: f64) -> Soup {
    let count = meeting.point_count();
    let mut soup = Soup { points: (0..count as u32).map(|i| meeting.point(i)).collect(), ..Soup::default() };
    let mut pinned = vec![false; count];
    let (mut patches, mut pieces) = (Vec::new(), Vec::new());
    for (body, &keep) in keep.iter().enumerate() {
        collect(meeting, body, keep, &mut soup, &mut pinned, &mut patches, &mut pieces);
    }
    let near = |i: u32| {
        let i = i as usize;
        let first = meeting.shapes[0].mesh.points.len();
        let second = first + meeting.shapes[1].mesh.points.len();
        i >= second || if i < first { meeting.close[0][i] } else { meeting.close[1][i - first] }
    };
    let same = merge_points(&soup.points, &pieces, tolerance);
    if let Some(same) = same {
        for t in &mut soup.triangles {
            *t = t.map(|i| same[i as usize]);
        }
        let mut kept = soup.triangles.iter().map(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
        soup.surfaces.retain(|_| kept.next().unwrap_or(true));
        soup.triangles.retain(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
        for i in 0..count {
            pinned[same[i] as usize] |= pinned[i];
        }
        pieces = pieces
            .iter()
            .map(|p| Piece::new(same[p.a as usize], same[p.b as usize], p.patch, p.count, p.wall))
            .filter(|p| p.a != p.b)
            .collect();
    }
    add_up(&mut pieces);
    drop_walls(&soup.points, &patches, &mut pieces, tolerance);
    split_edges(&soup.points, &patches, &mut pieces, near, tolerance);
    unite(&mut patches, &mut pieces, tolerance);
    drop_walls(&soup.points, &patches, &mut pieces, tolerance);
    straighten(&soup.points, &pinned, &mut pieces, tolerance);
    soup.changed = vec![false; count];
    fill_patches(&patches, &mut pieces, surfaces, &mut soup);
    // A wall that lies inside as a whole is untouched, but both of its sides use the same points
    for (t, surface) in soup.triangles.iter().zip(&soup.surfaces) {
        if surface & (BEHIND | FRONT) != 0 {
            t.iter().for_each(|&corner| soup.changed[corner as usize] = true);
        }
    }
    if !keep.iter().any(|keep| keep.doubled) {
        drop_skins(&mut soup);
    }
    soup
}

/// Whole triangles that nothing has touched go to the result, the others become patches.
fn collect(
    meeting: &Meeting,
    body: usize,
    keep: Keep,
    soup: &mut Soup,
    pinned: &mut [bool],
    patches: &mut Vec<Patch>,
    pieces: &mut Vec<Piece>,
) {
    if keep.base == 0 && keep.per_depth == 0 {
        // Not even the edges where the other body touches it
        return;
    }
    let (shape, inside) = (&meeting.shapes[body], &meeting.inside[body]);
    let first = meeting.first_point(body);
    let mut own = vec![NONE; shape.mesh.triangles.len()];
    for (i, t) in shape.mesh.triangles.iter().enumerate() {
        let surface = shape.mesh.surfaces[i];
        if !meeting.near[body][i] && !t.iter().any(|&corner| meeting.close[body][corner as usize]) {
            let count = keep.base + keep.per_depth * inside[t[0] as usize];
            let [a, b, c] = t.map(|corner| corner + first);
            if count != 0 {
                for corner in [a, b, c] {
                    pinned[corner as usize] = true;
                }
            }
            for way in [count, if keep.doubled { -count } else { 0 }] {
                for _ in 0..way.abs() {
                    soup.triangles.push(if way > 0 { [a, b, c] } else { [a, c, b] });
                    soup.surfaces.push(surface | mark(keep.doubled, way > 0));
                }
            }
            continue;
        }
        let patch = patches.len() as u32;
        own[i] = patch;
        let corners = shape.points_of(i as u32);
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let normal = if keep.base + keep.per_depth < 0 { -normal } else { normal };
        patches.push(Patch { corners, normal, surface, back: NONE, doubled: keep.doubled });
        for k in 0..3 {
            let number = shape.edges.of[i][k];
            let ends = shape.edges.edges[number as usize].ends;
            let way = if shape.forward(i as u32, k) { 1 } else { -1 };
            let hits = &meeting.hits[body];
            let next = hits.partition_point(|hit| hit.edge < number);
            let mut count = keep.base + keep.per_depth * inside[ends[0] as usize];
            let mut from = ends[0] + first;
            for hit in hits[next..].iter().take_while(|hit| hit.edge == number) {
                pieces.push(Piece::new(from, hit.point, patch, way * count, false));
                from = hit.point;
                count += keep.per_depth * hit.count;
            }
            pieces.push(Piece::new(from, ends[1] + first, patch, way * count, false));
        }
    }
    for line in &meeting.lines {
        let count = keep.per_depth * if body == 0 { line.count } else { -line.count };
        let patch = own[line.triangles[body] as usize];
        // What touches the other body only along a line leaves an edge there, see `drop_walls`.
        pieces.push(Piece::new(line.from, line.to, patch, count, true));
    }
}

fn mark(doubled: bool, as_before: bool) -> u32 {
    match (doubled, as_before) {
        (false, _) => 0,
        (true, true) => BEHIND,
        (true, false) => FRONT,
    }
}

/// Joins what is the same piece of the same patch, and drops what has cancelled out. Sorts by place.
fn add_up(pieces: &mut Vec<Piece>) {
    pieces.sort_unstable_by_key(|p| (p.a, p.b, p.patch));
    pieces.dedup_by(|next, kept| {
        let same = (next.a, next.b, next.patch) == (kept.a, kept.b, kept.patch);
        if same {
            kept.count += next.count;
            kept.wall |= next.wall;
        }
        same
    });
    pieces.retain(|p| p.count != 0 || p.wall);
}

/// The pieces in the same place, as ranges.
fn places(pieces: &[Piece]) -> Vec<(usize, usize)> {
    let mut places = Vec::new();
    let mut start = 0;
    for end in 1..=pieces.len() {
        if end == pieces.len() || (pieces[end].a, pieces[end].b) != (pieces[start].a, pieces[start].b) {
            places.push((start, end));
            start = end;
        }
    }
    places
}

/// The points of the pieces, in their order.
fn points_of(pieces: &[Piece], count: usize) -> Vec<u32> {
    let mut used = vec![false; count];
    for piece in pieces {
        used[piece.a as usize] = true;
        used[piece.b as usize] = true;
    }
    (0..count as u32).filter(|&i| used[i as usize]).collect()
}

/// Points closer together than twice the tolerance become one, the first of them. `None` if there are none.
fn merge_points(points: &[Vec3], pieces: &[Piece], tolerance: f64) -> Option<Vec<u32>> {
    let used = points_of(pieces, points.len());
    let mut same: Vec<u32> = (0..points.len() as u32).collect();
    let mut any = false;
    let reach = 2.0 * tolerance;
    // Every cell is as wide as the search, so a point has to look into at most two of them along each axis.
    let cell = |x: f64| (x / (2.0 * reach)).floor() as i64;
    let size = (2 * used.len()).next_power_of_two();
    let slot = |x: i64, y: i64, z: i64| {
        let mixed = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791)) as u64;
        (mixed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize & (size - 1)
    };
    let mut first = vec![NONE; size];
    let mut next = vec![NONE; used.len()];
    for (at, &i) in used.iter().enumerate() {
        let p = points[i as usize];
        let mut best = (reach, NONE);
        for x in cell(p.x - reach)..=cell(p.x + reach) {
            for y in cell(p.y - reach)..=cell(p.y + reach) {
                for z in cell(p.z - reach)..=cell(p.z + reach) {
                    let mut other = first[slot(x, y, z)];
                    while other != NONE {
                        let j = used[other as usize];
                        let distance = (points[j as usize] - p).length();
                        if distance < best.0 || distance == best.0 && j < best.1 {
                            best = (distance, j);
                        }
                        other = next[other as usize];
                    }
                }
            }
        }
        if best.1 != NONE {
            same[i as usize] = best.1;
            any = true;
        } else {
            let slot = slot(cell(p.x), cell(p.y), cell(p.z));
            next[at] = first[slot];
            first[slot] = at as u32;
        }
    }
    if any { Some(same) } else { None }
}

/// A point that lies on an edge, or nearly so, becomes a point of the edge.
fn split_edges(
    points: &[Vec3],
    patches: &[Patch],
    pieces: &mut Vec<Piece>,
    near: impl Fn(u32) -> bool,
    tolerance: f64,
) {
    let reach = 2.0 * tolerance;
    let mut used = points_of(pieces, points.len());
    used.retain(|&i| near(i));
    let place = |i: u32| Bounds { low: points[i as usize], high: points[i as usize] };
    let tree = Tree::new(used.iter().map(|&i| (i, place(i))).collect());
    let mut found = Vec::new();
    let mut new = Vec::new();
    for (start, end) in places(pieces) {
        let group = &pieces[start..end];
        // An edge with a whole triangle on its other side has to stay as it is.
        if group.iter().filter(|p| !patches[p.patch as usize].doubled).map(|p| p.count).sum::<i32>() != 0 {
            continue;
        }
        let (a, b) = (points[group[0].a as usize], points[group[0].b as usize]);
        found.clear();
        tree.find(&Bounds::of(&[a, b]).grown(reach), &mut found);
        let way = b - a;
        let square = way.dot(way);
        let mut on: Vec<(f64, u32)> = Vec::new();
        for &i in &found {
            if i != group[0].a && i != group[0].b {
                let p = points[i as usize] - a;
                let t = p.dot(way) / square;
                if t > 0.0 && t < 1.0 && (p - way * t).length() < reach {
                    on.push((t, i));
                }
            }
        }
        if on.is_empty() {
            continue;
        }
        on.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for piece in &mut pieces[start..end] {
            let mut from = piece.a;
            for &(_, to) in &on {
                new.push(Piece::new(from, to, piece.patch, piece.count, piece.wall));
                from = to;
            }
            new.push(Piece::new(from, piece.b, piece.patch, piece.count, piece.wall));
            (piece.count, piece.wall) = (0, false);
        }
    }
    if !new.is_empty() {
        pieces.extend_from_slice(&new);
        add_up(pieces);
    }
}

/// Patches that lie in one plane and have a common edge become one if they belong to the same surface. This also takes
/// away skins without a thickness: their two sides become one patch, in which they cancel out.
///
/// Patches of different surfaces that look the same way stay apart, also those of a body and of the tool that cuts it:
/// a facet of a round surface can lie in the plane of a new wall and still is no part of it.
fn unite(patches: &mut [Patch], pieces: &mut Vec<Piece>, tolerance: f64) {
    let places = places(pieces);
    let mut start = vec![0u32; patches.len() + 1];
    for piece in pieces.iter() {
        start[piece.patch as usize + 1] += 1;
    }
    for i in 1..start.len() {
        start[i] += start[i - 1];
    }
    let mut end = start.clone();
    let mut around = vec![0u32; pieces.len()];
    for (place, &(first, last)) in places.iter().enumerate() {
        for piece in &pieces[first..last] {
            let end = &mut end[piece.patch as usize];
            around[*end as usize] = place as u32;
            *end += 1;
        }
    }
    let mut order: Vec<u32> = (0..patches.len() as u32).collect();
    let size: Vec<f64> = patches.iter().map(|patch| patch.normal.length()).collect();
    order.sort_unstable_by(|&a, &b| size[b as usize].total_cmp(&size[a as usize]).then_with(|| a.cmp(&b)));
    let mut whole = vec![NONE; patches.len()];
    let mut waiting = Vec::new();
    for &root in &order {
        if whole[root as usize] != NONE {
            continue;
        }
        whole[root as usize] = root;
        let Some(normal) = patches[root as usize].normal.unit() else {
            continue;
        };
        let Patch { corners, surface, doubled, .. } = patches[root as usize];
        let mut back = NONE;
        waiting.push(root);
        while let Some(own) = waiting.pop() {
            for &place in &around[start[own as usize] as usize..start[own as usize + 1] as usize] {
                let (first, last) = places[place as usize];
                let group = &pieces[first..last];
                let count = group.iter().find(|p| p.patch == own).map_or(0, |p| p.count);
                for piece in group {
                    let other = &patches[piece.patch as usize];
                    if whole[piece.patch as usize] != NONE
                        || piece.count.signum() * count.signum() >= 0
                        || other.doubled != doubled
                        || other.corners.iter().any(|&p| normal.dot(p - corners[0]).abs() > 2.0 * tolerance)
                    {
                        continue;
                    }
                    if other.normal.dot(normal) >= 0.0 {
                        if other.surface != surface {
                            continue;
                        }
                    } else if doubled || back != NONE && back != other.surface {
                        continue;
                    } else {
                        back = other.surface;
                    }
                    whole[piece.patch as usize] = root;
                    waiting.push(piece.patch);
                }
            }
        }
        patches[root as usize].back = back;
    }
    for piece in pieces.iter_mut() {
        piece.patch = whole[piece.patch as usize];
    }
    add_up(pieces);
}

/// Of the edges with the same patch on both sides, only those stay on which the result has another edge as well: there
/// it touches itself, and material that hangs together only along this line has to come apart. They have to lie in the
/// plane of their patch, as points that became one can have moved an edge out of it. A body that is given twice keeps
/// them all, as its other half may end there.
fn drop_walls(points: &[Vec3], patches: &[Patch], pieces: &mut Vec<Piece>, tolerance: f64) {
    for (start, end) in places(pieces) {
        let group = &mut pieces[start..end];
        let is_edge = group.iter().any(|piece| piece.count != 0);
        for piece in group.iter_mut().filter(|piece| piece.count == 0) {
            let patch = &patches[piece.patch as usize];
            let is_in_plane = || {
                let Some(normal) = patch.normal.unit() else { return false };
                let off = |i: u32| normal.dot(points[i as usize] - patch.corners[0]).abs();
                off(piece.a) <= 2.0 * tolerance && off(piece.b) <= 2.0 * tolerance
            };
            piece.wall &= patch.doubled || is_edge && is_in_plane();
        }
    }
    pieces.retain(|piece| piece.count != 0 || piece.wall);
}

/// Takes away the points in the middle of straight edges, unless a triangle needs them that stays as it is.
///
/// Two flat areas meet in a straight line, so a point between them that is beside it got there because `split_edges` has
/// bent the edge to it. So the reach is the same as there: with less, an edge stays bent to a point that has gone since.
fn straighten(points: &[Vec3], pinned: &[bool], pieces: &mut Vec<Piece>, tolerance: f64) {
    let reach = 2.0 * tolerance;
    let places = places(pieces);
    // The first two neighbours of each point, and how many it has.
    let mut next = vec![[NONE; 2]; points.len()];
    let mut degree = vec![0u32; points.len()];
    for &(start, _) in &places {
        let Piece { a, b, .. } = pieces[start];
        for (from, to) in [(a, b), (b, a)] {
            if degree[from as usize] < 2 {
                next[from as usize][degree[from as usize] as usize] = to;
            }
            degree[from as usize] += 1;
        }
    }
    let free = |i: u32| degree[i as usize] == 2 && !pinned[i as usize];
    let mut seen = vec![false; points.len()];
    let mut new = Vec::new();
    let mut shorten = |chain: &[u32], pieces: &mut Vec<Piece>| {
        let p = |i: usize| points[chain[i] as usize];
        let mut kept = vec![0];
        for i in 1..chain.len() - 1 {
            let last = kept[kept.len() - 1];
            let close = |j: usize| distance(p(j), p(last), p(i + 1)) < reach;
            if !(close(i) && close((last + i).div_ceil(2))) {
                kept.push(i);
            }
        }
        kept.push(chain.len() - 1);
        if kept.len() == chain.len() {
            return;
        }
        for pair in kept.windows(2) {
            if pair[1] == pair[0] + 1 {
                continue;
            }
            let (from, to) = (chain[pair[0]], chain[pair[1]]);
            let place = |i: usize, pieces: &[Piece]| {
                let (a, b) = (chain[i].min(chain[i + 1]), chain[i].max(chain[i + 1]));
                let at = places.partition_point(|&(start, _)| (pieces[start].a, pieces[start].b) < (a, b));
                (a, places[at])
            };
            // A wall that goes along only a part of the way would leave its patch.
            let is_whole = |patch: u32, pieces: &[Piece]| {
                (pair[0]..pair[1]).all(|i| {
                    let (start, end) = place(i, pieces).1;
                    pieces[start..end].iter().any(|piece| piece.patch == patch)
                })
            };
            for i in pair[0]..pair[1] {
                let (a, (start, end)) = place(i, pieces);
                for at in start..end {
                    let is_kept = pieces[at].count != 0 || is_whole(pieces[at].patch, pieces);
                    let piece = &mut pieces[at];
                    if i == pair[0] && from != to && is_kept {
                        let count = if chain[i] == a { piece.count } else { -piece.count };
                        new.push(Piece::new(from, to, piece.patch, count, piece.wall));
                    }
                    (piece.count, piece.wall) = (0, false);
                }
            }
        }
    };
    let mut chain = Vec::new();
    let mut follow = |chain: &mut Vec<u32>, start: u32, first: u32| {
        chain.clear();
        chain.extend([start, first]);
        let (mut from, mut at) = (start, first);
        while free(at) && at != start {
            seen[at as usize] = true;
            let [a, b] = next[at as usize];
            (from, at) = (at, if a == from { b } else { a });
            chain.push(at);
        }
    };
    // Each place starts a chain if exactly one of its ends is fixed; the chain is done when its points have been seen.
    let ends: Vec<(u32, u32)> = places.iter().map(|&(start, _)| (pieces[start].a, pieces[start].b)).collect();
    let mut done = vec![false; points.len()];
    for &(a, b) in &ends {
        for (from, to) in [(a, b), (b, a)] {
            if !free(from) && free(to) && !done[to as usize] {
                follow(&mut chain, from, to);
                for &i in &chain[1..chain.len() - 1] {
                    done[i as usize] = true;
                }
                shorten(&chain, pieces);
            }
        }
    }
    // What is left are rings without a fixed point. They start at a point that is as far out as possible.
    for &(a, _) in &ends {
        if free(a) && !done[a as usize] {
            follow(&mut chain, a, next[a as usize][0]);
            let far = |&i: &u32| (points[i as usize] - points[a as usize]).length();
            let start = chain.iter().copied().max_by(|i, j| far(i).total_cmp(&far(j)).then_with(|| j.cmp(i)));
            let start = start.unwrap_or(a);
            follow(&mut chain, start, next[start as usize][0]);
            for &i in &chain {
                done[i as usize] = true;
            }
            shorten(&chain, pieces);
        }
    }
    pieces.extend_from_slice(&new);
    add_up(pieces);
}

fn distance(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let way = b - a;
    let t = ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
    (p - a - way * t).length()
}

/// Takes away pairs of triangles with the same corners that look in opposite directions. They are the two sides of a
/// wall that is thinner than the tolerance: its points have been merged, but its faces are not in one plane.
fn drop_skins(soup: &mut Soup) {
    let mut near: Vec<([u32; 3], bool, u32)> = Vec::new();
    for (i, &[a, b, c]) in soup.triangles.iter().enumerate() {
        if soup.changed[a as usize] && soup.changed[b as usize] && soup.changed[c as usize] {
            let mut corners = [a, b, c];
            corners.sort_unstable();
            let turned = [[a, b, c], [b, c, a], [c, a, b]].contains(&corners);
            near.push((corners, turned, i as u32));
        }
    }
    near.sort_unstable();
    let mut skin = Vec::new();
    for same in near.chunk_by(|a, b| a.0 == b.0) {
        let (one, other) = same.split_at(same.partition_point(|triangle| !triangle.1));
        skin.extend(one.iter().zip(other).flat_map(|(a, b)| [a.2, b.2]));
    }
    if !skin.is_empty() {
        skin.sort_unstable();
        let kept = |i: usize| skin.binary_search(&(i as u32)).is_err();
        soup.triangles = (0..soup.triangles.len()).filter(|&i| kept(i)).map(|i| soup.triangles[i]).collect();
        soup.surfaces = (0..soup.surfaces.len()).filter(|&i| kept(i)).map(|i| soup.surfaces[i]).collect();
    }
}

/// The one of two surfaces to which some points are nearer. `None` if one of them is not known.
fn nearer(surfaces: &[Surface], pair: [u32; 2], points: [Vec3; 3]) -> Option<u32> {
    let mut far = [0.0; 2];
    for (far, number) in far.iter_mut().zip(pair) {
        let surface = surfaces.get(number as usize)?;
        *far = points.iter().map(|&p| surface.nearest(p).distance.abs()).fold(0.0, f64::max);
    }
    Some(if far[1] < far[0] { pair[1] } else { pair[0] })
}

fn fill_patches(patches: &[Patch], pieces: &mut [Piece], surfaces: &[Surface], soup: &mut Soup) {
    pieces.sort_unstable_by_key(|p| (p.patch, p.a, p.b));
    let mut local = vec![NONE; soup.points.len()];
    let (mut points, mut global, mut borders) = (Vec::new(), Vec::new(), Vec::new());
    for group in pieces.chunk_by(|a, b| a.patch == b.patch) {
        let patch = &patches[group[0].patch as usize];
        let n = patch.normal;
        let (x, y, z) = (n.x.abs(), n.y.abs(), n.z.abs());
        // Along the axis nearest to the normal, so that the shadow is not much smaller than the patch.
        let (flat, up): (fn(Vec3) -> Vec2, f64) = if z >= x && z >= y {
            (|p| Vec2::new(p.x, p.y), n.z)
        } else if x >= y {
            (|p| Vec2::new(p.y, p.z), n.x)
        } else {
            (|p| Vec2::new(p.z, p.x), n.y)
        };
        points.clear();
        global.clear();
        borders.clear();
        for piece in group {
            let [from, to] = [piece.a, piece.b].map(|i| {
                if local[i as usize] == NONE {
                    local[i as usize] = points.len() as u32;
                    points.push(flat(soup.points[i as usize]));
                    global.push(i);
                }
                local[i as usize]
            });
            borders.push(Border { from, to, count: piece.count });
        }
        let (mut filled, mut clean) = fill_or_overlap(&points, &borders);
        if !clean && !patch.doubled && borders.iter().any(|border| border.count == 0) {
            // Edges inside of the patch must not make it worse where borders lie closer together than the tolerance.
            borders.retain(|border| border.count != 0);
            (filled, clean) = fill_or_overlap(&points, &borders);
        }
        for (corners, count) in filled {
            let [a, b, c] = corners.map(|i| global[i as usize]);
            let front = (count > 0) == (up > 0.0);
            let mut surface = if front || patch.back == NONE { patch.surface } else { patch.back };
            if !clean && patch.back != NONE && patch.back != patch.surface {
                // The borders cross within the tolerance, and triangles lie folded over each other there. A fold says
                // nothing about the surface: it looks both ways.
                let other = if surface == patch.back { patch.surface } else { patch.back };
                let corners = [a, b, c].map(|i| soup.points[i as usize]);
                surface = nearer(surfaces, [surface, other], corners).unwrap_or(surface);
            }
            for way in [count, if patch.doubled { -count } else { 0 }] {
                for _ in 0..way.abs() {
                    soup.triangles.push(if way > 0 { [a, b, c] } else { [a, c, b] });
                    soup.surfaces.push(surface | mark(patch.doubled, (way > 0) == (up > 0.0)));
                }
            }
        }
        for &i in &global {
            local[i as usize] = NONE;
            soup.changed[i as usize] = true;
        }
    }
}
