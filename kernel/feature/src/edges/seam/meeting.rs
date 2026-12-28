// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A chain that is an inner edge in one part and an outer one in another.
//!
//! Each part ends at the third face as if the other one were not there, as everywhere else in a step: what the inner
//! parts add is joined, and what the outer ones take away is cut. The faces of both parts are found one by one, and here
//! they are fitted together at the corner between them.
//!
//! Where the way turns at the corner, the two borders on the face that both parts touch cross each other. What lies
//! between the crossing and the corner was a part of that face with material behind it. Now the material of the inner
//! part is in front of it and that behind it is cut away, so it stays as a small face that looks the other way.
//!
//! Where the edge goes straight on (`turned`), both parts end at the side of the raised part of the body. Its border
//! goes from the one rounding to the other on the face that both touch.

use super::super::{SAME, missing};
use super::Rolled;
use super::cap::Now;
use super::patch::{NewBorder, Patch, along};
use body::exact::{Face, Loop, Side};
use geom::Segment;
use num::{Error, Result, Vec3};

fn odd() -> Error {
    missing("roundings inside and outside that meet in a corner of this shape")
}

/// Where a part ends: the corners of its last border, from one face beside the edge to the other one.
#[derive(Clone, Debug)]
pub(super) struct Ending {
    pub corners: [u32; 2],
    pub beside: [u32; 2],
}

/// One end of a part, for a corner of the body.
struct Part<'a> {
    rolled: &'a Rolled,
    end: usize,
    ending: Ending,
}

impl Part<'_> {
    fn edge(&self) -> Option<u32> {
        let edges = &self.rolled.ring.edges;
        (if self.end == 0 { edges.first() } else { edges.last() }).map(|(edge, _)| *edge)
    }

    /// The corner at the border of a face.
    fn on(&self, face: u32) -> Option<u32> {
        self.ending.beside.iter().position(|beside| *beside == face).map(|side| self.ending.corners[side])
    }

    fn other_face(&self, face: u32) -> Option<u32> {
        self.ending.beside.iter().copied().find(|beside| *beside != face)
    }

    /// Does it end at this one face, without anything else in between?
    fn plain(&self, across: Option<u32>) -> bool {
        self.rolled.caps.as_ref().is_some_and(|caps| {
            let cap = &caps[self.end];
            cap.gone.is_empty() && cap.cuts.len() == 1 && Some(cap.cuts[0].0) == across
        })
    }

    /// Does the edge go straight on?
    fn turned(&self) -> bool {
        self.rolled.ring.across[self.end].is_some()
    }
}

