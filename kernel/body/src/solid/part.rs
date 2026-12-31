// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Makes a closed mesh out of triangles that share points, and takes a mesh apart into its bodies.

use super::check::Size;
use super::input::sound;
use super::meet::Groups;
use super::patch::Soup;
use super::shape::NONE;
use crate::{Body, Mesh, Shapes, examine};
use geom::Surface;
use num::{Error, Vec3};

/// Two triangles that become neighbours at an edge that has several: the ends of the edge, and for both the triangle
/// and its side.
type Pair = ((u32, u32), [(u32, u32); 2]);

/// Gives every edge two triangles and every point one ring of triangles. Where the body touches itself, the parts on
/// both sides get points of their own: two bodies come apart, and a cavity that touches the outside is a shell of its own.
///
/// With `thin`, what comes apart and is not thicker than this goes away.
pub fn separate(soup: Soup, thin: Option<(f64, &[Surface])>) -> Result<Mesh, String> {
    let Soup { mut points, mut triangles, mut surfaces, changed } = soup;
    let near: Vec<u32> = (0..triangles.len() as u32)
        .filter(|&t| triangles[t as usize].iter().any(|&corner| changed[corner as usize]))
        .collect();
    // The edges at changed points: the ends in order, the number in `near`, the corner where the edge starts.
    let mut edges: Vec<(u32, u32, u32, u32)> = Vec::with_capacity(3 * near.len());
    for (i, &t) in near.iter().enumerate() {
        let t = triangles[t as usize];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if changed[a as usize] || changed[b as usize] {
                edges.push((a.min(b), a.max(b), i as u32, k as u32));
            }
        }
    }
    edges.sort_unstable();
    let mut ring = Groups::new(3 * near.len());
    let mut pairs: Vec<Pair> = Vec::new();
    // Triangles that hang together, and at each edge with several pairs the material between a triangle where it starts
    // and one where it ends.
    let mut shell = Groups::new(triangles.len());
    let mut wedges: Vec<[(u32, u32, u32, u32); 2]> = Vec::new();
    let mut together = |(_, _, i, k): (u32, u32, u32, u32), (_, _, j, l): (u32, u32, u32, u32)| {
        ring.join(3 * i + k, 3 * j + (l + 1) % 3);
        ring.join(3 * i + (k + 1) % 3, 3 * j + l);
    };
    for group in edges.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let forward =
            |edge: &(u32, u32, u32, u32)| triangles[near[edge.2 as usize] as usize][edge.3 as usize] == edge.0;
        let ahead = group.iter().filter(|edge| forward(edge)).count();
        if 2 * ahead != group.len() {
            return Err(format!("the edge from point {} to point {} is open", group[0].0, group[0].1));
        }
        if let [a, b] = group {
            together(*a, *b);
            shell.join(near[a.2 as usize], near[b.2 as usize]);
            continue;
        }
        // Around the edge, material starts at a triangle that runs backwards and ends at one that runs forwards.
        let (a, b) = (points[group[0].0 as usize], points[group[0].1 as usize]);
        let (u, v) = across(b - a);
        let mut turn: Vec<(f64, bool, usize)> = Vec::new();
        for (i, edge) in group.iter().enumerate() {
            let tip = triangles[near[edge.2 as usize] as usize][(edge.3 as usize + 2) % 3];
            let way = points[tip as usize] - a;
            turn.push((way.dot(v).atan2(way.dot(u)), !forward(edge), i));
        }
        turn.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
        // Angles that only rounding tells apart count as the same. There, the material of one side ends first.
        let mut last = f64::NEG_INFINITY;
        for i in 0..turn.len() {
            let angle = turn[i].0;
            turn[i].0 = if i > 0 && angle - last < 1e-9 { turn[i - 1].0 } else { angle };
            last = angle;
        }
        if turn[0].0 + std::f64::consts::TAU - last < 1e-9 {
            let first = turn[0].0;
            let end = turn[turn.len() - 1].0;
            for entry in turn.iter_mut().filter(|entry| entry.0 == end) {
                entry.0 = first;
            }
        }
        turn.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
        let mut open: Vec<usize> = Vec::new();
        let first = wedges.len();
        for &(_, starts, i) in turn.iter().chain(&turn) {
            if starts {
                open.push(i);
            } else if let Some(j) = open.pop()
                && !wedges[first..].contains(&[group[j], group[i]])
            {
                wedges.push([group[j], group[i]]);
                shell.join(near[group[i].2 as usize], near[group[j].2 as usize]);
            }
        }
    }
    if !wedges.is_empty() {
        let mut last = vec![NONE; points.len()];
        for (i, t) in triangles.iter().enumerate() {
            for &corner in t.iter().filter(|&&corner| !changed[corner as usize]) {
                if last[corner as usize] != NONE {
                    shell.join(last[corner as usize], i as u32);
                }
                last[corner as usize] = i as u32;
            }
        }
    }
    // Material that hangs together only here comes apart. Where it hangs together elsewhere too, its triangles are paired
    // across the empty space, which closes the shells on both sides.
    for group in wedges.chunk_by(|a, b| (a[0].0, a[0].1) == (b[0].0, b[0].1)) {
        let shells: Vec<u32> = group.iter().map(|wedge| shell.of(near[wedge[0].2 as usize])).collect();
        for (i, wedge) in group.iter().enumerate() {
            let next = (1..=group.len()).map(|step| (i + step) % group.len()).find(|&j| shells[j] == shells[i]);
            let (end, start) = (wedge[1], group[next.unwrap_or(i)][0]);
            together(end, start);
            pairs.push(((end.0, end.1), [end, start].map(|side| (near[side.2 as usize], side.3))));
        }
    }
    let mut own = vec![NONE; 3 * near.len()];
    let mut taken = vec![false; points.len()];
    for (i, &t) in near.iter().enumerate() {
        for (k, corner) in triangles[t as usize].iter_mut().enumerate() {
            let point = *corner;
            if !changed[point as usize] {
                continue;
            }
            let root = ring.of((3 * i + k) as u32) as usize;
            if own[root] == NONE {
                own[root] = if taken[point as usize] { points.len() as u32 } else { point };
                if taken[point as usize] {
                    points.push(points[point as usize]);
                }
                taken[point as usize] = true;
            }
            *corner = own[root];
        }
    }
    // Two parts can touch along an edge and hang together at both of its ends. Then the ends are the same points on both
    // sides, and only a point in the middle tells the two edges apart.
    pairs.sort_unstable();
    pairs.dedup();
    let mut halves: Vec<(u32, u32, u32)> = Vec::new();
    for group in pairs.chunk_by(|a, b| a.0 == b.0) {
        let mut seen: Vec<[u32; 2]> = Vec::new();
        for &(_, [one, other]) in group {
            let t = triangles[one.0 as usize];
            let ends = [t[one.1 as usize], t[(one.1 as usize + 1) % 3]];
            let ends = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            if seen.contains(&ends) {
                halves.push((one.0, one.1, points.len() as u32));
                halves.push((other.0, other.1, points.len() as u32));
                points.push((points[ends[0] as usize] + points[ends[1] as usize]) / 2.0);
            }
            seen.push(ends);
        }
    }
    halves.sort_unstable();
    for group in halves.chunk_by(|a, b| a.0 == b.0) {
        let t = group[0].0 as usize;
        let whole = triangles[t];
        let mut parts = vec![whole];
        for &(_, k, middle) in group {
            let (a, b) = (whole[k as usize], whole[(k as usize + 1) % 3]);
            for i in 0..parts.len() {
                if let Some(k) = (0..3).find(|&k| parts[i][k] == a && parts[i][(k + 1) % 3] == b) {
                    let tip = parts[i][(k + 2) % 3];
                    parts[i] = [a, middle, tip];
                    parts.push([middle, b, tip]);
                }
            }
        }
        triangles[t] = parts[0];
        for &part in &parts[1..] {
            triangles.push(part);
            surfaces.push(surfaces[t]);
        }
    }
    if let Some((tolerance, exact)) = thin {
        drop_thin(&points, &changed, &mut triangles, &mut surfaces, exact, tolerance);
    }
    Ok(compact(&points, triangles, surfaces))
}

