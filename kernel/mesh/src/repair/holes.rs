// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds the borders of a mesh and closes them.

use super::fill::filled;
use super::sides::{key, open, sides};
use body::Mesh;
use geom::Frame;
use num::{Result, Vec2, Vec3};
use std::collections::{BTreeMap, HashMap};

/// A closed way along open sides, in the direction in which the triangles that are missing run along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    /// Numbers of points, each once.
    pub points: Vec<u32>,
    /// The length of the border, in millimetres.
    pub length: f64,
    /// The middle of its points.
    pub middle: Vec3,
}

/// All holes, in the order of the triangles beside them. A border that touches itself in a point is several holes.
pub fn holes(mesh: &Mesh) -> Vec<Hole> {
    let sides = sides(mesh);
    let open = open(mesh, &sides);
    // What is missing runs from the end of an open side to its start
    let ends = |&(t, k): &(u32, usize)| {
        let corners = mesh.triangles[t as usize];
        [corners[(k + 1) % 3], corners[k]]
    };
    let mut from: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, side) in open.iter().enumerate() {
        from.entry(ends(side)[0]).or_default().push(i);
    }
    let mut used = vec![false; open.len()];
    let mut found = Vec::new();
    for first in 0..open.len() {
        if used[first] {
            continue;
        }
        let mut way = Vec::new();
        let mut at = Some(first);
        while let Some(i) = at {
            used[i] = true;
            let [start, end] = ends(&open[i]);
            way.push(start);
            // Around the point where this side ends, through the triangles that hang together, to the next open side
            let next = beyond(mesh, &sides, open[i].0, end);
            let list = &from.get(&end).map_or(&[][..], |list| &list[..]);
            at = list.iter().copied().filter(|&j| !used[j]).min_by_key(|&j| (Some(open[j]) != next, j));
        }
        // Where the way comes back to a point of its own, a hole is closed there
        let mut place: HashMap<u32, usize> = HashMap::new();
        let mut rest: Vec<u32> = Vec::new();
        for p in way {
            if let Some(&from) = place.get(&p) {
                let own: Vec<u32> = rest.drain(from..).collect();
                own.iter().for_each(|p| {
                    place.remove(p);
                });
                found.push(own);
            }
            place.insert(p, rest.len());
            rest.push(p);
        }
        found.push(rest);
    }
    found.retain(|points| points.len() > 2);
    let hole = |points: Vec<u32>| {
        let at = |i: usize| mesh.points[points[i % points.len()] as usize];
        let length = (0..points.len()).map(|i| (at(i + 1) - at(i)).length()).sum();
        let middle = (0..points.len()).fold(Vec3::ZERO, |sum, i| sum + at(i)) / points.len() as f64;
        Hole { points, length, middle }
    };
    found.into_iter().map(hole).collect()
}

/// The open side that leads away from a point, reached from a triangle whose open side ends there.
fn beyond(mesh: &Mesh, sides: &super::sides::Sides, first: u32, p: u32) -> Option<(u32, usize)> {
    let mut t = first;
    for _ in 0..mesh.triangles.len() {
        let corners = mesh.triangles[t as usize];
        let k = corners.iter().position(|&corner| corner == p)?;
        // The side that comes to p: what is missing beside it leads away from p
        let before = (k + 2) % 3;
        let all = &sides[&key(corners[before], p)];
        match all.iter().find(|(other, _)| *other != t) {
            Some((other, _)) if all.len() == 2 => t = *other,
            _ => return Some((t, before)),
        }
        if t == first {
            return None;
        }
    }
    None
}

