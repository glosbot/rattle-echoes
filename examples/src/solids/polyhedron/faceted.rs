// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Faces by their corners, and the volume they enclose without the kernel.

use echoes_kernel::Vec3;

/// A face as `sew` takes it: its borders, the outer one first, each a ring of corners.
pub(super) type Face = Vec<Vec<Vec3>>;

/// Twice the area of a ring of corners, along its normal by the right-hand rule.
fn area_vector(ring: &[Vec3]) -> Vec3 {
    let start = ring[0];
    ring.windows(2).fold(Vec3::ZERO, |sum, pair| sum + (pair[0] - start).cross(pair[1] - start))
}

/// The face with its outer border turned so that it looks away from a point inside the body.
pub(super) fn outward(mut face: Face, inside: Vec3) -> Face {
    let middle = face[0].iter().fold(Vec3::ZERO, |sum, p| sum + *p) / face[0].len() as f64;
    if area_vector(&face[0]).dot(middle - inside) < 0.0 {
        face[0].reverse();
    }
    face
}

/// The volume inside closed faces that all look outwards: a pyramid from the origin over every face, less its holes.
pub(super) fn volume(faces: &[Face]) -> f64 {
    let mut six = 0.0;
    for face in faces {
        let outer = area_vector(&face[0]);
        let mut left = outer;
        for hole in &face[1..] {
            let inner = area_vector(hole);
            left = if inner.dot(outer) > 0.0 { left - inner } else { left + inner };
        }
        six += face[0][0].dot(left);
    }
    six / 6.0
}
