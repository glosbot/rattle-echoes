// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The part of a mesh in which something is done, for itself: a body can have a hundred times as many triangles, and
//! every round would go over all of them.

use crate::Mesh;
use crate::solid::shape::NONE;
use std::collections::{BTreeMap, BTreeSet};

/// What is known of a triangle.
#[derive(Clone, Copy)]
pub struct Mark {
    /// Whether the exact surfaces decide what counts there.
    pub clear: bool,
    /// The triangle of the whole mesh of which it is a part, `NONE` for a new one.
    pub from: u32,
}

/// Some triangles of a mesh, with numbers of their own for the points.
#[derive(Default)]
pub struct Piece {
    pub mesh: Mesh,
    /// The number that each triangle has in the whole.
    pub triangles: Vec<u32>,
    /// The number that each point has in the whole.
    pub points: Vec<u32>,
    /// The points at which other triangles of the whole are, too, so that nothing may be changed there.
    pub rim: BTreeSet<u32>,
}

/// The triangles around each point of a mesh.
pub struct Fans {
    start: Vec<u32>,
    triangles: Vec<u32>,
}

impl Fans {
    pub fn new(mesh: &Mesh) -> Fans {
        let mut start = vec![0u32; mesh.points.len() + 1];
        mesh.triangles.iter().flatten().for_each(|&corner| start[corner as usize + 1] += 1);
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let (mut free, mut triangles) = (start.clone(), vec![0u32; 3 * mesh.triangles.len()]);
        for (t, corners) in mesh.triangles.iter().enumerate() {
            for &corner in corners {
                let place = &mut free[corner as usize];
                triangles[*place as usize] = t as u32;
                *place += 1;
            }
        }
        Fans { start, triangles }
    }

    pub fn around(&self, point: u32) -> &[u32] {
        &self.triangles[self.start[point as usize] as usize..self.start[point as usize + 1] as usize]
    }
}

impl Piece {
    /// Everything that work in a zone can change or has to know: the triangles around its points and around the points
    /// beside these, and those along the borders between two faces that go on from there.
    pub fn of(whole: &Mesh, fans: &Fans, zone: impl Iterator<Item = u32>) -> Piece {
        let corners = |t: &u32| whole.triangles[*t as usize];
        let own: BTreeSet<u32> = zone.flat_map(|t| whole.triangles[t as usize]).collect();
        let mut full: BTreeSet<u32> = own.iter().flat_map(|&point| fans.around(point)).flat_map(corners).collect();
        let mut open: Vec<u32> = full.iter().copied().collect();
        let faces =
            |point: u32| -> BTreeSet<u32> { fans.around(point).iter().map(|&t| whole.surfaces[t as usize]).collect() };
        while let Some(point) = open.pop() {
            let here = faces(point);
            if here.len() < 2 {
                continue;
            }
            for next in borders(whole, fans, point) {
                if full.insert(next) && faces(next) == here && here.len() == 2 {
                    open.push(next);
                }
            }
        }
        let triangles: BTreeSet<u32> = full.iter().flat_map(|&point| fans.around(point)).copied().collect();
        let triangles: Vec<u32> = triangles.into_iter().collect();
        let points: BTreeSet<u32> = triangles.iter().flat_map(corners).collect();
        let numbers: BTreeMap<u32, u32> = points.iter().enumerate().map(|(i, &point)| (point, i as u32)).collect();
        let mesh = Mesh {
            points: points.iter().map(|&point| whole.points[point as usize]).collect(),
            triangles: triangles.iter().map(|t| corners(t).map(|corner| numbers[&corner])).collect(),
            surfaces: triangles.iter().map(|&t| whole.surfaces[t as usize]).collect(),
        };
        let rim = points.iter().filter(|point| !full.contains(point)).map(|point| numbers[point]).collect();
        Piece { mesh, triangles, points: points.into_iter().collect(), rim }
    }

    /// The whole with what has become of the piece, in the order in which it was, and which triangles are clear.
    pub fn put_back(&self, whole: &Mesh, made: Mesh, marks: &[Mark]) -> (Mesh, Vec<bool>) {
        let own = self.points.len();
        let mut points = whole.points.clone();
        for (&number, &p) in self.points.iter().zip(&made.points) {
            points[number as usize] = p;
        }
        points.extend(&made.points[own..]);
        let number = |point: u32| {
            let i = point as usize;
            if i < own { self.points[i] } else { (whole.points.len() + i - own) as u32 }
        };
        let mut all = Mesh { points, ..Mesh::default() };
        let mut clear = Vec::new();
        let mut parts = 0..marks.len();
        let mut add = |all: &mut Mesh, from: u32| {
            while parts.start < parts.end && marks[parts.start].from == from {
                all.triangles.push(made.triangles[parts.start].map(number));
                all.surfaces.push(made.surfaces[parts.start]);
                clear.push(marks[parts.start].clear);
                parts.start += 1;
            }
            clear.resize(all.triangles.len(), false);
        };
        let mut taken = self.triangles.iter().copied().peekable();
        for t in 0..whole.triangles.len() as u32 {
            if taken.next_if_eq(&t).is_none() {
                all.triangles.push(whole.triangles[t as usize]);
                all.surfaces.push(whole.surfaces[t as usize]);
            }
            add(&mut all, t);
        }
        add(&mut all, NONE);
        (all, clear)
    }
}

/// The points to which an edge between two faces goes from a point.
fn borders(mesh: &Mesh, fans: &Fans, point: u32) -> Vec<u32> {
    let mut sides: Vec<(u32, u32)> = Vec::new();
    for &t in fans.around(point) {
        let others = mesh.triangles[t as usize].into_iter().filter(|&corner| corner != point);
        sides.extend(others.map(|corner| (corner, mesh.surfaces[t as usize])));
    }
    sides.sort_unstable();
    let is_border = |both: &&[(u32, u32)]| both.iter().any(|side| side.1 != both[0].1);
    sides.chunk_by(|a, b| a.0 == b.0).filter(is_border).map(|both| both[0].0).collect()
}