/// Takes away the shells that the operation has made, with every corner of them, if their volume is not more than a
/// skin of the tolerance on their area has. Where the facets alone could make the volume, that of the exact surfaces
/// counts, and a corner of a body may be part of it. A shell that a body brought along stays, however thin it is. Two
/// triangles back to back are no shell of any body: they go whatever their corners are.
fn drop_thin(
    points: &[Vec3],
    changed: &[bool],
    triangles: &mut Vec<[u32; 3]>,
    surfaces: &mut Vec<u32>,
    exact: &[Surface],
    tolerance: f64,
) {
    let mut group = Groups::new(points.len());
    for t in triangles.iter() {
        group.join(t[0], t[1]);
        group.join(t[1], t[2]);
    }
    // For each shell a first corner, its volume and its area, if it is new altogether, and if it has something new.
    let mut place = vec![NONE; points.len()];
    let mut shells: Vec<(Vec3, f64, f64, bool, bool)> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut home = Vec::with_capacity(triangles.len());
    for t in triangles.iter() {
        let root = group.of(t[0]) as usize;
        if place[root] == NONE {
            place[root] = shells.len() as u32;
            shells.push((points[t[0] as usize], 0.0, 0.0, true, false));
            counts.push(0);
        }
        counts[place[root] as usize] += 1;
        home.push(place[root] as usize);
        let (from, volume, area, is_new, is_touched) = &mut shells[place[root] as usize];
        for &corner in t {
            let is_changed = changed.get(corner as usize).is_none_or(|&changed| changed);
            *is_new &= is_changed;
            *is_touched |= is_changed;
        }
        let [a, b, c] = t.map(|corner| points[corner as usize] - *from);
        *volume += a.dot(b.cross(c)) / 6.0;
        *area += (b - a).cross(c - a).length() / 2.0;
    }
    let mut is_thin: Vec<bool> =
        shells.iter().map(|&(_, volume, area, is_new, _)| is_new && volume.abs() <= tolerance * area).collect();
    for (is_thin, _) in is_thin.iter_mut().zip(&counts).filter(|(_, count)| **count == 2) {
        *is_thin = true;
    }
    // Facets are up to that far beside their surfaces, on both sides of a shell.
    let is_doubtful = |shell: usize| {
        let (_, volume, area, _, is_touched) = shells[shell];
        is_touched && !is_thin[shell] && volume.abs() <= 2.0 * geom::DISTANCE * area
    };
    let mut doubtful = vec![NONE; shells.len()];
    let mut parts: Vec<(usize, Vec<[u32; 3]>, Vec<u32>)> = Vec::new();
    for shell in (0..shells.len()).filter(|&shell| is_doubtful(shell)) {
        doubtful[shell] = parts.len() as u32;
        parts.push((shell, Vec::new(), Vec::new()));
    }
    if !parts.is_empty() {
        for (i, &shell) in home.iter().enumerate().filter(|(_, shell)| doubtful[**shell] != NONE) {
            let (_, own, numbers) = &mut parts[doubtful[shell] as usize];
            own.push(triangles[i]);
            numbers.push(surfaces[i]);
        }
        let shapes = Shapes { surfaces: exact.to_vec(), borders: Vec::new() };
        for (shell, own, numbers) in parts {
            let is_cavity = shells[shell].1 < 0.0;
            is_thin[shell] = has_no_size(&shapes, compact(points, own, numbers), is_cavity, tolerance);
        }
    }
    if is_thin.contains(&true) {
        let mut kept = home.iter().map(|&shell| !is_thin[shell]);
        surfaces.retain(|_| kept.next().unwrap_or(true));
        let mut kept = home.iter().map(|&shell| !is_thin[shell]);
        triangles.retain(|_| kept.next().unwrap_or(true));
    }
}

