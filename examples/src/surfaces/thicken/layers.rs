// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A sheet of flat faces, and the volume of its wall worked out without the kernel, for the proofs.

use crate::draw::line;
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    file::faces::Piece,
    surface::{Surface, stitch_pieces},
};

/// The corners of one face, counter-clockwise as seen from its front.
pub(super) type Face = Vec<Vec3>;

/// Sews flat faces to one surface body.
pub(super) fn sheet(shapes: &mut Shapes, faces: &[Face]) -> Result<Body> {
    let mut pieces = Vec::new();
    for c in faces {
        let normal = normal(c)?;
        let frame = Frame::new(c[0], normal, c[1] - c[0]).ok_or_else(|| Error::broken("a flat face"))?;
        let sides = (0..c.len()).map(|k| line(c[k], c[(k + 1) % c.len()])).collect::<Result<Vec<_>>>()?;
        pieces.push(Piece { surface: Surface::Plane { frame }, borders: vec![sides] });
    }
    let mut bodies = stitch_pieces(shapes, &pieces, 1e-6, false)?.bodies;
    if bodies.len() != 1 {
        return Err(Error::broken("faces that do not hang together"));
    }
    Ok(bodies.swap_remove(0))
}

/// The sides of all faces that no second face shares.
pub(super) fn free_sides(faces: &[Face]) -> Vec<(Vec3, Vec3)> {
    let all = faces.iter().flat_map(|c| (0..c.len()).map(move |k| (c[k], c[(k + 1) % c.len()])));
    all.filter(|(a, b)| !faces.iter().any(|c| has_side(c, *b, *a))).collect()
}

/// The volume of the wall between the heights `low` and `high` over the sheet, layer by layer. Each layer is the sheet
/// with every corner moved; its area is a polynomial of the second degree in the height, so the rule of Simpson is
/// exact.
pub(super) fn wall_volume(faces: &[Face], low: f64, high: f64) -> Result<f64> {
    let mut volume = 0.0;
    for (s, weight) in [(low, 1.0), ((low + high) / 2.0, 4.0), (high, 1.0)] {
        for face in faces {
            let n = normal(face)?;
            let moved = face.iter().map(|&p| corner(faces, p, s)).collect::<Result<Vec<_>>>()?;
            let twice = (0..moved.len()).fold(Vec3::ZERO, |sum, i| sum + moved[i].cross(moved[(i + 1) % moved.len()]));
            volume += weight * twice.dot(n) / 2.0;
        }
    }
    Ok(volume * (high - low) / 6.0)
}

fn normal(c: &[Vec3]) -> Result<Vec3> {
    let twice = (0..c.len()).fold(Vec3::ZERO, |sum, i| sum + (c[i] - c[0]).cross(c[(i + 1) % c.len()] - c[0]));
    twice.unit().ok_or_else(|| Error::broken("a flat face"))
}

fn same(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-6
}

fn has_side(face: &[Vec3], a: Vec3, b: Vec3) -> bool {
    (0..face.len()).any(|k| same(face[k], a) && same(face[(k + 1) % face.len()], b))
}

/// Where the corner `at` lies at the height `s`.
fn corner(faces: &[Face], at: Vec3, s: f64) -> Result<Vec3> {
    let here: Vec<&Face> = faces.iter().filter(|c| c.iter().any(|&p| same(p, at))).collect();
    let normals = here.iter().map(|c| normal(c)).collect::<Result<Vec<_>>>()?;
    // The two neighbours of the corner in a face.
    let beside = |c: &Face| {
        let k = c.iter().position(|&p| same(p, at)).unwrap_or(0);
        [c[(k + c.len() - 1) % c.len()], c[(k + 1) % c.len()]]
    };
    let shared =
        |i: usize, p: Vec3| here.iter().enumerate().any(|(j, c)| j != i && beside(c).iter().any(|&q| same(p, q)));
    let open = here.iter().enumerate().any(|(i, c)| beside(c).iter().any(|&p| !shared(i, p)));
    if here.len() == 1 {
        return Ok(at + normals[0] * s);
    }
    if !open {
        // All round closed: three of the moved planes cross there.
        let [a, b, c] = [normals[0], normals[1], normals[2]];
        let d = (b.cross(c) + c.cross(a) + a.cross(b)) * (s / a.dot(b.cross(c)));
        return Ok(at + d);
    }
    // Two faces with a fold that ends at the free border. Each rim stands square to its face; the corner is the
    // middle between where the two meet the moved fold.
    let fold = beside(here[0]).into_iter().find(|&p| shared(0, p)).ok_or_else(|| Error::broken("a fold"))?;
    let along = (fold - at).unit().ok_or_else(|| Error::broken("a fold"))?;
    let start = (normals[0] + normals[1]) * (s / (1.0 + normals[0].dot(normals[1])));
    let mut shift = 0.0;
    for (i, c) in here.iter().enumerate() {
        let free = beside(c).into_iter().find(|&p| !shared(i, p)).ok_or_else(|| Error::broken("a free side"))?;
        // In the plane of the face and square to the free side.
        let square = normals[i].cross(free - at);
        shift -= start.dot(square) / along.dot(square) / 2.0;
    }
    Ok(at + start + along * shift)
}
