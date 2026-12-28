// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mesh as flat faces: triangles in one plane that hang together become one face.

use super::FACET;
use super::scene::Pieces;
use crate::exact::{Edge, Face, Loop, Side};
use body::{Body, Mesh, Shapes};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// How far a corner may be from the plane of its face, in millimetres.
const FLAT: f64 = 1e-7;

/// The two triangles at each edge of the mesh, by the direction in which they walk it.
type Across = BTreeMap<(u32, u32), u32>;

/// Faces that lie on a plane of the design keep it; the others are called `FACET`.
pub fn flat(shapes: &Shapes, body: &Body) -> Result<Pieces, String> {
    let mesh = &body.mesh;
    let mut across: Across = BTreeMap::new();
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            if across.insert((corners[k], corners[(k + 1) % 3]), t as u32).is_some() {
                return Err(format!("two triangles walk the same way from point {} on", corners[k]));
            }
        }
    }
    let groups = groups(shapes, mesh, &across);
    let mut group_of = vec![0; mesh.triangles.len()];
    for (i, group) in groups.iter().enumerate() {
        group.triangles.iter().for_each(|&t| group_of[t as usize] = i);
    }
    let mut pieces = Pieces::default();
    let (mut corners, mut edges): (BTreeMap<u32, u32>, BTreeMap<(u32, u32), u32>) = (BTreeMap::new(), BTreeMap::new());
    for (i, group) in groups.into_iter().enumerate() {
        let mut border = Vec::new();
        for &t in &group.triangles {
            let t = mesh.triangles[t as usize];
            for k in 0..3 {
                let (from, to) = (t[k], t[(k + 1) % 3]);
                if across.get(&(to, from)).is_none_or(|&other| group_of[other as usize] != i) {
                    border.push((from, to));
                }
            }
        }
        let mut loops = Vec::new();
        for border in borders(border, mesh, &group.frame) {
            let mut sides = Vec::with_capacity(border.len());
            for (from, to) in border {
                let key = (from.min(to), from.max(to));
                let edge = if let Some(&edge) = edges.get(&key) {
                    edge
                } else {
                    let (a, b) = (mesh.points[key.0 as usize], mesh.points[key.1 as usize]);
                    let direction = (b - a).unit().ok_or("two neighbouring points lie in the same place")?;
                    let curve = Curve::Line { origin: a, direction };
                    let mut corner = |point: u32| {
                        *corners.entry(point).or_insert_with(|| {
                            pieces.corners.push(mesh.points[point as usize]);
                            pieces.corners.len() as u32 - 1
                        })
                    };
                    let (start, end) = (corner(key.0), corner(key.1));
                    let curve = Segment { curve, start: 0.0, end: (b - a).length() };
                    pieces.edges.push(Edge { curve, start, end });
                    edges.insert(key, pieces.edges.len() as u32 - 1);
                    pieces.edges.len() as u32 - 1
                };
                sides.push(Side { edge, forward: from == key.0 });
            }
            loops.push(Loop::Edges(sides));
        }
        let (surface, flipped, name) = match group.plane {
            Some(plane) => {
                let flipped = plane.z.dot(group.frame.z) < 0.0;
                (Surface::Plane { frame: plane }, flipped, String::new())
            }
            None => (Surface::Plane { frame: group.frame }, false, FACET.to_string()),
        };
        pieces.faces.push(Face { name, color: None, surface, flipped, loops });
        pieces.triangles.push(group.triangles);
    }
    Ok(pieces)
}

/// Triangles that make one flat face.
struct Group {
    triangles: Vec<u32>,
    /// Its z points outwards.
    frame: Frame,
    /// The plane of the design that they lie on.
    plane: Option<Frame>,
}