/// Closes these holes without new points: a flat one with triangles in its plane, any other one with those that bend
/// least. Rings, such as the end of a pipe whose two borders lie in one plane, become rings. Gives back the numbers of the
/// new triangles for each patch; a ring is one patch. Every patch has a surface number that nothing had before.
pub fn close(mesh: &mut Mesh, holes: &[Hole]) -> Result<Vec<Vec<u32>>> {
    let planes: Vec<Option<Flat>> = holes.iter().map(|hole| Flat::of(mesh, hole)).collect();
    // From the largest to the smallest: one inside another that lies in the same plane and runs the other way is the
    // inner border of a ring, unless that one is an inner border itself
    let mut order: Vec<usize> = (0..holes.len()).filter(|&i| planes[i].is_some()).collect();
    let area = |i: usize| planes[i].as_ref().map_or(0.0, |plane| plane.area);
    order.sort_by(|&a, &b| area(b).total_cmp(&area(a)).then(a.cmp(&b)));
    let mut outer: Vec<Option<usize>> = vec![None; holes.len()];
    for (n, &i) in order.iter().enumerate() {
        let around = |j: &&usize| planes[**j].as_ref().zip(planes[i].as_ref()).is_some_and(|(a, b)| a.holds(b));
        outer[i] = order[..n].iter().rev().find(around).copied().filter(|&j| outer[j].is_none());
    }
    let mut patches = Vec::new();
    for i in 0..holes.len() {
        if outer[i].is_some() {
            continue;
        }
        let ring = (0..holes.len()).filter(|&j| j == i || outer[j] == Some(i));
        let mut borders: Vec<Vec<u32>> = ring.map(|j| holes[j].points.clone()).collect();
        // The outer one first
        let place = borders.iter().position(|border| *border == holes[i].points).unwrap_or(0);
        borders.swap(0, place);
        let flat = match &planes[i] {
            Some(plane) => plane.filled(mesh, &borders)?,
            None => None,
        };
        let made = flat.unwrap_or_else(|| borders.iter().flat_map(|border| filled(&mesh.points, border)).collect());
        let first = mesh.triangles.len() as u32;
        let surface = mesh.surfaces.iter().copied().max().map_or(0, |last| last.saturating_add(1));
        mesh.surfaces.extend(made.iter().map(|_| surface));
        mesh.triangles.extend(made);
        patches.push((first..mesh.triangles.len() as u32).collect());
    }
    Ok(patches)
}

/// A border that lies in one plane.
struct Flat {
    /// What is missing looks to where z points.
    frame: Frame,
    points: Vec<Vec2>,
    /// In mm².
    area: f64,
    /// So far, in millimetres, a point may lie beside the plane.
    reach: f64,
}

impl Flat {
    fn of(mesh: &Mesh, hole: &Hole) -> Option<Flat> {
        let at = |i: usize| mesh.points[hole.points[i % hole.points.len()] as usize] - hole.middle;
        let across = (0..hole.points.len()).fold(Vec3::ZERO, |sum, i| sum + at(i).cross(at(i + 1)));
        let area = across.length() / 2.0;
        // The numbers of a file have some seven digits
        let reach = 1e-6 * hole.length;
        if area <= reach * hole.length {
            return None;
        }
        let frame = Frame::around(hole.middle, across)?;
        let local: Vec<Vec3> = hole.points.iter().map(|&p| frame.local(mesh.points[p as usize])).collect();
        let flat = local.iter().all(|p| p.z.abs() <= reach);
        flat.then(|| Flat { frame, points: local.iter().map(|p| Vec2::new(p.x, p.y)).collect(), area, reach })
    }

    /// Whether the other one lies inside this one, in the same plane, and looks the other way.
    fn holds(&self, other: &Flat) -> bool {
        let Some(first) = other.points.first() else { return false };
        let p = other.frame.point(Vec3::new(first.x, first.y, 0.0));
        let p = self.frame.local(p);
        // A turn of the plane shows at its far end
        let level = p.z.abs() <= self.reach && self.frame.local(other.frame.origin).z.abs() <= self.reach;
        if !level || self.frame.z.dot(other.frame.z) > -1.0 + 1e-6 {
            return false;
        }
        let mut inside = false;
        for (i, a) in self.points.iter().enumerate() {
            let b = self.points[(i + 1) % self.points.len()];
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
                inside = !inside;
            }
        }
        inside
    }

    /// Triangles between borders in this plane; `None` where these cross each other.
    fn filled(&self, mesh: &Mesh, borders: &[Vec<u32>]) -> Result<Option<Vec<[u32; 3]>>> {
        let mut numbers = Vec::new();
        let mut loops = Vec::new();
        for border in borders {
            let first = numbers.len() as u32;
            numbers.extend(border);
            loops.push((first..numbers.len() as u32).collect());
        }
        let place = |p: &u32| {
            let p = self.frame.local(mesh.points[*p as usize]);
            Vec2::new(p.x, p.y)
        };
        let points: Vec<Vec2> = numbers.iter().map(place).collect();
        let found = area2d::triangulate_within(&points, &loops, self.reach)?;
        Ok(found.map(|all| all.iter().map(|t| t.map(|corner| numbers[corner as usize])).collect()))
    }
}