/// Is the exact volume of a shell nothing but a skin of the tolerance, or even below nothing? What cannot be measured is
/// not dropped.
fn has_no_size(shapes: &Shapes, mut mesh: Mesh, is_cavity: bool, tolerance: f64) -> bool {
    if is_cavity {
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    match examine(shapes, &Body { mesh, solid: true }) {
        Ok((_, Ok(size))) => size.volume <= tolerance * size.area,
        // Its faces are fine, and nothing is between them.
        Ok((_, Err(_))) => true,
        Err(_) => false,
    }
}

/// Two directions of the same length that make a right-handed system with the given one.
fn across(way: Vec3) -> (Vec3, Vec3) {
    let (x, y, z) = (way.x.abs(), way.y.abs(), way.z.abs());
    let side = if x <= y && x <= z {
        Vec3::X
    } else if y <= z {
        Vec3::Y
    } else {
        Vec3::Z
    };
    let way = way.unit().unwrap_or(Vec3::Z);
    let v = way.cross(side).unit().unwrap_or(Vec3::Y);
    (v.cross(way), v)
}

/// The triangles as they are, for a mesh that may be open.
pub fn loose(soup: Soup) -> Mesh {
    compact(&soup.points, soup.triangles, soup.surfaces)
}

/// Only the points that a triangle uses.
fn compact(points: &[Vec3], mut triangles: Vec<[u32; 3]>, surfaces: Vec<u32>) -> Mesh {
    let mut place = vec![NONE; points.len()];
    for t in &triangles {
        for &corner in t {
            place[corner as usize] = 0;
        }
    }
    let mut kept = Vec::new();
    for (i, place) in place.iter_mut().enumerate() {
        if *place != NONE {
            *place = kept.len() as u32;
            kept.push(points[i]);
        }
    }
    for t in &mut triangles {
        *t = t.map(|corner| place[corner as usize]);
    }
    Mesh { points: kept, triangles, surfaces }
}

/// The triangles that hang together, as numbers.
fn shells(mesh: &Mesh) -> Vec<Vec<u32>> {
    let mut group = Groups::new(mesh.points.len());
    for t in &mesh.triangles {
        group.join(t[0], t[1]);
        group.join(t[1], t[2]);
    }
    let mut number = vec![NONE; mesh.points.len()];
    let mut shells: Vec<Vec<u32>> = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        let root = group.of(t[0]) as usize;
        if number[root] == NONE {
            number[root] = shells.len() as u32;
            shells.push(Vec::new());
        }
        shells[number[root] as usize].push(i as u32);
    }
    shells
}

