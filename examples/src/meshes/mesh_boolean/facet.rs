// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies of flat facets, which all designs about triangle meshes need: skins between rings of points, rough balls,
//! prisms, and some triangles of a body alone.

use crate::draw::together;
use echoes_kernel::{
    Body, Frame, Matrix, Mesh, Result, Shapes, Vec3, moved,
    split::{Knife, split},
    surface::sew,
};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// The corners of a regular polygon in a level plane, counter-clockwise seen from above.
pub(in crate::meshes) fn ngon(centre: Vec3, radius: f64, sides: u32, phase: f64) -> Vec<Vec3> {
    let corner = |i: u32| {
        let turn = phase + TAU * f64::from(i) / f64::from(sides);
        centre + Vec3::new(turn.cos(), turn.sin(), 0.0) * radius
    };
    (0..sides).map(corner).collect()
}

/// A closed skin over rings of points that follow each other upwards: two triangles between neighbouring points. A ring
/// of one point is a tip. The first and the last ring, when they are not tips, are closed by one flat face each.
pub(in crate::meshes) fn rings(shapes: &mut Shapes, rings: &[Vec<Vec3>]) -> Result<Body> {
    let mut faces: Vec<Vec<Vec<Vec3>>> = Vec::new();
    for pair in rings.windows(2) {
        let (low, high) = (&pair[0], &pair[1]);
        let count = low.len().max(high.len());
        for i in 0..count {
            let j = (i + 1) % count;
            if low.len() == 1 {
                faces.push(vec![vec![low[0], high[j], high[i]]]);
            } else if high.len() == 1 {
                faces.push(vec![vec![low[i], low[j], high[0]]]);
            } else {
                faces.push(vec![vec![low[i], low[j], high[j]]]);
                faces.push(vec![vec![low[i], high[j], high[i]]]);
            }
        }
    }
    if let Some(first) = rings.first().filter(|ring| ring.len() > 2) {
        faces.push(vec![first.iter().rev().copied().collect()]);
    }
    if let Some(last) = rings.last().filter(|ring| ring.len() > 2) {
        faces.push(vec![last.clone()]);
    }
    sew(shapes, &faces)
}

/// An outline, counter-clockwise seen from the side to which `along` points, pushed by that way.
pub(in crate::meshes) fn prism(shapes: &mut Shapes, outline: &[Vec3], along: Vec3) -> Result<Body> {
    rings(shapes, &[outline.to_vec(), outline.iter().map(|p| *p + along).collect()])
}

/// A box by its two opposite corners, as flat facets.
pub(in crate::meshes) fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let outline =
        [low, Vec3::new(high.x, low.y, low.z), Vec3::new(high.x, high.y, low.z), Vec3::new(low.x, high.y, low.z)];
    prism(shapes, &outline, Vec3::Z * (high.z - low.z))
}

/// A ball of triangles: an icosahedron whose triangles are cut into four, `level` times. `radius` gives the distance
/// from the centre in each direction, so that rough stones and land with hills come out.
pub(in crate::meshes) fn ball(
    shapes: &mut Shapes,
    centre: Vec3,
    level: u32,
    radius: impl Fn(Vec3) -> f64,
) -> Result<Body> {
    let g = (1.0 + 5.0f64.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [-1.0, 1.0]
        .iter()
        .flat_map(|&a| {
            [-g, g].into_iter().flat_map(move |b| [Vec3::new(0.0, a, b), Vec3::new(a, b, 0.0), Vec3::new(b, 0.0, a)])
        })
        .filter_map(Vec3::unit)
        .collect();
    // The faces of the icosahedron are the triples of neighbours, turned so that they look outwards.
    let near = 1.1;
    let count = points.len();
    let mut triangles = Vec::new();
    for a in 0..count {
        for b in a + 1..count {
            for c in b + 1..count {
                let [p, q, r] = [points[a], points[b], points[c]];
                if (p - q).length() < near && (q - r).length() < near && (r - p).length() < near {
                    let out = (q - p).cross(r - p).dot(p) > 0.0;
                    triangles.push(if out { [a, b, c] } else { [a, c, b] });
                }
            }
        }
    }
    for _ in 0..level {
        let mut middles = BTreeMap::new();
        let mut finer = Vec::new();
        for t in &triangles {
            let [ab, bc, ca] = [0, 1, 2].map(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    points.push((points[a] + points[b]).unit().unwrap_or(Vec3::Z));
                    points.len() - 1
                })
            });
            finer.extend([[t[0], ab, ca], [ab, t[1], bc], [ca, bc, t[2]], [ab, bc, ca]]);
        }
        triangles = finer;
    }
    let out: Vec<Vec3> = points.iter().map(|way| centre + *way * radius(*way)).collect();
    let faces: Vec<_> = triangles.iter().map(|t| vec![t.map(|i| out[i]).to_vec()]).collect();
    sew(shapes, &faces)
}

/// The triangles of a body that fit a rule on their middle and the direction in which they look, as a surface body.
pub(in crate::meshes) fn painted(body: &Body, keep: impl Fn(Vec3, Vec3) -> bool) -> Body {
    let mut mesh = Mesh::default();
    let mut numbers = BTreeMap::new();
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let [a, b, c] = triangle.map(|i| body.mesh.points[i as usize]);
        let out = (b - a).cross(c - a).unit().unwrap_or(Vec3::Z);
        if !keep((a + b + c) / 3.0, out) {
            continue;
        }
        let own = triangle.map(|i| {
            *numbers.entry(i).or_insert_with(|| {
                mesh.points.push(body.mesh.points[i as usize]);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(own);
        mesh.surfaces.push(*surface);
    }
    Body { mesh, solid: false }
}

/// The body shifted.
pub(in crate::meshes) fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}

/// The two closed halves of a body cut by the x-y plane of a frame: what lies behind it, and what lies in front.
pub(in crate::meshes) fn halves(shapes: &mut Shapes, body: &Body, plane: &Frame) -> Result<[Body; 2]> {
    let (front, back): (Vec<Body>, Vec<Body>) =
        split(shapes, body, Knife::Plane(plane))?.into_iter().partition(|part| {
            let sum = part.mesh.points.iter().fold(Vec3::ZERO, |sum, p| sum + *p);
            plane.local(sum * (1.0 / part.mesh.points.len() as f64)).z > 0.0
        });
    Ok([together(&back)?, together(&front)?])
}
