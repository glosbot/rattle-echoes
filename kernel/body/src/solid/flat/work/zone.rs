// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the exact surfaces decide: the triangles around the wrong ones, as far as two skins can cross.

use super::super::SAME_WAY;
use super::super::piece::{Fans, Mark, Piece};
use super::super::skins::{Skins, Spot};
use super::{Seen, Work};
use crate::Mesh;
use std::collections::BTreeSet;

impl<'a> Work<'a> {
    /// Begins at some triangles and goes on as far as two skins can cross.
    pub fn new(skins: Skins<'a>, whole: &'a Mesh, wrong: &[u32]) -> Work<'a> {
        let fans = Fans::new(whole);
        let mut zone = vec![false; whole.triangles.len()];
        wrong.iter().for_each(|&t| zone[t as usize] = true);
        let (mut seen, mut open) = (vec![Seen::Not; whole.points.len()], wrong.to_vec());
        while let Some(t) = open.pop() {
            for corner in whole.triangles[t as usize] {
                if !matches!(seen[corner as usize], Seen::Not) {
                    continue;
                }
                let Some(spot) = spot(&skins, whole, fans.around(corner), corner, t) else {
                    seen[corner as usize] = Seen::Unclear;
                    continue;
                };
                // An edge that one body had before belongs to it, however well its place is known
                if spot.met {
                    for &other in fans.around(corner) {
                        if !zone[other as usize] && spot.near.contains(&whole.surfaces[other as usize]) {
                            zone[other as usize] = true;
                            open.push(other);
                        }
                    }
                }
                seen[corner as usize] = Seen::Clear(Box::new(spot));
            }
        }
        let piece = Piece::of(whole, &fans, (0..whole.triangles.len() as u32).filter(|&t| zone[t as usize]));
        let mark = |&from: &u32| Mark { clear: zone[from as usize], from };
        Work {
            skins,
            whole,
            mesh: piece.mesh.clone(),
            seen: piece.points.iter().map(|&point| seen[point as usize].clone()).collect(),
            marks: piece.triangles.iter().map(mark).collect(),
            piece,
            given_up: BTreeSet::new(),
            level: BTreeSet::new(),
        }
    }
}

/// What lies at a corner of triangle `t`, around which there are these triangles.
fn spot(skins: &Skins, mesh: &Mesh, around: &[u32], corner: u32, t: u32) -> Option<Spot> {
    let p = mesh.points[corner as usize];
    let way = skins.way(p, mesh.surfaces[t as usize])?;
    let others: BTreeSet<u32> = around.iter().map(|&t| mesh.surfaces[t as usize]).collect();
    let steep = |e: &u32| skins.off(*e, p).is_some_and(|(_, normal)| normal.dot(way).abs() < SAME_WAY);
    let steep: Vec<u32> = others.into_iter().filter(steep).collect();
    let spot = skins.spot(p, way, &steep)?;
    Some(Spot { steep: steep.into_iter().collect(), ..spot })
}

#[cfg(test)]
mod tests {
    use super::super::super::crumbs;
    use super::super::super::skins::Part;
    use super::*;
    use crate::exact::{self, Face, Shell};
    use crate::solid::{TOLERANCE, grid::share, join_all};
    use crate::{Body, Shapes, faces, join};
    use geom::{Frame, Surface};
    use num::Vec3;
    use std::f64::consts::TAU;

    const RADIUS: f64 = 0.565;

    fn ball(shapes: &mut Shapes, centre: Vec3) -> Body {
        let surface = Surface::Sphere { frame: Frame { origin: centre, ..Frame::WORLD }, radius: RADIUS };
        let face = Face { name: String::new(), color: None, surface, flipped: false, loops: Vec::new() };
        let shells = vec![Shell { closed: true, faces: vec![0] }];
        faces::body(shapes, &exact::Body { solid: true, shells, faces: vec![face], ..exact::Body::default() }).unwrap()
    }

    fn rod(shapes: &mut Shapes, frame: Frame, length: f64) -> Body {
        let end = Frame { origin: frame.point(Vec3::Z * length), ..frame };
        let bottom = Frame { y: -frame.y, z: -frame.z, ..frame };
        let side = Surface::Cylinder { frame, radius: RADIUS };
        let [side, bottom, top] = [side, Surface::Plane { frame: bottom }, Surface::Plane { frame: end }]
            .map(|surface| shapes.number(surface));
        let mut mesh = Mesh::default();
        let mut add = |corners: [u32; 3], surface: u32| {
            mesh.triangles.push(corners);
            mesh.surfaces.push(surface);
        };
        let sides = 60;
        for i in 0..sides {
            let (sine, cosine) = (TAU * i as f64 / sides as f64).sin_cos();
            let foot = Vec3::new(RADIUS * cosine, RADIUS * sine, 0.0);
            mesh.points.extend([foot, foot + Vec3::Z * length].map(|p| frame.point(p)));
            let [a, b] = [2 * i, 2 * ((i + 1) % sides)];
            add([a, b, b + 1], side);
            add([a, b + 1, a + 1], side);
            if a > 0 && b > 0 {
                add([0, b, a], bottom);
                add([1, a + 1, b + 1], top);
            }
        }
        Body { mesh, solid: true }
    }

    #[test]
    fn a_joint_of_a_wire_leaves_the_joints_before_it_alone() {
        // Straight pieces with a ball at each bend. At bends as small as these the facets cross many times where the next
        // piece begins at a ball. At larger ones, and where a ball closes a piece, the border comes out right by itself
        let mut shapes = Shapes::default();
        let (mut at, mut angle) = (Vec3::ZERO, 0.0f64);
        let mut wire: Option<Body> = None;
        let mut sizes = Vec::new();
        for _ in 0..5 {
            let way = Vec3::new(angle.cos(), angle.sin(), 0.1).unit().unwrap();
            let next = rod(&mut shapes, Frame::around(at, way).unwrap(), 2.0);
            at = at + way * 2.0;
            angle += 0.03;
            for next in [next, ball(&mut shapes, at)] {
                let Some(before) = wire else {
                    wire = Some(next);
                    continue;
                };
                let shared = share(&shapes.surfaces, &[&before.mesh, &next.mesh], TOLERANCE);
                let meshes = [(&before, &shared[0]), (&next, &shared[1])];
                let meshes = meshes.map(|(body, new)| new.as_ref().unwrap_or(&body.mesh));
                let joined = join_all(&shapes.surfaces, &meshes).unwrap();
                let parts: Vec<Part> = meshes.iter().map(|&mesh| Part { mesh, tool: false }).collect();
                let skins = Skins::new(&shapes.surfaces, true);
                let wrong = crumbs::wrong(&skins, &parts, &joined);
                if !wrong.is_empty() {
                    sizes.push(Work::new(skins.with(&parts), &joined, &wrong).zone().count());
                }
                wire = Some(join(&shapes, &[&before, &next]).unwrap());
            }
        }
        // Were the joints before in it, the last one would look at four times as many triangles as the first
        assert!(sizes.len() == 4 && sizes.iter().all(|&size| 2 * size < 3 * sizes[0]), "{sizes:?}");
    }
}
