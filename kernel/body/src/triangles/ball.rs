// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The nets of a whole ball: twenty triangles of an icosahedron or six sides of a cube, divided evenly and thrown onto it.

use super::part::{OWN, Part, Spot};
use super::refine::Wanted;
use super::wanted::size;
use super::work::pieces;
use geom::Frame;
use num::Vec3;
use std::f64::consts::TAU;

/// A ball without borders from the twenty triangles of an icosahedron, each divided in `steps` rows.
pub(super) fn ball(frame: &Frame, radius: f64, steps: usize, threads: usize) -> Part {
    let golden = (1.0 + 5f64.sqrt()) * 0.5;
    let mut corners = Vec::with_capacity(12);
    for (a, b) in [(-1.0, golden), (1.0, golden), (-1.0, -golden), (1.0, -golden)] {
        corners.extend([Vec3::new(a, b, 0.0), Vec3::new(0.0, a, b), Vec3::new(b, 0.0, a)]);
    }
    // Three corners two apart are a triangle
    let mut faces: Vec<[usize; 3]> = Vec::with_capacity(20);
    let near = |a: usize, b: usize| (size(corners[a] - corners[b]) - 2.0).abs() < 1e-9;
    for a in 0..12 {
        for b in a + 1..12 {
            for c in b + 1..12 {
                if near(a, b) && near(b, c) && near(a, c) {
                    let out = (corners[b] - corners[a]).cross(corners[c] - corners[a]).dot(corners[a]) > 0.0;
                    faces.push(if out { [a, b, c] } else { [a, c, b] });
                }
            }
        }
    }
    let unit = |p: Vec3| p * (1.0 / size(p));
    let corners: Vec<Vec3> = corners.into_iter().map(unit).collect();
    // Between two directions in equal angles
    let between = |a: Vec3, b: Vec3, part: f64| {
        let angle = size(a.cross(b)).atan2(a.dot(b));
        let sin = angle.sin();
        if sin < 1e-12 { a } else { a * (((1.0 - part) * angle).sin() / sin) + b * ((part * angle).sin() / sin) }
    };
    patches(frame, radius, steps, threads, &corners, &faces, &|corners, i, j| {
        // Along each of the three sides, and the middle of what they say
        let n = steps as f64;
        let [a, b, c] = corners;
        let (x, y) = (i as f64 / n, j as f64 / n);
        let z = 1.0 - x - y;
        let mut sum = Vec3::ZERO;
        for (p, q, r, x, y) in [(a, b, c, x, y), (b, c, a, y, z), (c, a, b, z, x)] {
            // q has the part x, r the part y, and p what is left
            if 1.0 - y > 1e-12 {
                let along = between(p, q, x / (1.0 - y));
                sum = sum + between(along, r, y) * (1.0 - y);
            }
        }
        unit(sum)
    })
}

/// Triangles that share their sides, each divided evenly, thrown onto a ball.
fn patches(
    frame: &Frame,
    radius: f64,
    steps: usize,
    threads: usize,
    corners: &[Vec3],
    faces: &[[usize; 3]],
    place: &(dyn Fn([Vec3; 3], usize, usize) -> Vec3 + Sync),
) -> Part {
    let mut part = Part::default();
    // Points on the corners, then on the sides, then inside: each once
    let mut sides: Vec<[usize; 2]> = Vec::new();
    for face in faces {
        for k in 0..3 {
            let (a, b) = (face[k], face[(k + 1) % 3]);
            if a < b {
                sides.push([a, b]);
            }
        }
    }
    let inner = steps.saturating_sub(1);
    let in_face = if steps > 2 { (steps - 1) * (steps - 2) / 2 } else { 0 };
    let on_side = corners.len();
    let inside = on_side + sides.len() * inner;
    let number = |face: usize, i: usize, j: usize| -> u32 {
        let [a, b, c] = faces[face];
        let k = steps - i - j;
        let along = |from: usize, to: usize, step: usize| {
            let (low, high, step) = if from < to { (from, to, step) } else { (to, from, steps - step) };
            let side = sides.iter().position(|side| *side == [low, high]).unwrap_or(0);
            on_side + side * inner + step - 1
        };
        (match (i, j, k) {
            (0, 0, _) => a,
            (_, 0, 0) => b,
            (0, _, 0) => c,
            (_, 0, _) => along(a, b, i),
            (_, _, 0) => along(b, c, j),
            (0, _, _) => along(a, c, j),
            // Row j has steps - 1 - j points inside
            _ => inside + face * in_face + (j - 1) * (steps - 1) - (j - 1) * j / 2 + i - 1,
        }) as u32
    };
    let count = inside + faces.len() * in_face;
    let made = pieces(faces.len(), 1, threads, |range| {
        let mut points = Vec::new();
        let mut triangles = Vec::new();
        for face in range {
            let own = faces[face].map(|i| corners[i]);
            for j in 0..=steps {
                for i in 0..=steps - j {
                    points.push((number(face, i, j), place(own, i, j)));
                    if i + j < steps {
                        triangles.push([number(face, i, j), number(face, i + 1, j), number(face, i, j + 1)]);
                    }
                    if i + j + 1 < steps {
                        triangles.push([number(face, i + 1, j), number(face, i + 1, j + 1), number(face, i, j + 1)]);
                    }
                }
            }
        }
        (points, triangles)
    });
    part.own = vec![Vec3::ZERO; count];
    for (points, triangles) in made {
        for (number, way) in points {
            part.own[number as usize] = frame.origin + frame.vector(way) * radius;
        }
        part.triangles.extend(triangles);
    }
    part.spots = (0..count as u32).map(|i| Spot { point: OWN | i, normal: Vec3::ZERO, at: [0.0; 2] }).collect();
    part
}

/// A ball without borders in four-sided pieces: the six sides of a cube, each in `steps` by `steps`.
pub(super) fn cube(frame: &Frame, radius: f64, steps: usize) -> Part {
    let mut part = Part::default();
    let mut numbers = std::collections::HashMap::new();
    let n = steps as i64;
    let mut number = |at: [i64; 3], part: &mut Part| -> u32 {
        *numbers.entry(at).or_insert_with(|| {
            // Equal angles seen from the middle
            let way = at.map(|x| (std::f64::consts::FRAC_PI_4 * x as f64 / n as f64).tan());
            let way = Vec3::new(way[0], way[1], way[2]);
            part.own.push(frame.origin + frame.vector(way * (1.0 / size(way))) * radius);
            part.own.len() as u32 - 1
        })
    };
    for axis in 0..3 {
        for way in [-1, 1] {
            for i in 0..n {
                for j in 0..n {
                    // From -n to n in steps of two
                    let place = |i: i64, j: i64| {
                        let mut at = [0; 3];
                        at[axis] = way * n;
                        at[(axis + 1) % 3] = 2 * i - n;
                        at[(axis + 2) % 3] = 2 * j - n;
                        at
                    };
                    let mut quad = [place(i, j), place(i + 1, j), place(i + 1, j + 1), place(i, j + 1)];
                    if way < 0 {
                        quad.swap(1, 3);
                    }
                    let quad = quad.map(|at| number(at, &mut part));
                    part.quads.push(quad);
                }
            }
        }
    }
    let count = part.own.len() as u32;
    part.spots = (0..count).map(|i| Spot { point: OWN | i, normal: Vec3::ZERO, at: [0.0; 2] }).collect();
    part
}

/// The steps of a circle around the whole of a ball that hold the limits.
pub(super) fn steps_on_ball(radius: f64, wanted: &Wanted, share: f64) -> f64 {
    let turn = wanted.limits.turn(radius, share, true);
    TAU / turn
}
