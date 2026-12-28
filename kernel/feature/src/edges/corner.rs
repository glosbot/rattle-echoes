// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::path::Path;
use super::site::{Sight, Site};
use super::turning::Turning;
use super::{SAME, agree, missing};
use body::{Shapes, Topology};
use geom::{Frame, Surface};
use num::Result;
use std::collections::BTreeSet;

/// Where the tool along an edge ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stop {
    /// Square to the edge, because the next edge goes on from there. Also for full circles.
    Square,
    /// In this plane, which halves a bend, because the next edge goes on from there.
    Mitre(Frame),
    /// In this flat face.
    Face(u32),
    /// In this round face, behind which there is air. There the tool goes on through the face.
    Through(u32),
    /// Square to the edge at this parameter, where the ball of a corner of three roundings rests.
    At(f64),
}

/// An edge of the step, by its place in the list, and one of its ends.
pub(crate) type End = (usize, usize);

#[derive(Debug, Default)]
pub(crate) struct Corners {
    pub stops: Vec<[Stop; 2]>,
    /// Edges that go on into each other, or that share a mitre.
    pub joints: Vec<Joint>,
    /// Two edges that meet where the third edge is turned the other way, as in the corner of a pocket. There both tools
    /// have to go on until they have left each other.
    pub pairs: Vec<[End; 2]>,
    /// Two edges that meet where the third edge is turned like them, as in a corner of a box. There each tool goes on
    /// through the wall around the corner into the air.
    pub open: Vec<[End; 2]>,
    /// Three edges that meet in one corner.
    pub tips: Vec<[End; 3]>,
}

#[derive(Debug)]
pub(crate) struct Joint {
    pub ends: [End; 2],
    /// The first face of one is beside the second of the other.
    pub crossed: bool,
    /// Where both end: `Square`, or `Mitre` between two lines with a bend.
    pub stop: Stop,
}

impl Corners {
    pub fn new(shapes: &Shapes, topology: &Topology, sites: &[Site]) -> Result<Corners> {
        let mut found = Corners { stops: vec![[Stop::Square; 2]; sites.len()], ..Corners::default() };
        for (number, site) in sites.iter().enumerate() {
            for end in 0..2 {
                let Some(corners) = site.corners else { continue };
                let around = Around::new(topology, corners[end]);
                if let Some(stop) = found.join(sites, (number, end), corners[end]) {
                    found.stops[number][end] = stop;
                } else if let Some(face) = around.turned(shapes, topology, sites, (number, end))? {
                    found.stops[number][end] = Stop::Face(face);
                } else {
                    let face = around.end_face(topology, site)?;
                    // The edges between the end face and the two faces of this edge, and whether they are outer ones.
                    let third = [0, 1].map(|side| around.between(topology, face, site.faces[side]));
                    let outer = [around.outer(shapes, topology, third[0])?, around.outer(shapes, topology, third[1])?];
                    let surface = &shapes.surfaces[topology.faces[face as usize].surface as usize];
                    found.stops[number][end] = match surface {
                        Surface::Plane { .. } => Stop::Face(face),
                        _ if site.outer && outer == [true; 2] => Stop::Through(face),
                        _ => return Err(missing("a bevel or rounding that ends at a round wall")),
                    };
                    let third = [(third[0], outer[0]), (third[1], outer[1])];
                    found.meet((shapes, topology), sites, (number, end), &around, third)?;
                }
            }
        }
        Ok(found)
    }

    /// Looks for an edge of the step that goes on from this end, and says where both end.
    fn join(&mut self, sites: &[Site], (number, end): End, corner: u32) -> Option<Stop> {
        let site = &sites[number];
        for (other_number, other) in sites.iter().enumerate() {
            let Some(other_end) = other.end_at(corner).filter(|_| other_number != number) else { continue };
            if !agree(site.away(end), -other.away(other_end)) {
                continue;
            }
            let own = [0, 1].map(|side| site.out_at(end, side));
            let others = [0, 1].map(|side| other.out_at(other_end, side));
            let same = |a: usize, b: usize| agree(own[0], others[a]) && agree(own[1], others[b]);
            if same(0, 1) || same(1, 0) {
                let mut ends = [(number, end), (other_number, other_end)];
                ends.sort_unstable();
                let stop = mitre(ends.map(|(number, end)| (&sites[number], end))).map_or(Stop::Square, Stop::Mitre);
                if number < other_number {
                    self.joints.push(Joint { ends, crossed: same(1, 0), stop });
                }
                return Some(stop);
            }
        }
        None
    }

