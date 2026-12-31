// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ends of bevels in corners that are more than an edge between two faces and one face across.

use super::corner::{Around, End, Stop};
use super::cut::Cut;
use super::path::Path;
use super::site::{Sight, Site};
use super::tips::{AIR, meeting};
use super::{SAME, agree, missing};
use crate::BevelCorner;
use body::{Mesh, Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// How such an end is made.
pub(super) enum Loose {
    /// The edge goes on smoothly without a bevel. There the bevel ends square to it, and leaves a flat step.
    Step,
    /// Like the ends that `corner` knows.
    At(Stop),
}

/// An edge at a corner, seen from there.
struct Leg {
    edge: u32,
    away: Vec3,
    sight: Sight,
}

impl Around {
    /// The end of a bevel at this corner, if it is one of those that are made here. Chosen: beyond a corner whose edges
    /// all are outer ones the bevel goes on into the air; and where the edge goes on as an inner one, beside a part of
    /// the body that rises there, the bevel ends in the wall of that part.
    pub fn loose(
        &self,
        shapes: &Shapes,
        topology: &Topology,
        sites: &[Site],
        (number, end): End,
    ) -> Result<Option<Loose>> {
        let site = &sites[number];
        let others = self.edges.iter().filter(|edge| **edge != site.edge);
        let legs = others.map(|edge| self.leg(shapes, topology, *edge)).collect::<Result<Vec<Leg>>>()?;
        let taken = |leg: &Leg| sites.iter().any(|other| other.edge == leg.edge);
        let ahead = legs.iter().find(|leg| !taken(leg) && !leg.sight.smooth() && agree(site.away(end), -leg.away));
        let out = [0, 1].map(|side| site.out_at(end, side));
        if let Some(leg) = ahead.filter(|leg| leg.sight.outer() == site.outer) {
            let same = |a: usize, b: usize| agree(out[0], leg.sight.out[a]) && agree(out[1], leg.sight.out[b]);
            return Ok((same(0, 1) || same(1, 0)).then_some(Loose::Step));
        }
        let mut faces: BTreeSet<u32> =
            self.edges.iter().flat_map(|edge| &topology.edges[*edge as usize].faces).copied().collect();
        let flat = |face: &u32| {
            let surface = topology.faces[*face as usize].surface;
            matches!(shapes.surfaces[surface as usize], Surface::Plane { .. })
        };
        if let Some(leg) = ahead {
            let beside = &topology.edges[leg.edge as usize].faces;
            let shared = site.faces.iter().filter(|face| beside.contains(face)).count();
            if (faces.len(), self.edges.len(), shared) != (4, 4, 1) {
                return Ok(None);
            }
            faces.retain(|face| !site.faces.contains(face) && !beside.contains(face));
            let round = |face: &u32| {
                let surface = topology.faces[*face as usize].surface;
                matches!(shapes.surfaces[surface as usize], Surface::Cylinder { .. } | Surface::Cone { .. })
            };
            return Ok(faces
                .pop_first()
                .filter(|face| flat(face) || round(face))
                .map(|face| Loose::At(if flat(&face) { Stop::Face(face) } else { Stop::Wall(face) })));
        }
        let sharp = site.outer && legs.iter().all(|leg| leg.sight.outer() && !leg.sight.smooth());
        let straight = matches!(site.path, Path::Line(_)) && faces.iter().all(flat);
        let first = faces.iter().find(|face| !site.faces.contains(face)).copied();
        Ok(first.filter(|_| legs.len() > 2 && sharp && straight).map(|face| Loose::At(Stop::Through(face))))
    }

    fn leg(&self, shapes: &Shapes, topology: &Topology, edge: u32) -> Result<Leg> {
        let known = &topology.edges[edge as usize];
        let first = known.corners.is_some_and(|pair| pair[0] == self.corner);
        let at = if first { known.curve.start } else { known.curve.end };
        let along = known.curve.curve.tangent(at).ok_or_else(|| Error::broken("an edge stands still"))?;
        let away = if first == (known.curve.end >= known.curve.start) { along } else { -along };
        Ok(Leg { edge, away, sight: Sight::new(shapes, topology, edge, at)? })
    }

    /// All edges of a corner of four or more, if each of them has a bevel.
    pub fn all(&self, sites: &[Site]) -> Option<Vec<End>> {
        let of = |edge: &u32| {
            let number = sites.iter().position(|site| site.edge == *edge)?;
            Some((number, sites[number].end_at(self.corner)?))
        };
        let ends = self.edges.iter().map(of).collect::<Option<Vec<End>>>()?;
        (ends.len() > 3).then_some(ends)
    }
}

/// The tool for a corner in which four or more bevels meet. None where they are only cut to each other.
pub(super) fn tip(
    shapes: &mut Shapes,
    topology: &Topology,
    cuts: &[Cut],
    ends: &[End],
    kind: BevelCorner,
) -> Result<Option<(bool, Mesh)>> {
    match kind {
        BevelCorner::Mitre => return Ok(None),
        BevelCorner::Soft => return Err(missing("a soft corner of more than three bevels")),
        BevelCorner::Tip => {}
    }
    // Once around the corner, from face to face
    let site = |k: usize| &cuts[ends[k].0].site;
    let mut points = Vec::new();
    let (mut at, mut face) = (0, site(0).faces[1]);
    for _ in 0..ends.len() {
        let next = (0..ends.len()).find(|k| *k != at && site(*k).faces.contains(&face));
        let next = next.ok_or_else(|| Error::broken("bevels of one corner have no common face"))?;
        let surface = &shapes.surfaces[topology.faces[face as usize].surface as usize];
        points.push(meeting([at, next].map(|k| (&cuts[ends[k].0], ends[k].1, face)), surface)?);
        let [one, other] = site(next).faces;
        (at, face) = (next, if face == one { other } else { one });
    }
    let tip = site(0).path.point(site(0).ends[ends[0].1], site(0).at);
    let count = points.len();
    let normal = (0..count).map(|k| (points[k] - tip).cross(points[(k + 1) % count] - tip));
    let normal = normal.fold(Vec3::ZERO, |sum, part| sum + part);
    let normal = if (tip - points[0]).dot(normal) > 0.0 { normal } else { -normal };
    let frame = Frame::new(points[0], normal, points[1] - points[0]);
    let frame = frame.ok_or_else(|| Error::broken("the points of a corner are in one line"))?;
    if points.iter().any(|p| (*p - frame.origin).dot(frame.z).abs() > SAME) {
        return Err(missing(
            "a flat face over a corner of four or more bevels that meet the faces in different planes",
        ));
    }
    let flat = shapes.number(Surface::Plane { frame });
    let mut mesh = Mesh { points: vec![tip], ..Mesh::default() };
    mesh.points.extend(&points);
    for k in 1..=count as u32 {
        let next = k % count as u32 + 1;
        mesh.triangles.push([0, next, k]);
        mesh.surfaces.push(AIR);
        if k > 1 && next > 1 {
            mesh.triangles.push([1, k, next]);
            mesh.surfaces.push(flat);
        }
    }
    Ok(Some((true, mesh)))
}
