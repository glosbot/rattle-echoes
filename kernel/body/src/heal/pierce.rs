// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces of a finished body that go through each other. No outline tells of them, only the triangles do.

use super::{Finding, Kind, Part};
use crate::{Mesh, Shapes};
use num::Vec3;

/// How deep a triangle has to go through another one on both sides, in millimetres. Triangles lie up to 0.002 mm beside
/// their surface, and edges of a repaired body up to its limits.
const DEEP: f64 = 0.01;

/// A box: its lowest and its highest corner.
type Room = [Vec3; 2];

fn room(points: impl Iterator<Item = Vec3>) -> Room {
    let far = f64::INFINITY;
    points.fold([Vec3::new(far, far, far), Vec3::new(-far, -far, -far)], |[low, high], p| {
        [
            Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
            Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
        ]
    })
}

fn meet([a, b]: &Room, [c, d]: &Room) -> bool {
    a.x <= d.x && c.x <= b.x && a.y <= d.y && c.y <= b.y && a.z <= d.z && c.z <= b.z
}

fn wider([low, high]: &Room) -> Room {
    let by = Vec3::new(DEEP, DEEP, DEEP);
    [*low - by, *high + by]
}

/// One place for each two faces that go through each other, with the depth. Its faces are numbered from `before`
/// on. Faces on one surface count as one, so one that goes through itself is not found.
pub(super) fn pierced(shapes: &mut Shapes, part: &Part, before: u32) -> Vec<Finding> {
    let mesh = &part.body.mesh;
    let faces: Vec<u32> = part.faces.faces.iter().map(|face| shapes.number(face.surface.clone())).collect();
    let corners = |t: usize| mesh.triangles[t].map(|corner| mesh.points[corner as usize]);
    let mut own: Vec<Vec<(usize, Room)>> = vec![Vec::new(); faces.len()];
    for (t, surface) in mesh.surfaces.iter().enumerate() {
        let Some(face) = faces.iter().position(|number| number == surface) else { continue };
        own[face].push((t, room(corners(t).into_iter())));
    }
    let rooms: Vec<Room> = own.iter().map(|list| room(list.iter().flat_map(|(_, room)| *room))).collect();
    let (folds, goes_on) = folds(mesh, &own);
    let (folds, goes_on, rooms) = (&folds, &goes_on, &rooms);
    let mut order: Vec<usize> = (0..rooms.len()).filter(|face| !own[*face].is_empty()).collect();
    order.sort_by(|a, b| rooms[*a][0].x.total_cmp(&rooms[*b][0].x));
    let mut found = Vec::new();
    for (at, &i) in order.iter().enumerate() {
        for &j in order[at + 1..].iter().take_while(|j| rooms[**j][0].x <= rooms[i][1].x) {
            if !meet(&rooms[i], &rooms[j]) {
                continue;
            }
            let near = |of: usize, other: usize| -> Vec<(usize, Room)> {
                own[of].iter().filter(|(_, room)| meet(room, &rooms[other])).copied().collect()
            };
            let (one, mut two) = (near(i, j), near(j, i));
            two.sort_by(|a, b| a.1[0].x.total_cmp(&b.1[0].x));
            let hits = one.iter().flat_map(|(t, room)| {
                let until = two.partition_point(|(_, other)| other[0].x <= room[1].x);
                let beside = two[..until].iter().filter(|(_, other)| meet(room, other));
                beside.filter_map(|(u, _)| through(mesh, *t, *u))
            });
            let along = [(i, j), (j, i)].into_iter().flat_map(|(of, other)| {
                let folds = folds[of].iter().map(|fold| (fold, room(fold.ends.into_iter())));
                let folds = folds.filter(move |(_, own)| meet(own, &rooms[other]));
                let triangles = if other == i { &one } else { &two };
                folds.flat_map(move |(fold, own)| {
                    let beside = triangles.iter().filter(move |(_, other)| meet(&own, &wider(other)));
                    beside.filter_map(move |(t, _)| folded(fold, corners(*t), goes_on[*t]))
                })
            });
            if let Some((size, place)) = hits.chain(along).max_by(|a, b| a.0.total_cmp(&b.0)) {
                found.push(Finding { kind: Kind::Through, face: Some(i.min(j) as u32 + before), place, size });
            }
        }
    }
    found
}