fn groups(shapes: &Shapes, mesh: &Mesh, across: &Across) -> Vec<Group> {
    let normal = |t: u32| {
        let [a, b, c] = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
        (b - a).cross(c - a)
    };
    // The largest triangles know best where their plane lies
    let mut order: Vec<(f64, u32)> = (0..mesh.triangles.len() as u32).map(|t| (normal(t).length(), t)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut seen = vec![false; mesh.triangles.len()];
    let mut result = Vec::new();
    for (_, first) in order {
        if seen[first as usize] {
            continue;
        }
        seen[first as usize] = true;
        let corners = mesh.triangles[first as usize].map(|corner| mesh.points[corner as usize]);
        // The longest side gives the best direction; a triangle without area lies in many planes, so any will do
        let sides = [0, 1, 2].map(|k| corners[(k + 1) % 3] - corners[k]);
        let longest = sides.into_iter().max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec3::X);
        let z = normal(first).unit().unwrap_or_else(|| {
            let other = if longest.x.abs() < 0.9 * longest.length() { Vec3::X } else { Vec3::Y };
            longest.cross(other)
        });
        let own = Frame::new(corners[0], z, longest).unwrap_or(Frame::WORLD);
        let number = mesh.surfaces.get(first as usize).copied().unwrap_or(0);
        let plane = match shapes.surfaces.get(number as usize) {
            Some(Surface::Plane { frame }) => Some(*frame),
            _ => None,
        };
        // Through the first triangle, or the plane of the design where it lies on that
        let height = |frame: &Frame, p: Vec3| ((p - frame.origin).dot(frame.z)).abs();
        let plane = plane.filter(|plane| corners.iter().all(|&p| height(plane, p) <= 10.0 * FLAT));
        let (level, limit) = plane.map_or((own, FLAT), |plane| (plane, 10.0 * FLAT));
        let joins = |t: u32| {
            if mesh.surfaces.get(t as usize).copied().unwrap_or(0) != number {
                return false;
            }
            let corners = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
            let across = normal(t);
            let longest = (0..3).map(|k| (corners[(k + 1) % 3] - corners[k]).length()).fold(0.0, f64::max);
            // The direction of a needle says nothing
            let same_side = across.dot(own.z) > 0.0 || across.length() <= FLAT * longest;
            same_side && corners.iter().all(|&p| height(&level, p) <= limit)
        };
        let mut triangles = vec![first];
        let mut next = 0;
        while next < triangles.len() {
            let t = mesh.triangles[triangles[next] as usize];
            next += 1;
            for k in 0..3 {
                if let Some(&other) = across.get(&(t[(k + 1) % 3], t[k]))
                    && !seen[other as usize]
                    && joins(other)
                {
                    seen[other as usize] = true;
                    triangles.push(other);
                }
            }
        }
        triangles.sort_unstable();
        result.push(Group { triangles, frame: own, plane });
    }
    result.sort_by_key(|group| group.triangles[0]);
    result
}

/// Puts the pieces of a border in walking order, with the face on their left. A loop never comes twice through a point:
/// where holes touch, each is a loop of its own.
fn borders(pieces: Vec<(u32, u32)>, mesh: &Mesh, frame: &Frame) -> Vec<Vec<(u32, u32)>> {
    let mut starts: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        starts.entry(piece.0).or_default().push(i);
    }
    let angle = |from: u32, to: u32| {
        let way = mesh.points[to as usize] - mesh.points[from as usize];
        way.dot(frame.y).atan2(way.dot(frame.x))
    };
    let mut used = vec![false; pieces.len()];
    let mut result = Vec::new();
    for first in 0..pieces.len() {
        if used[first] {
            continue;
        }
        let mut border: Vec<(u32, u32)> = Vec::new();
        let mut at = first;
        loop {
            used[at] = true;
            border.push(pieces[at]);
            let (from, here) = pieces[at];
            if let Some(begin) = border.iter().position(|piece| piece.0 == here) {
                result.push(border.split_off(begin));
                if border.is_empty() {
                    break;
                }
            }
            let back = angle(here, from);
            // Clockwise from the way back lies the face, and the first way out is its other end there
            let turn = |i: usize| (back - angle(here, pieces[i].1)).rem_euclid(TAU);
            let free = starts.get(&here).into_iter().flatten().copied().filter(|&i| !used[i]);
            let Some(next) = free.min_by(|&a, &b| turn(a).total_cmp(&turn(b))) else {
                break;
            };
            at = next;
        }
    }
    result
}
