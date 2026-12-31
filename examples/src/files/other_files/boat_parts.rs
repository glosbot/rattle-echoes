// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the toy boat as closed triangles.

use echoes_kernel::{Vec3, file::Triangles};
use std::f64::consts::{PI, TAU};

pub(super) type Shape = Triangles;

/// The height of the deck. The water would lie at 0.
pub(super) const DECK: f64 = 32.0;

/// A closed skin over rings with the same number of corners.
fn loft(name: &str, rings: &[Vec<Vec3>]) -> Shape {
    let n = rings[0].len();
    let at = |ring: usize, corner: usize| (ring * n + corner % n) as u32;
    let mut triangles = Vec::new();
    for ring in 1..rings.len() {
        for i in 0..n {
            let [a, b, c, d] = [at(ring - 1, i), at(ring - 1, i + 1), at(ring, i + 1), at(ring, i)];
            triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    let last = rings.len() - 1;
    for i in 1..n - 1 {
        triangles.extend([[at(0, 0), at(0, i + 1), at(0, i)], [at(last, 0), at(last, i), at(last, i + 1)]]);
    }
    closed(name, rings.concat(), triangles)
}

/// The part with its triangles looking outwards.
fn closed(name: &str, points: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Shape {
    let mut shape = Shape { name: name.into(), points, triangles, ..Shape::default() };
    if shape.volume() < 0.0 {
        shape.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    shape
}

/// Ribs of five corners from the stern to the stem, with a flat deck.
pub(super) fn hull(length: f64) -> Shape {
    let ribs = (0..=10).map(|i| {
        let t = f64::from(i) / 10.0;
        let x = length * (t - 0.5);
        // Widest a little behind the middle, the stern half as wide, the stem 2 mm
        let wide = 1.0 + length * 0.16 * ((PI * (0.18 + 0.82 * t)).sin()).powf(0.8);
        let deep = -26.0 * (PI * (0.15 + 0.8 * t)).sin() + 14.0 * t.powi(3);
        let bilge = deep + (DECK - deep) * 0.38;
        let corner = |y: f64, z: f64| Vec3::new(x, y, z);
        vec![
            corner(wide, DECK),
            corner(-wide, DECK),
            corner(-0.78 * wide, bilge),
            corner(0.0, deep),
            corner(0.78 * wide, bilge),
        ]
    });
    loft("hull", &ribs.collect::<Vec<_>>())
}

/// A fin with sharp ends that reaches up into the hull.
pub(super) fn fin(length: f64) -> Shape {
    let ring = |z: f64, from: f64, to: f64, thick: f64| {
        let middle = 0.6 * to + 0.4 * from;
        [(from, 0.5), (middle, thick), (to, 0.5)]
            .iter()
            .map(|&(x, y)| Vec3::new(x * length, -y, z))
            .chain([(to, 0.5), (middle, thick), (from, 0.5)].iter().map(|&(x, y)| Vec3::new(x * length, y, z)))
            .collect::<Vec<_>>()
    };
    loft("fin", &[ring(-62.0, -0.12, 0.05, 5.0), ring(-8.0, -0.1, 0.16, 3.0)])
}

/// A bar with twelve sides between two points, with a radius at each end.
fn bar(name: &str, from: Vec3, to: Vec3, radii: [f64; 2], side: Vec3) -> Shape {
    let way = to - from;
    let up = way.cross(side) * (1.0 / way.length());
    let ring = |centre: Vec3, radius: f64| {
        let corner = move |i: u32| {
            let turn = TAU * f64::from(i) / 12.0;
            centre + (side * turn.cos() + up * turn.sin()) * radius
        };
        (0..12).map(corner).collect::<Vec<_>>()
    };
    loft(name, &[ring(from, radii[0]), ring(to, radii[1])])
}

pub(super) fn mast(foot: Vec3, high: f64) -> Shape {
    bar("mast", foot, foot + Vec3::Z * high, [4.0, 2.5], Vec3::X)
}

pub(super) fn boom(from: Vec3, to: Vec3) -> Shape {
    bar("boom", from, to, [2.4, 1.8], Vec3::Y)
}

/// A box on deck whose walls lean inwards and whose corners and upper edges are cut off.
pub(super) fn cabin(name: &str, [from, to]: [f64; 2], half: f64, high: f64) -> Shape {
    let bevel = 0.25 * half.min(high);
    let ring = |inwards: f64, z: f64| {
        let (a, b, w, c) = (from + inwards, to - inwards, half - inwards, bevel);
        [(a + c, -w), (b - c, -w), (b, c - w), (b, w - c), (b - c, w), (a + c, w), (a, w - c), (a, c - w)]
            .map(|(x, y)| Vec3::new(x, y, z))
            .to_vec()
    };
    loft(name, &[ring(0.0, DECK), ring(0.12 * half, DECK + high - bevel), ring(0.12 * half + bevel, DECK + high)])
}

/// A pennant at the top of the mast.
pub(super) fn flag(at: Vec3) -> Shape {
    let ring = |y: f64| [(0.0, 0.0), (-34.0, 9.0), (0.0, 18.0)].map(|(x, z)| at + Vec3::new(x, y, z)).to_vec();
    loft("pennant", &[ring(0.8), ring(-0.8)])
}

/// A sail between its lower front corner, its top and its lower back corner, blown out sideways.
pub(super) fn sail(name: &str, [tack, head, clew]: [Vec3; 3], belly: f64) -> Shape {
    let (rows, columns) = (9, 8);
    let point = |row: u32, column: u32| {
        // The top is cut off, so that no triangle gets as thin as a needle
        let (up, back) = (0.95 * f64::from(row) / f64::from(rows), f64::from(column) / f64::from(columns));
        let (front, rear) = (tack + (head - tack) * up, clew + (head - clew) * up);
        front + (rear - front) * back
            - Vec3::Y * (belly * (PI * back).sin() * (1.0 - up * up) * (0.35 + 0.65 * up).min(1.0))
    };
    let side = |y: f64| -> Vec<Vec3> {
        (0..=rows).flat_map(|r| (0..=columns).map(move |c| (r, c))).map(|(r, c)| point(r, c) + Vec3::Y * y).collect()
    };
    let at = |row: u32, column: u32| row * (columns + 1) + column;
    let half = (rows + 1) * (columns + 1);
    let mut triangles = Vec::new();
    for r in 0..rows {
        for c in 0..columns {
            let [i, j, k, l] = [at(r, c), at(r, c + 1), at(r + 1, c + 1), at(r + 1, c)];
            triangles.extend([[i, j, k], [i, k, l], [half + i, half + k, half + j], [half + i, half + l, half + k]]);
        }
    }
    let lower = (0..columns).map(|c| at(0, c));
    let rear = (0..rows).map(|r| at(r, columns));
    let upper = (1..=columns).rev().map(|c| at(rows, c));
    let front = (1..=rows).rev().map(|r| at(r, 0));
    let rim: Vec<u32> = lower.chain(rear).chain(upper).chain(front).collect();
    for (i, &a) in rim.iter().enumerate() {
        let b = rim[(i + 1) % rim.len()];
        triangles.extend([[b, a, half + a], [b, half + a, half + b]]);
    }
    closed(name, [side(-0.8), side(0.8)].concat(), triangles)
}
