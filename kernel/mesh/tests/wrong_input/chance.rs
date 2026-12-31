// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values, drawn with fixed random numbers. Whatever comes back as an answer is sound.

use crate::cube;
use body::Mesh;
use mesh::repair::{Holes, Repair, repair};
use mesh::unclean::{self, Inside};
use num::Vec3;

/// A small generator of its own (xorshift), so that every run draws the same.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn of(&mut self, list: &[f64]) -> f64 {
        list[self.below(list.len())]
    }
}

const COORDINATES: [f64; 10] = [0.0, 10.0, 5.0, -3.0, 1e-9, 9.999999, 25.0, f64::NAN, f64::INFINITY, 1e300];
const LENGTHS: [f64; 7] = [0.0, 1e-5, 1e-3, 0.5, -1.0, f64::NAN, 1e-300];

/// A cube with up to three faults drawn: a corner moved, a triangle gone, turned, doubled or naming another point.
fn spoiled(draw: &mut Numbers) -> Mesh {
    let mut mesh = cube();
    for _ in 0..draw.below(4) {
        let t = draw.below(mesh.triangles.len());
        match draw.below(5) {
            0 => {
                let p = draw.below(8);
                mesh.points[p] = Vec3::new(draw.of(&COORDINATES), draw.of(&COORDINATES), draw.of(&COORDINATES));
            }
            1 if mesh.triangles.len() > 1 => {
                mesh.triangles.remove(t);
                mesh.surfaces.remove(t);
            }
            2 => mesh.triangles[t].swap(1, 2),
            3 => {
                let again = mesh.triangles[t];
                mesh.triangles.push(again);
                mesh.surfaces.push(0);
            }
            _ => mesh.triangles[t][draw.below(3)] = draw.below(10) as u32,
        }
    }
    mesh
}

#[test]
fn what_comes_back_is_sound() {
    let mut draw = Numbers(0x9e37_79b9_7f4a_7c15);
    let (mut answers, mut errors) = (0, 0);
    for round in 0..200 {
        let bad = spoiled(&mut draw);
        let found = if round % 2 == 0 {
            let how = Repair {
                near: draw.of(&LENGTHS),
                gap: draw.of(&LENGTHS),
                thin: draw.of(&LENGTHS),
                holes: [Holes::Flat, Holes::Smooth][draw.below(2)],
                ..Repair::default()
            };
            repair(&bad, &how).map(|(mesh, report)| (mesh, report.left.is_empty()))
        } else {
            unclean::join(&[&bad, &cube()], Inside::Positive).map(|mesh| (mesh, true))
        };
        match found {
            Ok((mesh, is_closed)) => {
                answers += 1;
                assert!(mesh.points.iter().all(|p| p.is_finite()), "round {round}");
                assert_eq!(mesh.triangles.len(), mesh.surfaces.len(), "round {round}");
                if is_closed && !mesh.triangles.is_empty() {
                    mesh.check().unwrap_or_else(|why| panic!("round {round}: {why}"));
                }
            }
            Err(error) => {
                errors += 1;
                assert!(!error.text.is_empty(), "round {round}");
            }
        }
    }
    assert!(answers > 20 && errors > 20, "{answers} answers, {errors} errors");
}