impl Patch<'_> {
    /// Fits the parts together at each corner where an inner one meets an outer one.
    pub fn meet(&mut self, rolled: &[Rolled]) -> Result<()> {
        let mut ends = Vec::new();
        for (number, rolled) in rolled.iter().enumerate().filter(|(_, rolled)| !rolled.ring.closed) {
            for end in 0..2 {
                let corner = rolled.ring.corner(self.topology, end).ok_or_else(odd)?;
                let ending = self.endings.get(&(number, end)).cloned();
                ends.push((corner, Part { rolled, end, ending: ending.ok_or_else(odd)? }));
            }
        }
        for (corner, inner) in ends.iter().filter(|(_, part)| !part.rolled.ring.outer) {
            for (_, outer) in ends.iter().filter(|(other, part)| other == corner && part.rolled.ring.outer) {
                let shared = inner.ending.beside.iter().filter(|face| outer.ending.beside.contains(face));
                let &[face] = shared.collect::<Vec<_>>().as_slice() else { return Err(odd()) };
                match [inner, outer].map(Part::turned) {
                    [true, true] => self.straight_on([inner, outer], *corner, *face)?,
                    [false, false] => self.around([inner, outer], *corner, *face)?,
                    _ => return Err(odd()),
                }
            }
        }
        Ok(())
    }

    /// The new border on a face that begins or ends at a corner.
    fn border_at(&self, face: u32, corner: u32) -> Result<usize> {
        let at = |way: &NewBorder| way.face == face && (way.from == corner || way.to == corner);
        self.ways.iter().position(at).ok_or_else(odd)
    }

    fn around(&mut self, parts: [&Part; 2], corner: u32, face: u32) -> Result<()> {
        let [inner, outer] = parts;
        let others = parts.map(|part| part.other_face(face));
        if !inner.plain(others[1]) || !outer.plain(others[0]) {
            return Err(odd());
        }
        let on = [inner.on(face).ok_or_else(odd)?, outer.on(face).ok_or_else(odd)?];
        // Between the corner and each rounding lies a piece of the other part's edge
        let mut near = [0; 2];
        for (k, part) in [outer, inner].into_iter().enumerate() {
            let pieces = part.edge().and_then(|edge| self.pieces.get(&edge)).ok_or_else(odd)?;
            let ends = |edge: &u32| self.ends(Side { edge: *edge, forward: true });
            let between = |ends: (u32, u32)| ends == (corner, on[k]) || ends == (on[k], corner);
            near[k] = pieces.iter().copied().find(|piece| between(ends(piece))).ok_or_else(odd)?;
        }
        let ways = [self.border_at(face, on[0])?, self.border_at(face, on[1])?];
        let curves = ways.map(|way| self.whole.edges[self.ways[way].side.edge as usize].curve.clone());
        let (place, at) = crossing(&curves).ok_or_else(odd)?;
        let middle = self.corner(place);
        let tails = [0, 1].map(|k| self.shortened(ways[k], at[k], middle, on[k]));

        // Around the small face, which looks the other way
        let from_inner = self.ends(tails[0]).1 == on[0];
        let step = |edge: u32, from: u32| Side { edge, forward: self.ends(Side { edge, forward: true }).0 == from };
        let back = if from_inner {
            [step(near[0], on[0]), step(near[1], corner)]
        } else {
            [step(near[0], corner), step(near[1], on[1])]
        };
        let around = if from_inner {
            vec![tails[0], back[0], back[1], tails[1]]
        } else {
            vec![tails[1], back[1], back[0], tails[0]]
        };
        for (k, side) in back.into_iter().enumerate() {
            let side = Side { forward: !side.forward, ..side };
            let (from, to) = self.ends(side);
            // The piece of the outer edge now borders the other face of that edge, and so does that of the inner one
            self.ways.push(NewBorder { face: others[1 - k].ok_or_else(odd)?, from, to, side });
        }
        let old = &self.whole.faces[face as usize];
        let small = Face {
            name: String::new(),
            color: None,
            surface: old.surface.clone(),
            flipped: !old.flipped,
            loops: vec![Loop::Edges(around)],
        };
        self.whole.faces.push(small);
        Ok(())
    }

    /// Divides a new border at a corner and leaves out the part up to `end`. This part is returned, walked as before.
    fn shortened(&mut self, way: usize, at: f64, middle: u32, end: u32) -> Side {
        let side = self.ways[way].side;
        let whole = self.whole.edges[side.edge as usize].clone();
        let Segment { curve, start, end: last } = whole.curve;
        let one = self.edge(Segment { curve: curve.clone(), start, end: at }, whole.start, middle);
        let other = self.edge(Segment { curve, start: at, end: last }, middle, whole.end);
        let pieces = [one, other];
        for border in self.whole.faces.iter_mut().flat_map(|face| &mut face.loops) {
            let Loop::Edges(sides) = border else { continue };
            *sides = sides.iter().flat_map(|own| along(*own, side.edge, &pieces)).collect();
        }
        let sides = along(side, side.edge, &pieces);
        let border = &mut self.ways[way];
        if border.to == end {
            (border.to, border.side) = (middle, sides[0]);
            sides[1]
        } else {
            (border.from, border.side) = (middle, sides[1]);
            sides[0]
        }
    }

    /// Both parts end at the side of a raised part. Each of them has a border there from the corner to its end on the
    /// face that goes on. Only what lies between the two ends is left of these.
    fn straight_on(&mut self, parts: [&Part; 2], corner: u32, face: u32) -> Result<()> {
        let across = parts[0].rolled.ring.across[parts[0].end].ok_or_else(odd)?.face;
        if parts.iter().any(|part| !part.plain(Some(across))) {
            return Err(odd());
        }
        let ends = [parts[0].on(face).ok_or_else(odd)?, parts[1].on(face).ok_or_else(odd)?];
        let mut curves = Vec::new();
        for part in parts {
            let knots = part.rolled.caps.iter().flat_map(|caps| &caps[part.end].knots);
            let mut longer = knots.filter_map(|knot| match &knot.now {
                Now::Longer(from, curve) if *from == corner => Some(curve),
                _ => None,
            });
            curves.push(longer.next_back().ok_or_else(odd)?.clone());
        }
        // Those borders go away
        let is = |way: &NewBorder, end: u32| (way.from, way.to) == (corner, end) || (way.from, way.to) == (end, corner);
        let before = self.ways.iter().find(|way| way.face == face && is(way, ends[0])).ok_or_else(odd)?;
        let from_inner = before.to == corner;
        self.ways.retain(|way| !ends.iter().any(|end| is(way, *end)));
        let places = ends.map(|end| self.whole.corners[end as usize]);
        if (places[0] - places[1]).length() < SAME {
            for edge in &mut self.whole.edges {
                for end in [&mut edge.start, &mut edge.end] {
                    if *end == ends[1] {
                        *end = ends[0];
                    }
                }
            }
            for way in &mut self.ways {
                for end in [&mut way.from, &mut way.to] {
                    if *end == ends[1] {
                        *end = ends[0];
                    }
                }
            }
            return Ok(());
        }
        // The longer one goes past the end of the shorter one
        let long = usize::from((curves[1].end - curves[1].start).abs() > (curves[0].end - curves[0].start).abs());
        let curve = Segment { start: curves[long].nearest(places[1 - long]), ..curves[long].clone() };
        let edge = self.edge(curve, ends[1 - long], ends[long]);
        let way = |face: u32, [from, to]: [u32; 2]| NewBorder {
            face,
            from,
            to,
            side: Side { edge, forward: from == ends[1 - long] },
        };
        let on = if from_inner { ends } else { [ends[1], ends[0]] };
        self.ways.extend([way(face, on), way(across, [on[1], on[0]])]);
        Ok(())
    }
}