    /// Notes which other edges of the step end in the same corner of three faces. `third` are the edges beside the end
    /// face, each with "is an outer one".
    fn meet(
        &mut self,
        (shapes, topology): (&Shapes, &Topology),
        sites: &[Site],
        (number, end): End,
        around: &Around,
        third: [(u32, bool); 2],
    ) -> Result<()> {
        let site = &sites[number];
        let taken = third.map(|(edge, _)| {
            let place = sites.iter().position(|site| site.edge == edge)?;
            Some((place, sites[place].end_at(around.corner)?))
        });
        if let Some((other, _)) = taken.iter().flatten().find(|(other, _)| sites[*other].outer != site.outer) {
            let turning = Turning::new(shapes, topology, around.corner, [site.edge, sites[*other].edge])?;
            if taken.iter().all(Option::is_some) {
                return Err(turning.of_three());
            }
            // Chosen: each of the two ends at the third face as if the other one were not there.
            return turning.check();
        }
        match taken {
            [Some(one), Some(other)] => {
                let mut ends = [(number, end), one, other];
                ends.sort_unstable();
                if ends[0] == (number, end) {
                    self.tips.push(ends);
                }
            }
            [Some(other), None] | [None, Some(other)] => {
                let free = usize::from(taken[0].is_some());
                if number < other.0 {
                    let found = if third[free].1 == site.outer { &mut self.open } else { &mut self.pairs };
                    found.push([(number, end), other]);
                }
            }
            [None, None] => {}
        }
        Ok(())
    }
}

/// The plane that halves the corner between two lines. There a rounding along one of them crosses an equal one along the
/// other. `None` without a bend.
pub(super) fn mitre([one, other]: [(&Site, usize); 2]) -> Option<Frame> {
    let (Path::Line(_), Path::Line(_)) = (one.0.path, other.0.path) else { return None };
    let (away, back) = (one.0.away(one.1), other.0.away(other.1));
    if (away + back).length() < SAME {
        return None;
    }
    Frame::around(one.0.path.point(one.0.ends[one.1], one.0.at), away - back)
}

/// The edges at one corner of the body.
struct Around {
    corner: u32,
    edges: Vec<u32>,
}

impl Around {
    fn new(topology: &Topology, corner: u32) -> Around {
        let at = |number: &u32| topology.edges[*number as usize].corners.is_some_and(|pair| pair.contains(&corner));
        Around { corner, edges: (0..topology.edges.len() as u32).filter(at).collect() }
    }

    /// An outer edge can go on as an inner one: where a wall ends beside one of its two faces, and beyond the end stands
    /// a face that is raised to the edge. The face between that one and the wall is the end of both: up to there each
    /// ball has two faces to touch. In Fusion's bodies both roundings end flat in this face, too. It is returned if both
    /// edges belong to the step.
    fn turned(&self, shapes: &Shapes, topology: &Topology, sites: &[Site], (number, end): End) -> Result<Option<u32>> {
        let site = &sites[number];
        let goes_on = |other: &&Site| {
            let away = other.end_at(self.corner).map(|end| other.away(end));
            other.outer != site.outer && away.is_some_and(|away| agree(site.away(end), -away))
        };
        let Some(other) = sites.iter().find(goes_on) else { return Ok(None) };
        Turning::new(shapes, topology, self.corner, [site.edge, other.edge])?.check()?;
        let mut faces: BTreeSet<u32> =
            self.edges.iter().flat_map(|edge| &topology.edges[*edge as usize].faces).copied().collect();
        let shared = site.faces.iter().filter(|face| other.faces.contains(face)).count();
        if (faces.len(), self.edges.len(), shared) != (4, 4, 1) {
            return Ok(None);
        }
        faces.retain(|face| !site.faces.contains(face) && !other.faces.contains(face));
        let Some(face) = faces.pop_first() else { return Ok(None) };
        match &shapes.surfaces[topology.faces[face as usize].surface as usize] {
            Surface::Plane { .. } => Ok(Some(face)),
            _ => Err(missing(
                "a bevel or rounding that ends at a round face, behind which the edge is on the other side",
            )),
        }
    }

    /// The face in which an edge ends that does not go on.
    fn end_face(&self, topology: &Topology, site: &Site) -> Result<u32> {
        let others = self.edges.iter().filter(|edge| **edge != site.edge);
        let faces: BTreeSet<u32> = others.flat_map(|edge| &topology.edges[*edge as usize].faces).copied().collect();
        let ends: Vec<u32> = faces.into_iter().filter(|face| !site.faces.contains(face)).collect();
        let (&[face], 3) = (ends.as_slice(), self.edges.len()) else {
            return Err(missing(&format!(
                "a bevel or rounding that ends in a corner of {} edges and {} faces",
                self.edges.len(),
                ends.len() + 2
            )));
        };
        Ok(face)
    }

    /// Is an edge an outer one at this corner?
    fn outer(&self, shapes: &Shapes, topology: &Topology, edge: u32) -> Result<bool> {
        let known = &topology.edges[edge as usize];
        let first = known.corners.is_some_and(|pair| pair[0] == self.corner);
        let at = if first { known.curve.start } else { known.curve.end };
        Ok(Sight::new(shapes, topology, edge, at)?.outer())
    }

    fn between(&self, topology: &Topology, one: u32, other: u32) -> u32 {
        let both = |edge: &&u32| {
            let faces = &topology.edges[**edge as usize].faces;
            faces.contains(&one) && faces.contains(&other)
        };
        // In a corner of three edges and three faces there is exactly one.
        *self.edges.iter().find(both).unwrap_or(&self.edges[0])
    }
}