/// A side between two triangles of one face.
#[derive(Clone, Copy)]
struct Fold {
    ends: [Vec3; 2],
    /// The third corners of the two triangles.
    beside: [Vec3; 2],
}

/// The sides inside of each face, and for each side of each triangle whether its face goes on behind it.
fn folds(mesh: &Mesh, own: &[Vec<(usize, Room)>]) -> (Vec<Vec<Fold>>, Vec<[bool; 3]>) {
    let mut goes_on = vec![[false; 3]; mesh.triangles.len()];
    let mut folds = Vec::with_capacity(own.len());
    let point = |corner: u32| mesh.points[corner as usize];
    for list in own {
        let mut sides: Vec<([u32; 2], usize, usize)> = Vec::with_capacity(3 * list.len());
        for (t, _) in list {
            for k in 0..3 {
                let (a, b) = (mesh.triangles[*t][k], mesh.triangles[*t][(k + 1) % 3]);
                sides.push(([a.min(b), a.max(b)], *t, k));
            }
        }
        sides.sort_unstable();
        let mut of_face = Vec::new();
        for pair in sides.windows(2).filter(|pair| pair[0].0 == pair[1].0) {
            pair.iter().for_each(|(_, t, k)| goes_on[*t][*k] = true);
            let third = |(_, t, k): ([u32; 2], usize, usize)| point(mesh.triangles[t][(k + 2) % 3]);
            of_face.push(Fold { ends: pair[0].0.map(point), beside: [third(pair[0]), third(pair[1])] });
        }
        folds.push(of_face);
    }
    (folds, goes_on)
}

/// Whether a face goes through a triangle along one of its own folds, and that side is not at the border of the other
/// face. Then no side of a triangle goes through another triangle.
fn folded(fold: &Fold, corners: [Vec3; 3], goes_on: [bool; 3]) -> Option<(f64, Vec3)> {
    let [a, b, c] = corners;
    let normal = (b - a).cross(c - a).unit()?;
    let off = |p: Vec3| (p - a).dot(normal);
    if fold.ends.iter().any(|end| off(*end).abs() > 0.5 * DEEP) {
        return None;
    }
    let (from, to) = (off(fold.beside[0]), off(fold.beside[1]));
    let deep = from.abs().min(to.abs());
    let middle = (fold.ends[0] + fold.ends[1]) * 0.5;
    let inside = (0..3).all(|k| {
        let (p, q) = (corners[k], corners[(k + 1) % 3]);
        let from_side = (q - p).cross(middle - p).dot(normal) / (q - p).length().max(1e-300);
        from_side > if goes_on[k] { -1e-9 } else { DEEP }
    });
    (from * to < 0.0 && deep > DEEP && inside).then_some((deep, middle))
}

/// How deep the sides of two triangles go through the other one, and where.
fn through(mesh: &Mesh, one: usize, two: usize) -> Option<(f64, Vec3)> {
    let corners = |t: usize| mesh.triangles[t].map(|corner| mesh.points[corner as usize]);
    let (a, b) = (corners(one), corners(two));
    let pierces = |[p, q]: [Vec3; 2], [a, b, c]: [Vec3; 3]| {
        let normal = (b - a).cross(c - a).unit()?;
        let (from, to) = ((p - a).dot(normal), (q - a).dot(normal));
        let deep = from.abs().min(to.abs());
        if from * to >= 0.0 || deep <= DEEP {
            return None;
        }
        let hit = p + (q - p) * (from / (from - to));
        // A hit on the side between two triangles belongs to both; rounding must not lose it
        let left = |[a, b]: &[Vec3; 2]| (*b - *a).cross(hit - *a).dot(normal) >= -1e-9 * (*b - *a).length();
        let inside = [[a, b], [b, c], [c, a]].iter().all(left);
        inside.then_some((deep, hit))
    };
    let sides = |t: [Vec3; 3], other: [Vec3; 3]| (0..3).filter_map(move |k| pierces([t[k], t[(k + 1) % 3]], other));
    sides(a, b).chain(sides(b, a)).max_by(|a, b| a.0.total_cmp(&b.0))
}
