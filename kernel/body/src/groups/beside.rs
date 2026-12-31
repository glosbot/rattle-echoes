// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which triangles lie beside each other.

use super::sound;
use crate::Mesh;
use num::{Result, Vec3};

/// Two directions around an edge that differ by less than this, on a scale of 4 for the whole turn, are one.
const ALIKE: f64 = 1e-9;
/// A triangle whose height is less than this share of its largest coordinate has no normal worth the name.
const THIN: f64 = 1e-15;

/// The neighbours of every triangle of a mesh, and the triangles around every point.
///
/// At an edge with two triangles they are neighbours, whichever way they look. Where bodies of a closed mesh touch along an
/// edge, it has four or more, and those are neighbours that have the material between them. At any other edge all are
/// neighbours of all.
#[derive(Clone, Debug)]
pub struct Neighbours {
    /// Where the entries of each triangle begin in `list`, and of each point in `points`.
    start: Vec<u32>,
    list: Vec<(u8, u32)>,
    first: Vec<u32>,
    points: Vec<u32>,
}

impl Neighbours {
    /// Looks through a mesh once. An `Argument` where a triangle names a point that is not there.
    pub fn new(mesh: &Mesh) -> Result<Neighbours> {
        sound(mesh)?;
        // The sides of all triangles, those of one edge one after the other: its lower and its higher point, the
        // triangle and which side of it
        let mut sides: Vec<(u32, u32, u32, u8)> = Vec::with_capacity(3 * mesh.triangles.len());
        for (i, t) in (0..).zip(&mesh.triangles) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a != b {
                    sides.push((a.min(b), a.max(b), i, k as u8));
                }
            }
        }
        sides.sort_unstable();
        let mut links: Vec<(u32, u8, u32)> = Vec::with_capacity(sides.len());
        let mut link = |one: &(u32, u32, u32, u8), other: &(u32, u32, u32, u8)| {
            if one.2 != other.2 {
                links.push((one.2, one.3, other.2));
                links.push((other.2, other.3, one.2));
            }
        };
        for edge in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            if let [one, other] = edge {
                link(one, other);
            } else if let Some(pairs) = pairs(mesh, edge) {
                pairs.iter().for_each(|&[one, other]| link(&edge[one], &edge[other]));
            } else {
                for (i, one) in edge.iter().enumerate() {
                    edge[i + 1..].iter().for_each(|other| link(one, other));
                }
            }
        }
        links.sort_unstable();
        let mut start = vec![0; mesh.triangles.len() + 1];
        links.iter().for_each(|link| start[link.0 as usize + 1] += 1);
        let mut at: Vec<(u32, u32)> = Vec::with_capacity(3 * mesh.triangles.len());
        for (i, t) in (0..).zip(&mesh.triangles) {
            at.extend(t.iter().map(|&corner| (corner, i)));
        }
        at.sort_unstable();
        at.dedup();
        let mut first = vec![0; mesh.points.len() + 1];
        at.iter().for_each(|entry| first[entry.0 as usize + 1] += 1);
        for list in [&mut start, &mut first] {
            for i in 1..list.len() {
                list[i] += list[i - 1];
            }
        }
        let list = links.iter().map(|link| (link.1, link.2)).collect();
        Ok(Neighbours { start, list, first, points: at.iter().map(|entry| entry.1).collect() })
    }

    /// The neighbours of a triangle: which side of it, from 0 for the one between its first two corners to 2, and the
    /// triangle there. A side at the border of an open mesh has none. Nothing for a triangle that is not there.
    pub fn of(&self, triangle: u32) -> impl Iterator<Item = (usize, u32)> {
        ranged(&self.start, &self.list, triangle).iter().map(|&(side, other)| (side as usize, other))
    }

    /// The triangles that have a point as a corner, in rising order.
    pub fn at(&self, point: u32) -> &[u32] {
        ranged(&self.first, &self.points, point)
    }
}

