// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces for which there is no flat map: they keep the triangles of the body's own mesh, which lie within 0.002 mm, and
//! their edges keep its points.

use super::part::{OWN, Part, Spot};
use super::refine::Wanted;
use super::wanted::size;
use super::{NONE, Work};
use crate::measure::{Ground, Net};
use crate::topology::lines_near;
use num::{Error, Result, Vec3};
use std::collections::{BTreeSet, HashMap};

impl Work<'_> {
    /// Takes the triangles of the body for these faces. The answer names the edges that have other points now.
    pub(super) fn keep(&mut self, faces: &[usize]) -> Result<BTreeSet<u32>> {
        let mut changed = BTreeSet::new();
        self.kept.extend(faces.iter().map(|face| *face as u32));
        for face in faces {
            self.parts[*face] = None;
        }
        let Some(all) = lines_near(&Net::new(self.shapes, self.body)?, self.topology)? else {
            return Err(Error::argument("this is the topology of another body, or the table of shapes has changed"));
        };
        for face in faces {
            for (edge, _) in self.topology.faces[*face].loops.iter().flat_map(|l| &l.edges) {
                if self.pinned.insert(*edge) {
                    let places: Vec<Vec3> =
                        all[*edge as usize].iter().map(|i| self.body.mesh.points[*i as usize]).collect();
                    self.lines.take(*edge as usize, &places);
                    changed.insert(*edge);
                }
            }
        }
        Ok(changed)
    }
}

/// The triangles of the body on a face, between the points that its edges have taken over.
pub(super) fn part(work: &Work, face: usize, wanted: &Wanted) -> Result<Part> {
    let mesh = &work.body.mesh;
    let own = &work.topology.faces[face];
    let Some(all) = lines_near(&Net::new(work.shapes, work.body)?, work.topology)? else {
        return Err(Error::argument("this is the topology of another body, or the table of shapes has changed"));
    };
    let mut numbers: HashMap<u32, u32> = HashMap::new();
    for (edge, _) in own.loops.iter().flat_map(|l| &l.edges) {
        numbers.extend(all[*edge as usize].iter().copied().zip(work.lines.of[*edge as usize].iter().copied()));
    }
    let ground = Ground::new(wanted.surface);
    let mut part = Part::default();
    let mut feet = Vec::new();
    let mut spots: HashMap<u32, u32> = HashMap::new();
    for t in &own.triangles {
        let mut corners = [NONE; 3];
        for (corner, point) in corners.iter_mut().zip(mesh.triangles[*t as usize]) {
            *corner = *spots.entry(point).or_insert_with(|| {
                let place = mesh.points[point as usize];
                let foot = ground.nearest(place);
                feet.push([foot.u, foot.v]);
                let number = numbers.get(&point).copied().unwrap_or_else(|| {
                    part.own.push(place);
                    OWN | (part.own.len() as u32 - 1)
                });
                let normal = ground.normal(&foot).unwrap_or(Vec3::ZERO);
                part.spots.push(Spot { point: number, normal, at: [foot.u, foot.v] });
                part.spots.len() as u32 - 1
            });
        }
        if own.reversed {
            corners.swap(1, 2);
        }
        part.triangles.push(corners);
    }
    // They are as they are: what asks for more cannot be had
    let limits = &wanted.limits;
    let (mut longest, mut turn): (f64, f64) = (0.0, 0.0);
    for t in &part.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            longest = longest.max(size(part.place(&work.lines.points, b) - part.place(&work.lines.points, a)));
            let [a, b] = [a, b].map(|i| part.spots[i as usize].normal);
            turn = turn.max(size(a.cross(b)).atan2(a.dot(b)));
        }
    }
    if longest > limits.longest || turn > limits.angle || limits.distance < geom::DISTANCE {
        let what = format!("face {face} finer than the mesh of its body, because it has no flat map,");
        return Err(Error::missing(&what, "body"));
    }
    part.seat(wanted.surface, &feet, wanted.fineness.threads);
    Ok(part)
}
