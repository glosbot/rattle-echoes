// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body on its way: where its corners and edges are when its faces have gone a part of it.

use super::super::corner::Corner;
use super::super::edge::Meeting;
use super::super::face::Face;
use super::super::{Rail, SAME, SMOOTH};
use body::Topology;
use num::Vec3;
use std::cell::RefCell;

/// So many places tell whether the two sides of a narrow face lie on each other.
const ACROSS: usize = 4;

/// How two faces lie beside an edge between them.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Touch {
    Sharp,
    Smooth,
    BackToBack,
}

pub(super) struct View<'a> {
    topology: &'a Topology,
    faces: &'a [Face<'a>],
    meetings: Vec<Meeting<'a>>,
    corners: RefCell<Vec<Option<Option<Vec3>>>>,
}

impl<'a> View<'a> {
    /// `faces` have to stand where they are then; see `Face::part`.
    pub fn new(topology: &'a Topology, smooth: &[bool], faces: &'a [Face<'a>]) -> Option<View<'a>> {
        let meetings = topology.edges.iter().zip(smooth);
        let meetings = meetings.map(|(edge, smooth)| Meeting::new(edge, faces, *smooth)).collect::<num::Result<_>>();
        let corners = RefCell::new(vec![None; topology.corners.len()]);
        Some(View { topology, faces, meetings: meetings.ok()?, corners })
    }

    /// Where a corner is.
    pub fn corner(&self, number: u32) -> Option<Vec3> {
        if let Some(known) = self.corners.borrow()[number as usize] {
            return known;
        }
        let place = self.topology.corners[number as usize];
        let found = Corner::new(number, place, self.topology, &self.meetings).moved(self.faces, &self.meetings).ok();
        self.corners.borrow_mut()[number as usize] = Some(found);
        found
    }

    /// The parameters of an edge between which it runs.
    pub fn range(&self, edge: u32) -> Option<[f64; 2]> {
        let rail = self.meetings[edge as usize].rail;
        let Some([one, two]) = self.topology.edges[edge as usize].corners else {
            return Some([rail.curve.start, rail.curve.end]);
        };
        Some([rail.beside(self.corner(one)?, rail.curve.start)?, rail.beside(self.corner(two)?, rail.curve.end)?])
    }

    /// How long an edge is, about, in millimetres; below 0 when its ends have passed each other. Of a closed one how
    /// wide it is.
    pub fn length(&self, edge: u32) -> Option<f64> {
        let meeting = &self.meetings[edge as usize];
        let old = meeting.rail.curve;
        let closed = self.topology.edges[edge as usize].corners.is_none_or(|[one, two]| one == two);
        if closed {
            let [from, to] = [old.start, (old.start + old.end) / 2.0];
            let way = meeting.rail.at(to)?.0 - meeting.rail.at(from)?.0;
            return Some((meeting.place(to).ok()? - meeting.place(from).ok()?).dot(way.unit()?));
        }
        let [start, end] = self.range(edge)?;
        let speed = old.curve.derivatives(old.start)[1].length();
        Some((end - start) * (old.end - old.start).signum() * speed)
    }

    /// The place of an edge at a share of its length.
    pub fn place(&self, edge: u32, share: f64) -> Option<Vec3> {
        let [start, end] = self.range(edge)?;
        self.meetings[edge as usize].place(start + (end - start) * share).ok()
    }

    pub fn normal(&self, face: usize, place: Vec3) -> Option<Vec3> {
        Some(self.faces[face].look(place, 1.0, None)?.normal)
    }

    /// How far it is across a face from one of its edges to another one, where that is least. The sign changes when the two
    /// have passed each other, and that alone is what it says.
    pub fn across(&self, face: usize, [one, two]: [u32; 2]) -> Option<f64> {
        let mut least = f64::INFINITY;
        for i in 0..ACROSS {
            let place = self.place(one, (i as f64 + 0.5) / ACROSS as f64)?;
            let [from, to] = [one, two].map(|edge| self.meetings[edge as usize].rail);
            // The way along a curve ends in the nearest wave of it, so it has to begin close to the place
            let near = |rail: Rail, place: Vec3| rail.beside(place, rail.curve.nearest(place));
            let (first, along) = from.at(near(from, place)?)?;
            let other = self.meetings[two as usize].place(near(to, place)?).ok()?;
            // As it was across the face at first. An edge that is new has not been anywhere before; there the normal
            // tells it, which a cone does not have beyond its tip
            let across = to.at(near(to, first)?)?.0 - first;
            let across = if across.length() > SAME { across } else { self.normal(face, place)?.cross(along) };
            let size = (other - place).dot(across.unit()?);
            if size.abs() < least.abs() {
                least = size;
            }
        }
        least.is_finite().then_some(least)
    }

    /// Where a place lies on an edge, when it does.
    pub fn on(&self, edge: u32, place: Vec3) -> Option<f64> {
        let meeting = &self.meetings[edge as usize];
        let t = meeting.rail.beside(place, meeting.rail.curve.start)?;
        ((meeting.place(t).ok()? - place).length() < SAME).then_some(t)
    }

    /// Away from its beginning, or from its end: the direction in which an edge leaves a corner between two faces.
    pub fn way(&self, (edge, backwards): (u32, bool), place: Vec3, normals: [Vec3; 2]) -> Option<Vec3> {
        let rail = self.meetings[edge as usize].rail;
        let t = if backwards { rail.curve.end } else { rail.curve.start };
        let along = rail.at(rail.beside(place, t)?)?.1;
        let across = normals[0].cross(normals[1]);
        if across.length() < SMOOTH {
            return None;
        }
        // An edge can run against its curve, and `along` always goes with the curve
        let against = rail.curve.end < rail.curve.start;
        let sign = if (across.dot(along) < 0.0) == (backwards != against) { 1.0 } else { -1.0 };
        across.unit().map(|way| way * sign)
    }

    pub fn touch(&self, [one, two]: [usize; 2], place: Vec3) -> Option<Touch> {
        let [m, n] = [self.normal(one, place)?, self.normal(two, place)?];
        Some(match m.cross(n).length() < SMOOTH {
            false => Touch::Sharp,
            true if m.dot(n) > 0.0 => Touch::Smooth,
            true => Touch::BackToBack,
        })
    }
}