fn ranged<'a, T>(start: &[u32], list: &'a [T], place: u32) -> &'a [T] {
    let place = place as usize;
    match (start.get(place), start.get(place + 1)) {
        (Some(&from), Some(&to)) => &list[from as usize..to as usize],
        _ => &[],
    }
}

/// The pairs at an edge of many triangles that have the material between them, or `None` where they do not enclose any.
fn pairs(mesh: &Mesh, edge: &[(u32, u32, u32, u8)]) -> Option<Vec<[usize; 2]>> {
    if edge.len() < 3 || edge.len() % 2 == 1 {
        return None;
    }
    let point = |i: u32| mesh.points[i as usize];
    let from = point(edge[0].0);
    let along = (point(edge[0].1) - from).unit()?;
    // For each side whether it runs along the edge, and the way from the edge to the third corner
    let mut ways = Vec::with_capacity(edge.len());
    for &(low, _, t, side) in edge {
        let corners = mesh.triangles[t as usize];
        let far = point(corners[(side as usize + 2) % 3]) - from;
        ways.push((corners[side as usize] == low, (far - along * far.dot(along)).unit()?));
    }
    let (x, y) = (ways[0].1, along.cross(ways[0].1));
    // How far around the edge, from 0 to 4, without a sine
    let turn = |way: Vec3| {
        let (x, y) = (way.dot(x), way.dot(y));
        let part = y / (x.abs() + y.abs());
        let turn = if x < 0.0 {
            2.0 - part
        } else if y < 0.0 {
            4.0 + part
        } else {
            part
        };
        if turn > 4.0 - ALIKE { 0.0 } else { turn }
    };
    let mut order: Vec<(f64, bool, usize)> =
        ways.iter().enumerate().map(|(i, &(forward, way))| (turn(way), forward, i)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    // Behind a triangle that runs along the edge there is material, before one that runs back it is, too. Where two lie on
    // each other, two bodies touch with a face there; none of them is without thickness.
    for i in 1..order.len() {
        if order[i].0 - order[i - 1].0 < ALIKE && order[i].1 && !order[i - 1].1 {
            order.swap(i, i - 1);
        }
    }
    let first = order.iter().position(|entry| !entry.1)?;
    order.rotate_left(first);
    order.chunks(2).map(|two| (!two[0].1 && two[1].1).then_some([two[0].2, two[1].2])).collect()
}

/// A direction out of each triangle, of any length. One without an area gets that of the neighbour at its longest side,
/// and one without such a neighbour none at all.
pub fn normals(mesh: &Mesh, beside: &Neighbours) -> Vec<Vec3> {
    let far = mesh.points.iter().fold(0.0, |far: f64, p| far.max(p.x.abs()).max(p.y.abs()).max(p.z.abs()));
    let mut normals = Vec::with_capacity(mesh.triangles.len());
    // The triangles without a normal, and their longest sides
    let mut empty: Vec<(u32, usize)> = Vec::new();
    for (i, t) in (0..).zip(&mesh.triangles) {
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
        let sides = [b - a, c - b, a - c].map(Vec3::length);
        let longest = (0..3).fold(0, |best, k| if sides[k] > sides[best] { k } else { best });
        let normal = (b - a).cross(c - a);
        let unit = normal.unit().filter(|_| normal.length() > THIN * far * sides[longest]);
        if unit.is_none() {
            empty.push((i, longest));
        }
        normals.push(unit.unwrap_or(Vec3::ZERO));
    }
    // From the outside of a heap of empty triangles to its middle
    while !empty.is_empty() {
        let mut found = Vec::new();
        for &(t, side) in &empty {
            let near = beside.of(t).find(|&(k, other)| k == side && normals[other as usize] != Vec3::ZERO);
            found.extend(near.map(|(_, other)| (t, normals[other as usize])));
        }
        if found.is_empty() {
            break;
        }
        for &(t, normal) in &found {
            normals[t as usize] = normal;
        }
        empty.retain(|&(t, _)| normals[t as usize] == Vec3::ZERO);
    }
    normals
}
