// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mesh for the eye: the triangles of a body, made fewer where nobody sees it. The body itself stays as it is.
//!
//! The facets of a body lie 0.002 mm from its surfaces, because everything is worked out on them. For a picture that is
//! far too fine: a ball of 5 mm has 26,000 of them. Here points are taken away one after the other, and the hole around
//! each is closed from one of its neighbours, as long as the new triangles are close enough to the exact surface and to
//! its normals (`thin`). No point is moved, so all that remain lie where they lay, on the exact surface. The points
//! along an edge are chosen first and hold for the faces on both sides, so no gap opens.

mod line;
mod thin;

use crate::faces::tips;
use crate::measure::Net;
use crate::topology::lines_near;
use crate::{Body, Shapes, Topology};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};
use thin::Thin;

/// Stands for "none" where the number of a point, a triangle or a side is expected.
const NONE: u32 = u32::MAX;

/// How far a mesh for the eye may be from the exact surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coarse {
    /// The distance in millimetres. Where a surface bends unevenly, a triangle can be up to half as much farther away.
    pub distance: f64,
    /// The angle between two pieces of an edge, in radians.
    pub angle: f64,
    /// The angle between the normals at two corners of a triangle, in radians. It can be larger than the other one:
    /// light follows the normals, which are exact, but an edge shows its corners.
    pub normals: f64,
}

/// A body for the eye. Its points are some of those that the mesh of the body has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    /// The corners of its triangles. Neighbouring faces have points of their own in the same places.
    pub points: Vec<Seen>,
    /// Three numbers in `points` each, counter-clockwise when seen from outside, face by face.
    pub triangles: Vec<[u32; 3]>,
    /// For every edge of the topology the points along it as numbers in the mesh of the body, from its start to its
    /// end. A closed one ends with the first again. The triangles on both sides run along the same points.
    pub lines: Vec<Vec<u32>>,
    /// How far these triangles and the exact surface can be apart, in millimetres: at most 1.5 times what was allowed.
    pub distance: f64,
}

/// A point of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// Its number in the mesh of the body.
    pub point: u32,
    /// The number of the face in the topology.
    pub face: u32,
    /// The normal of the exact surface, out of the body. At the tip of a cone every triangle has a point with its own.
    pub normal: Vec3,
}

/// The mesh for the eye of a body with this topology. An empty body has an empty one.
///
/// Where the mesh of the body is coarser than `coarse` asks for, it stays as it is. `None` when the topology
/// is an old one. `broken` as for `topology`.
pub fn light(shapes: &Shapes, body: &Body, topology: &Topology, coarse: &Coarse) -> Result<Option<Light>> {
    let Coarse { distance, angle, normals } = *coarse;
    if ![distance, angle, normals].iter().all(|&value| value >= 0.0) {
        let text = format!("light: a distance of {distance} mm and angles of {angle} and {normals}: none below 0");
        return Err(Error::argument(text));
    }
    if body.mesh.triangles.is_empty() {
        return Ok(Some(Light::default()));
    }
    let net = Net::new(shapes, body)?;
    let Some(lines) = lines_near(&net, topology)? else {
        return Ok(None);
    };
    let skin = Skin::new(&net, topology);
    let mut thin = Thin::new(net, skin, &lines, coarse);
    thin.work();
    let lines =
        lines.into_iter().map(|line| line.into_iter().filter(|&point| thin.is_there(point)).collect()).collect();
    Ok(Some(Light { lines, ..thin.finish(shapes, topology) }))
}

/// The points of the faces: a point of the mesh once for each face that it belongs to. Where the surface has no normal,
/// it is zero for now.
struct Skin {
    points: Vec<Seen>,
    /// For each side of the mesh the point where it begins.
    corners: Vec<u32>,
}

impl Skin {
    fn new(net: &Net, topology: &Topology) -> Skin {
        // At the tip of a cone the surface has no normal of its own.
        let tip = |face: u32| match net.ground(face).surface {
            surface @ Surface::Cone { .. } => tips(surface).first().map(|tip| tip.point),
            _ => None,
        };
        let tips: Vec<Option<Vec3>> = (0..net.first.len() as u32).map(tip).collect();
        let mut points: Vec<Seen> = Vec::with_capacity(net.mesh.points.len());
        let mut corners = Vec::with_capacity(net.across.len());
        // The points of the faces at one point of the mesh are a chain: the first, and for each the next.
        let mut first = vec![NONE; net.mesh.points.len()];
        let mut next: Vec<u32> = Vec::with_capacity(net.mesh.points.len());
        for (triangle, &face) in net.mesh.triangles.iter().zip(&net.face_of) {
            for &point in triangle {
                let mut at = first[point as usize];
                while at != NONE && points[at as usize].face != face {
                    at = next[at as usize];
                }
                if at == NONE {
                    at = points.len() as u32;
                    let place = net.point(point);
                    let ground = net.ground(face);
                    let is_tip = tips[face as usize].is_some_and(|tip| (place - tip).length() < DISTANCE);
                    let normal = if is_tip { None } else { ground.normal(&ground.nearest(place)) };
                    let normal = normal.unwrap_or(Vec3::ZERO);
                    let normal = if topology.faces[face as usize].reversed { -normal } else { normal };
                    points.push(Seen { point, face, normal });
                    next.push(first[point as usize]);
                    first[point as usize] = at;
                }
                corners.push(at);
            }
        }
        Skin { points, corners }
    }
}
