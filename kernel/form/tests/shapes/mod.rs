// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages built by hand for the tests of the work on the net.

#![allow(dead_code)]

use form::Cage;
use num::Vec3;

/// A cube from -1 to 1: point `i` has the sign of x, y, z in its bits 0, 1, 2. Faces: bottom, top, front, back, left,
/// right.
pub fn cube() -> Cage {
    let at = |i: usize, bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
    let points = (0..8).map(|i| Vec3::new(at(i, 0), at(i, 1), at(i, 2))).collect();
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    Cage::new(points, faces.iter().map(|f| f.to_vec()).collect()).unwrap()
}

/// A flat open sheet of `n` by `m` unit squares from the origin, seen from +z. Point (i, j) has the number
/// `j * (n + 1) + i`, face (i, j) the number `j * n + i`.
pub fn sheet(n: u32, m: u32) -> Cage {
    let points = (0..=m).flat_map(|j| (0..=n).map(move |i| Vec3::new(i.into(), j.into(), 0.0))).collect();
    let p = |i: u32, j: u32| j * (n + 1) + i;
    let faces =
        (0..m).flat_map(|j| (0..n).map(move |i| vec![p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)])).collect();
    Cage::new(points, faces).unwrap()
}

/// A ring of `n` faces around the z axis (radius 4) and `m` around its tube (radius 1). Point (i, j) has the number
/// `j * n + i`.
pub fn torus(n: u32, m: u32) -> Cage {
    let turn = std::f64::consts::TAU;
    let points = (0..m)
        .flat_map(|j| {
            (0..n).map(move |i| {
                let (u, v) = (turn * f64::from(i) / f64::from(n), turn * f64::from(j) / f64::from(m));
                let out = 4.0 + v.cos();
                Vec3::new(out * u.cos(), out * u.sin(), v.sin())
            })
        })
        .collect();
    let p = |i: u32, j: u32| (j % m) * n + i % n;
    let faces =
        (0..m).flat_map(|j| (0..n).map(move |i| vec![p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)])).collect();
    Cage::new(points, faces).unwrap()
}

/// Points minus edges plus faces.
pub fn euler(cage: &Cage) -> i64 {
    cage.points.len() as i64 - cage.edges().len() as i64 + cage.faces.len() as i64
}

/// The volume inside the faces, each cut into triangles from its first corner: exact for flat faces.
pub fn volume(cage: &Cage) -> f64 {
    let at = |i: u32| cage.points[i as usize];
    let of = |f: &Vec<u32>| (2..f.len()).map(|k| at(f[0]).dot(at(f[k - 1]).cross(at(f[k]))) / 6.0).sum::<f64>();
    cage.faces.iter().map(of).sum()
}

/// The area of the faces: exact for flat convex faces and flat faces that are cut into triangles from the first corner
/// without folding.
pub fn area(cage: &Cage) -> f64 {
    let at = |i: u32| cage.points[i as usize];
    let of = |f: &Vec<u32>| {
        let sum = (2..f.len()).fold(Vec3::ZERO, |sum, k| sum + (at(f[k - 1]) - at(f[0])).cross(at(f[k]) - at(f[0])));
        sum.length() / 2.0
    };
    cage.faces.iter().map(of).sum()
}

/// Sound, with this Euler number, open or closed.
pub fn sound(cage: &Cage, number: i64, closed: bool) {
    cage.check().unwrap();
    assert_eq!((euler(cage), cage.is_closed()), (number, closed));
}

pub fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * (1.0 + b.abs()), "{a} is not {b}");
}