/// Some of the triangles as a mesh.
pub fn picked(mesh: &Mesh, triangles: &[u32]) -> Mesh {
    let surfaces = triangles.iter().map(|&t| mesh.surfaces[t as usize]).collect();
    compact(&mesh.points, triangles.iter().map(|&t| mesh.triangles[t as usize]).collect(), surfaces)
}

/// The parts of an open mesh that do not hang together, the one with the largest area first. An `Argument` where a
/// triangle names a point that does not exist.
pub fn sheets(mesh: &Mesh) -> num::Result<Vec<Mesh>> {
    followed(mesh)?;
    let mut sheets: Vec<(f64, Mesh)> =
        shells(mesh).iter().map(|shell| picked(mesh, shell)).map(|sheet| (Size::of(&sheet).area, sheet)).collect();
    sheets.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(sheets.into_iter().map(|(_, sheet)| sheet).collect())
}

fn followed(mesh: &Mesh) -> num::Result<()> {
    sound(mesh).map_err(|what| Error::argument(format!("pieces: the body {what}")))
}

/// The bodies of a closed mesh that do not hang together, the largest first. A cavity stays with the body around it.
/// An `Argument` where a triangle names a point that does not exist.
pub fn pieces(mesh: &Mesh) -> num::Result<Vec<Mesh>> {
    followed(mesh)?;
    let shells = shells(mesh);
    if shells.len() < 2 {
        return Ok(shells.iter().map(|_| mesh.clone()).collect());
    }
    let corners = |t: u32| mesh.triangles[t as usize].map(|i| mesh.points[i as usize]);
    let volume: Vec<f64> = shells
        .iter()
        .map(|shell| {
            let from = corners(shell[0])[0];
            shell.iter().map(|&t| corners(t).map(|p| p - from)).map(|[a, b, c]| a.dot(b.cross(c))).sum()
        })
        .collect();
    let mut home: Vec<usize> = (0..shells.len()).collect();
    for i in 0..shells.len() {
        if volume[i] < 0.0 {
            // The middle of its largest triangle is away from the points where it may touch the body around it.
            let size = |t: u32| {
                let [a, b, c] = corners(t);
                (b - a).cross(c - a).length()
            };
            let Some(&largest) = shells[i].iter().max_by(|&&s, &&t| size(s).total_cmp(&size(t))) else {
                continue;
            };
            let [a, b, c] = corners(largest);
            let middle = (a + b + c) / 3.0;
            let mut best = f64::INFINITY;
            for (j, shell) in shells.iter().enumerate() {
                if volume[j] > 0.0 && volume[j] < best {
                    let angle: f64 = shell.iter().map(|&t| solid_angle(&corners(t), middle)).sum();
                    if angle > std::f64::consts::TAU {
                        best = volume[j];
                        home[i] = j;
                    }
                }
            }
        }
    }
    let mut bodies = Vec::new();
    for i in 0..shells.len() {
        if home[i] == i {
            let inside = (0..shells.len()).filter(|&j| home[j] == i);
            let size: f64 = inside.clone().map(|j| volume[j]).sum();
            let mut own: Vec<u32> = inside.flat_map(|j| shells[j].iter().copied()).collect();
            own.sort_unstable();
            bodies.push((size, picked(mesh, &own)));
        }
    }
    bodies.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(bodies.into_iter().map(|(_, body)| body).collect())
}

/// How much of the view from `p` a triangle covers, from -2 pi to 2 pi; positive if its back is seen.
pub fn solid_angle(t: &[Vec3; 3], p: Vec3) -> f64 {
    let [a, b, c] = t.map(|corner| corner - p);
    let (x, y, z) = (a.length(), b.length(), c.length());
    2.0 * a.dot(b.cross(c)).atan2(x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_triangles_back_to_back_go_with_corners_that_were_there_before() {
        let points = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|p| [p, p + Vec3::X * 3.0]);
        let points: Vec<Vec3> = points.collect();
        // The even points are a whole body, three of the odd ones a flake
        let body = [[0, 4, 2], [0, 2, 6], [2, 4, 6], [4, 0, 6]];
        let mut triangles = [&body[..], &[[1, 3, 5], [1, 5, 3]]].concat();
        let mut surfaces = vec![0; 6];
        drop_thin(&points, &[false; 8], &mut triangles, &mut surfaces, &[], 1e-6);
        assert_eq!((&triangles[..], surfaces.len()), (&body[..], 4));
    }
}