/// Where two curves on one face cross, and the parameters on both. None when they do not.
fn crossing(curves: &[Segment; 2]) -> Option<(Vec3, [f64; 2])> {
    const STEPS: u32 = 200;
    let [one, other] = curves;
    let gap = |at: f64| {
        let p = one.curve.point(at);
        let near = other.nearest(p);
        ((other.curve.point(near) - p).length(), near)
    };
    let at = |step: u32| one.start + (one.end - one.start) * f64::from(step) / f64::from(STEPS);
    let mut at = (0..=STEPS).map(at).min_by(|a, b| gap(*a).0.total_cmp(&gap(*b).0))?;
    let mut near = gap(at).1;
    // Newton's method for two straight ways that come closest to each other
    for _ in 0..50 {
        let [p, way, _] = one.curve.derivatives(at);
        let [q, back, _] = other.curve.derivatives(near);
        let across = way.cross(back);
        let size = across.dot(across);
        if size == 0.0 {
            return None;
        }
        let steps = [(q - p).cross(back).dot(across) / size, (q - p).cross(way).dot(across) / size];
        (at, near) = (at + steps[0], near + steps[1]);
        if steps[0].abs() * way.length() + steps[1].abs() * back.length() < 1e-12 {
            break;
        }
    }
    let [p, q] = [one.curve.point(at), other.curve.point(near)];
    let inside = |curve: &Segment, at: f64| at > curve.start.min(curve.end) && at < curve.start.max(curve.end);
    ((p - q).length() < SAME && inside(one, at) && inside(other, near)).then(|| ((p + q) * 0.5, [at, near]))
}
