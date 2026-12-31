// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Meshes whose pieces and groups are known.

use body::Mesh;
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// A closed mesh of flat faces; each face is a list of points, counter-clockwise from outside, cut into a fan.
pub fn faces(points: Vec<Vec3>, faces: &[Vec<u32>]) -> Mesh {
    let mut mesh = Mesh { points, ..Mesh::default() };
    for (number, face) in (0..).zip(faces) {
        for pair in face[1..].windows(2) {
            mesh.triangles.push([face[0], pair[0], pair[1]]);
            mesh.surfaces.push(number);
        }
    }
    mesh
}

/// A block between two corners.
pub fn block(low: Vec3, high: Vec3) -> Mesh {
    let corner = |i: u32| {
        let pick = |bit: u32, a: f64, b: f64| if i & bit == 0 { a } else { b };
        Vec3::new(pick(1, low.x, high.x), pick(2, low.y, high.y), pick(4, low.z, high.z))
    };
    let sides = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    faces((0..8).map(corner).collect(), &sides.map(|side| side.to_vec()))
}

/// An upright prism with n sides around the origin.
pub fn prism(n: u32, radius: f64, height: f64) -> Mesh {
    let ring = |z: f64| {
        (0..n).map(move |i| {
            let (sin, cos) = (TAU * f64::from(i) / f64::from(n)).sin_cos();
            Vec3::new(radius * cos, radius * sin, z)
        })
    };
    let mut sides = vec![(0..n).rev().collect(), (n..2 * n).collect()];
    sides.extend((0..n).map(|i| vec![i, (i + 1) % n, (i + 1) % n + n, i + n]));
    faces(ring(0.0).chain(ring(height)).collect(), &sides)
}

/// A ball of `n` times `2 n` patches, with its poles on z.
pub fn ball(centre: Vec3, radius: f64, n: u32) -> Mesh {
    let mut points = vec![centre + Vec3::Z * radius];
    for i in 1..n {
        let (sin, cos) = (PI * f64::from(i) / f64::from(n)).sin_cos();
        points.extend((0..2 * n).map(|j| {
            let (y, x) = (PI * f64::from(j) / f64::from(n)).sin_cos();
            centre + Vec3::new(sin * x, sin * y, cos) * radius
        }));
    }
    points.push(centre - Vec3::Z * radius);
    let at = |i: u32, j: u32| 1 + (i - 1) * 2 * n + j % (2 * n);
    let last = points.len() as u32 - 1;
    let mut sides = Vec::new();
    for j in 0..2 * n {
        sides.push(vec![0, at(1, j), at(1, j + 1)]);
        sides.push(vec![last, at(n - 1, j + 1), at(n - 1, j)]);
        sides.extend((1..n - 1).map(|i| vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]));
    }
    faces(points, &sides)
}

/// Several meshes as one, each with points of its own.
pub fn beside(meshes: &[&Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for mesh in meshes {
        let first = all.points.len() as u32;
        all.points.extend_from_slice(&mesh.points);
        all.triangles.extend(mesh.triangles.iter().map(|t| t.map(|i| i + first)));
        all.surfaces.extend_from_slice(&mesh.surfaces);
    }
    all
}

/// The mesh turned inside out, as the skin of a cavity.
pub fn turned(mesh: &Mesh) -> Mesh {
    Mesh { triangles: mesh.triangles.iter().map(|&[a, b, c]| [a, c, b]).collect(), ..mesh.clone() }
}

/// The same mesh with one number for all points in one place.
pub fn welded(mesh: &Mesh) -> Mesh {
    let mut points: Vec<Vec3> = Vec::new();
    let mut number = |p: Vec3| {
        let known = points.iter().position(|&q| q == p);
        known.unwrap_or_else(|| {
            points.push(p);
            points.len() - 1
        }) as u32
    };
    let numbers: Vec<u32> = mesh.points.iter().map(|&p| number(p)).collect();
    let triangles = mesh.triangles.iter().map(|t| t.map(|i| numbers[i as usize])).collect();
    Mesh { points, triangles, surfaces: mesh.surfaces.clone() }
}

fn corners(mesh: &Mesh, t: &[u32; 3]) -> [Vec3; 3] {
    t.map(|i| mesh.points[i as usize])
}

pub fn volume(mesh: &Mesh) -> f64 {
    let six = |t: &[u32; 3]| {
        let [a, b, c] = corners(mesh, t);
        a.dot(b.cross(c))
    };
    mesh.triangles.iter().map(six).sum::<f64>() / 6.0
}

pub fn area(mesh: &Mesh) -> f64 {
    let two = |t: &[u32; 3]| {
        let [a, b, c] = corners(mesh, t);
        (b - a).cross(c - a).length()
    };
    mesh.triangles.iter().map(two).sum::<f64>() / 2.0
}

/// Every triangle is in exactly one group, the numbers rise, and the groups follow their lowest triangles.
pub fn is_whole(mesh: &Mesh, groups: &[Vec<u32>]) {
    let mut all = groups.concat();
    all.sort_unstable();
    assert!(all.iter().copied().eq(0..mesh.triangles.len() as u32), "each triangle once");
    assert!(groups.iter().all(|group| group.windows(2).all(|pair| pair[0] < pair[1])));
    assert!(groups.windows(2).all(|pair| pair[0][0] < pair[1][0]));
}
