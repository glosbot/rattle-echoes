// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user can get wrong, for every function that the kernel hands on from this crate: a mesh whose numbers lead
//! nowhere or are none, sizes that are zero, negative, no number, huge or tiny, and empty lists. Each is an error that
//! says what is wrong, or a right answer; nothing panics.

mod chance;
mod refused;

use body::Mesh;
use num::Vec3;

/// A closed cube of 10 mm with a corner in the origin.
pub fn cube() -> Mesh {
    let at = |i: u32| Vec3::new(f64::from(i & 1), f64::from((i >> 1) & 1), f64::from((i >> 2) & 1)) * 10.0;
    let sides = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let triangles: Vec<[u32; 3]> = sides.iter().flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]]).collect();
    Mesh { points: (0..8).map(at).collect(), triangles, surfaces: vec![0; 12] }
}
