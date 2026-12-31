// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids (186) and shells (514) whose faces share their edges.

use super::Reader;
use crate::Error;
use crate::brep::shared::gather;
use crate::exact::{Body, Edge, Face, Loop, Shell, Side};

use num::Matrix;
use std::collections::BTreeMap;

/// A body that grows, with what the numbers of the file mean in it.
#[derive(Default)]
struct Growing {
    body: Body,
    /// Under the list and the place in it.
    corners: BTreeMap<(i64, i64), u32>,
    /// One edge of the file can be several of ours.
    edges: BTreeMap<(i64, i64), Vec<u32>>,
}

impl Reader<'_> {
    /// A solid, or a shell that stands alone.
    pub fn solid(&mut self, number: i64, outer: &Matrix) -> Result<Body, Error> {
        let record = self.record(number)?;
        let outer = self.place(number)?.then(outer);
        let wrong = |what: String| self.file.error(number, what);
        let whole = |i: usize| record.whole(i).map_err(wrong);
        let mut shells = Vec::new();
        if record.kind == 186 {
            shells.push((whole(0)?, whole(1)? != 0));
            for i in 0..record.count(2).map_err(wrong)? {
                shells.push((whole(3 + 2 * i)?, whole(4 + 2 * i)? != 0));
            }
        } else {
            shells.push((number, true));
        }
        let mut growing = Growing::default();
        growing.body.solid = record.kind == 186;
        for (shell, agrees) in shells {
            // A shell that stands alone has been moved already
            let place = if shell == number { outer } else { self.place(shell)?.then(&outer) };
            self.shell(&mut growing, shell, agrees, &place)?;
        }
        let mut body = growing.body;
        body.gap = gather::gap(&body);
        body.name = self.name(number);
        body.color = self.color(number)?;
        Ok(body)
    }

    fn shell(&mut self, growing: &mut Growing, number: i64, agrees: bool, outer: &Matrix) -> Result<(), Error> {
        let record = self.record(number)?;
        if record.kind != 514 {
            return Err(self.file.error(number, "this should be a shell"));
        }
        let wrong = |what: String| self.file.error(number, what);
        let first = growing.body.faces.len() as u32;
        let count = record.count(0).map_err(wrong)?;
        let mut faces = Vec::with_capacity(count);
        for i in 0..count {
            faces.push((record.whole(1 + 2 * i).map_err(wrong)?, record.whole(2 + 2 * i).map_err(wrong)? != 0));
        }
        for (face, forward) in faces {
            let place = self.place(face)?.then(outer);
            self.shell_face(growing, face, forward == agrees, &place)?;
        }
        let faces: Vec<u32> = (first..growing.body.faces.len() as u32).collect();
        if faces.is_empty() {
            return Err(self.file.error(number, "a shell without faces"));
        }
        let closed = gather::balance(&growing.body, &faces).values().all(|walks| *walks == 0);
        if growing.body.solid && !closed {
            return Err(self.file.error(number, "the shell of a solid is not closed"));
        }
        growing.body.shells.push(Shell { closed, faces });
        Ok(())
    }

    fn shell_face(&mut self, growing: &mut Growing, number: i64, forward: bool, outer: &Matrix) -> Result<(), Error> {
        let record = self.record(number)?;
        if record.kind != 510 {
            return Err(self.file.error(number, "this should be a face"));
        }
        let wrong = |what: String| self.file.error(number, what);
        let surface = record.whole(0).map_err(wrong)?;
        let count = record.count(1).map_err(wrong)?;
        let borders = (0..count).map(|i| record.whole(3 + i).map_err(wrong)).collect::<Result<Vec<_>, _>>()?;
        let skin = self.surface(surface, outer)?;
        let mut loops = Vec::new();
        for border in borders {
            loops.extend(self.border(growing, border, outer)?);
        }
        let mut near = Vec::new();
        for border in &loops {
            match border {
                Loop::Corner(corner) => near.push(growing.body.corners[*corner as usize]),
                Loop::Edges(sides) => near.extend(sides.iter().flat_map(|side| {
                    let curve = &growing.body.edges[side.edge as usize].curve;
                    [0.0, 0.5, 1.0].map(|s| curve.curve.point(curve.start + (curve.end - curve.start) * s))
                })),
            }
        }
        let (surface, against) = skin.base.known(&near, &[]).map_err(|what| self.file.error(number, what))?;
        if !forward {
            loops.iter_mut().for_each(gather::turn);
        }
        let (name, color) = (self.name(number), self.color(number)?);
        growing.body.faces.push(Face { name, color, surface, flipped: against != !forward, loops });
        Ok(())
    }

    /// The loop of a face (508).
    fn border(&mut self, growing: &mut Growing, number: i64, outer: &Matrix) -> Result<Option<Loop>, Error> {
        let record = self.record(number)?;
        if record.kind != 508 {
            return Err(self.file.error(number, "this should be the loop of a face"));
        }
        let outer = self.place(number)?.then(outer);
        let wrong = |what: String| Error::new(format!("entry {number}, type 508"), what);
        let (mut sides, mut point) = (Vec::new(), None);
        let mut at = 1;
        for _ in 0..record.count(0).map_err(wrong)? {
            let [kind, list, index, forward] = [0, 1, 2, 3].map(|i| record.whole(at + i).map_err(wrong));
            let (list, index, forward) = (list?, index?, forward? != 0);
            if kind? == 1 {
                point = Some(self.corner(growing, list, index, &outer)?);
            } else {
                let edges = self.edge(growing, list, index, &outer)?;
                let walk = edges.into_iter().map(|edge| Side { edge, forward });
                if forward { sides.extend(walk) } else { sides.extend(walk.rev()) }
            }
            at += 5 + 2 * record.count(at + 4).map_err(wrong)?;
        }
        if sides.is_empty() {
            return Ok(point.map(Loop::Corner));
        }
        let ends = |side: &Side| gather::ends(&growing.body, *side);
        if (0..sides.len()).any(|i| ends(&sides[i])[1] != ends(&sides[(i + 1) % sides.len()])[0]) {
            return Err(self.file.error(number, "its edges do not follow each other"));
        }
        Ok(Some(Loop::Edges(sides)))
    }

    /// The corner with a number in a list (502).
    fn corner(&mut self, growing: &mut Growing, list: i64, index: i64, outer: &Matrix) -> Result<u32, Error> {
        if let Some(&corner) = growing.corners.get(&(list, index)) {
            return Ok(corner);
        }
        let record = self.record(list)?;
        let count = if record.kind == 502 { record.count(0).unwrap_or(0) } else { 0 };
        let Some(at) = usize::try_from(index - 1).ok().filter(|at| *at < count) else {
            return Err(self.file.error(list, format!("it has no corner {index}")));
        };
        let p = record.point(1 + 3 * at).map_err(|what| self.file.error(list, what))?;
        growing.body.corners.push(self.place(list)?.then(outer).point(p));
        let corner = growing.body.corners.len() as u32 - 1;
        growing.corners.insert((list, index), corner);
        Ok(corner)
    }

    /// The edge with a number in a list (504).
    fn edge(&mut self, growing: &mut Growing, list: i64, index: i64, outer: &Matrix) -> Result<Vec<u32>, Error> {
        if let Some(edges) = growing.edges.get(&(list, index)) {
            return Ok(edges.clone());
        }
        let record = self.record(list)?;
        let count = if record.kind == 504 { record.count(0).unwrap_or(0) } else { 0 };
        let Some(at) = usize::try_from(index - 1).ok().filter(|at| *at < count) else {
            return Err(self.file.error(list, format!("it has no edge {index}")));
        };
        let whole = |i: usize| record.whole(1 + 5 * at + i).map_err(|what| self.file.error(list, what));
        let (curve, start, end) = (whole(0)?, (whole(1)?, whole(2)?), (whole(3)?, whole(4)?));
        let outer = self.place(list)?.then(outer);
        let start = self.corner(growing, start.0, start.1, &outer)?;
        let end = self.corner(growing, end.0, end.1, &outer)?;
        let pieces = self.curve(curve, &outer)?;
        let mut segments = Vec::new();
        for piece in &pieces {
            segments.push(piece.segment().map_err(|what| self.file.error(curve, what))?);
        }
        if segments.is_empty() {
            return Err(self.file.error(list, format!("the edge {index} has no curve")));
        }
        // Some files let the curve run against its edge
        let [p, q] = [start, end].map(|corner| growing.body.corners[corner as usize]);
        let (a, b) = (segments[0].start_point(), segments[segments.len() - 1].end_point());
        if start != end && (a - q).length() + (b - p).length() < (a - p).length() + (b - q).length() {
            segments.reverse();
            segments.iter_mut().for_each(|segment| *segment = segment.reversed());
        }
        let mut edges = Vec::new();
        let (mut from, count) = (start, segments.len());
        for (i, curve) in segments.into_iter().enumerate() {
            let to = if i + 1 == count {
                end
            } else {
                growing.body.corners.push(curve.end_point());
                growing.body.corners.len() as u32 - 1
            };
            growing.body.edges.push(Edge { curve, start: from, end: to });
            edges.push(growing.body.edges.len() as u32 - 1);
            from = to;
        }
        growing.edges.insert((list, index), edges.clone());
        Ok(edges)
    }
}
