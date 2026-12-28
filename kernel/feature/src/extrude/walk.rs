// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that move outwards or inwards while they rise, with everything that happens on the way.
//!
//! Every side moves square to its curve with a speed of its own, and its ends are where it crosses its neighbours. This
//! goes on until something happens: a side becomes shorter and vanishes, an arc shrinks into its centre, the bend of a
//! curve folds, two sides touch, a corner runs into a side. There the outline is taken apart in the points where it
//! happens and put together anew, so that it may lose sides, fall into several outlines, or become one of two. Then it
//! goes on. The method is the one that is known for straight sides as the wavefront of a straight skeleton (Aichholzer,
//! Aurenhammer, Alberts and Gärtner, 1995), here with sides of any curve and corners that go on until the sides cross.

use super::meet::{Contact, contacts};
use super::side::{Kind, Side, Stop, apart};
use super::track::{Place, Track, search};
use crate::checks::missing;
use crate::outline::SAME;
use num::{Error, Result, Vec2};
use std::f64::consts::TAU;

/// What happens in places closer together than this, in millimetres, happens in one point.
const POINT: f64 = 4.0 * SAME;

/// A point of the body, in the plane of the outline and above it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub at: Vec2,
    pub height: f64,
}

/// The way of a corner between two walls, from node to node. One of them is missing at the end of an open outline.
#[derive(Debug)]
pub(crate) struct Seam {
    /// The side that ends here and the one that begins here.
    pub sides: [Option<usize>; 2],
    pub track: Track,
    pub nodes: [usize; 2],
    pub heights: [f64; 2],
}

/// A level edge along which two walls meet: the places where two sides have touched all along.
#[derive(Debug)]
pub(crate) struct Ridge {
    pub sides: [usize; 2],
    /// Nodes in the order in which the first side runs, each with the parameters on both sides.
    pub places: Vec<(usize, [f64; 2])>,
}

/// A side at the end of the way.
#[derive(Debug)]
pub(crate) struct Last {
    pub side: usize,
    pub span: [f64; 2],
    pub nodes: [usize; 2],
}

/// What a walk leaves behind.
#[derive(Debug, Default)]
pub(crate) struct Walked {
    /// First the corners of the outline: for each side its end, then for each open outline its start.
    pub nodes: Vec<Node>,
    pub seams: Vec<Seam>,
    pub ridges: Vec<Ridge>,
    /// The outlines at the top, each in the order in which it is walked. None when all has vanished before.
    pub top: Vec<Vec<Last>>,
    /// How high it goes.
    pub height: f64,
}

/// How the sides of outlines follow each other.
#[derive(Clone, Debug, Default)]
pub(crate) struct Order {
    /// The side after each one, if there is one.
    pub next: Vec<Option<usize>>,
    /// The nodes at the start and the end of each side.
    pub nodes: Vec<[usize; 2]>,
    pub count: usize,
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    side: usize,
    /// The corners at its start and at its end.
    ends: [usize; 2],
}

#[derive(Debug)]
struct Corner {
    /// The piece that ends here and the one that begins here.
    beside: [Option<usize>; 2],
    sides: [Option<usize>; 2],
    track: Track,
    node: usize,
    since: f64,
    /// Where it would run into other sides: the height, the side and its parameter.
    hits: Vec<(f64, usize, f64)>,
    done: bool,
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Vanish(usize),
    /// A corner runs into a piece.
    Hit(usize, usize, f64),
    /// Two pieces touch at these parameters.
    Touch([usize; 2], [f64; 2]),
    /// Two pieces touch all along: the parameters of the first one, and what a parameter of the first plus the one of
    /// the second is.
    Along([usize; 2], [f64; 2], f64),
    /// The smooth end of a curve folds.
    Open(usize),
}

/// A part of a piece while the outline is put together anew.
#[derive(Clone, Copy, Debug)]
struct Part {
    side: usize,
    span: [f64; 2],
    /// The nodes at its ends, or the corners that go on there.
    ends: [End; 2],
    gone: bool,
    /// Not because it became short, but because it lies on another one.
    covered: bool,
    /// The part that came after it.
    next: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Node(usize),
    Corner(usize),
}

pub(crate) struct Walk<'a> {
    sides: &'a [Side],
    top: f64,
    now: f64,
    /// The largest speed, at least 1.
    fast: f64,
    pieces: Vec<Option<Piece>>,
    corners: Vec<Corner>,
    contacts: Vec<Contact>,
    walked: Walked,
    open: bool,
}

impl<'a> Walk<'a> {
    /// From the outlines at the height 0 up to `top`.
    pub fn run(sides: &'a [Side], order: &Order, top: f64) -> std::result::Result<Walked, Stop> {
        let fast = sides.iter().map(|side| side.speed.abs()).fold(1.0, f64::max);
        let mut found = Vec::new();
        for i in 0..sides.len() {
            for j in i..sides.len() {
                contacts(sides, [i, j], top, &mut found);
            }
        }
        let open = order.next.iter().any(Option::is_none);
        let walked = Walked { height: top, ..Walked::default() };
        let mut walk =
            Walk { sides, top, now: 0.0, fast, pieces: Vec::new(), corners: Vec::new(), contacts: found, walked, open };
        walk.begin(order)?;
        for _ in 0..(1000 + 100 * sides.len()) {
            let Some((height, events)) = walk.next()? else {
                walk.finish()?;
                return Ok(walk.walked);
            };
            walk.happen(height, &events)?;
            if walk.pieces.iter().all(Option::is_none) {
                walk.walked.height = height;
                return Ok(walk.walked);
            }
            walk.now = height;
        }
        Err(Stop::Failed(Error::broken("a taper on which something happens again and again in one place")))
    }

    fn begin(&mut self, order: &Order) -> Result<()> {
        self.walked.nodes = vec![Node { at: Vec2::ZERO, height: 0.0 }; order.count];
        for (i, side) in self.sides.iter().enumerate() {
            self.walked.nodes[order.nodes[i][0]].at = side.own(side.span[0])[0];
            self.walked.nodes[order.nodes[i][1]].at = side.own(side.span[1])[0];
            self.pieces.push(Some(Piece { side: i, ends: [usize::MAX; 2] }));
        }
        for i in 0..self.sides.len() {
            let u = self.sides[i].span[1];
            match order.next[i] {
                Some(next) => {
                    let v = self.sides[next].span[0];
                    self.corner([Some(i), Some(next)], [u, v], order.nodes[i][1])?;
                }
                None => self.corner([Some(i), None], [u, u], order.nodes[i][1])?,
            }
        }
        for i in 0..self.sides.len() {
            if !order.next.contains(&Some(i)) {
                let v = self.sides[i].span[0];
                self.corner([None, Some(i)], [v, v], order.nodes[i][0])?;
            }
        }
        Ok(())
    }

    /// A new corner at a node, between the pieces that end and begin there.
    fn corner(&mut self, beside: [Option<usize>; 2], [u, v]: [f64; 2], node: usize) -> Result<()> {
        let height = self.walked.nodes[node].height;
        let sides = beside.map(|piece| piece.and_then(|piece| self.pieces[piece]).map(|piece| piece.side));
        let track = match sides {
            [Some(i), Some(j)] => self.track([i, j], [u, v, height])?,
            _ => Track::Still([u, v, height]),
        };
        let number = self.corners.len();
        for (end, piece) in [(1, beside[0]), (0, beside[1])] {
            if let Some(Some(piece)) = piece.map(|piece| self.pieces[piece].as_mut()) {
                piece.ends[end] = number;
            }
        }
        let mut corner = Corner { beside, sides, track, node, since: height, hits: Vec::new(), done: false };
        corner.hits = self.hits(&corner);
        self.corners.push(corner);
        Ok(())
    }

    fn track(&self, [i, j]: [usize; 2], place: Place) -> Result<Track> {
        let [a, b] = [&self.sides[i], &self.sides[j]];
        let [u, v, height] = place;
        let rest = self.top - height;
        if (a.speed == 0.0 && b.speed == 0.0) || rest <= 0.0 {
            return Ok(Track::Still(place));
        }
        let (one, two) = (a.direction(u), b.direction(v));
        let by = a.speed.abs().max(b.speed.abs()) * rest;
        if one.dot(two) > 0.0 && (one.cross(two) * by).abs() < SAME {
            if (a.speed - b.speed).abs() * rest >= SAME {
                return Err(Error::refused(
                    "two sides of the outline that pass smoothly into each other need the same taper",
                ));
            }
            let folds = [(a, u), (b, v)].map(|(side, u)| side.stretch(u, height) < 1e-6);
            if folds != [false; 2] {
                return Ok(Track::opening([a, b], place, folds, self.top));
            }
            return Ok(Track::Still(place));
        }
        Ok(Track::moving([a, b], place, self.top))
    }

    /// The sides of a corner for its track. At the end of an open outline there is only one.
    fn beside(&self, corner: &Corner) -> [&'a Side; 2] {
        let one = corner.sides[0].or(corner.sides[1]).unwrap_or(0);
        corner.sides.map(|side| &self.sides[side.unwrap_or(one)])
    }

    fn place(&self, corner: &Corner, h: f64) -> Place {
        corner.track.at(self.beside(corner), h)
    }

    /// Where a corner is.
    fn point(&self, corner: &Corner, h: f64) -> Vec2 {
        let [u, v, _] = self.place(corner, h);
        let [a, b] = self.beside(corner);
        if corner.sides[0].is_some() { a.at(u, h) } else { b.at(v, h) }
    }

    /// Between which parameters a piece lies at a height.
    fn span(&self, piece: &Piece, h: f64) -> [f64; 2] {
        let [start, end] = piece.ends.map(|corner| self.place(&self.corners[corner], h));
        [start[1], end[0]]
    }

    /// Heights between which the way of a corner has nothing that a line between them would miss.
    fn heights(&self, corner: &Corner, fine: usize) -> Vec<f64> {
        let mut heights = vec![corner.since];
        let end = corner.track.end().min(self.top);
        let mut stops = match &corner.track {
            Track::Moving { places, .. } => places.iter().map(|place| place[2]).collect(),
            Track::Still(_) => vec![corner.since],
        };
        stops.push(end);
        let least = 16usize.div_ceil(stops.len()).max(4);
        let count = if fine == 1 { 1 } else { least };
        for ends in stops.windows(2) {
            heights.extend((1..=count).map(|i| ends[0] + (ends[1] - ends[0]) * i as f64 / count as f64));
        }
        heights.dedup();
        heights
    }

    /// Where a corner would run into sides that it does not belong to.
    fn hits(&self, corner: &Corner) -> Vec<(f64, usize, f64)> {
        let mut found = Vec::new();
        let straight = match &corner.track {
            Track::Still(_) => true,
            Track::Moving { .. } => self.beside(corner).iter().all(|side| side.kind == Kind::Line),
        };
        let mut lists: [Option<Vec<(f64, Vec2)>>; 2] = [None, None];
        for (number, side) in self.sides.iter().enumerate() {
            if corner.sides.contains(&Some(number)) {
                continue;
            }
            let simple = straight && side.kind == Kind::Line;
            let list = lists[usize::from(simple)].get_or_insert_with(|| {
                let heights = self.heights(corner, if simple { 1 } else { 2 });
                heights.into_iter().map(|h| (h, self.point(corner, h))).collect()
            });
            // A side goes on behind its ends as far as the walk may take it
            let room = side.span[1] - side.span[0];
            let reach = match side.kind {
                Kind::Free => [side.span[0] - room * 0.5, side.span[1] + room * 0.5],
                _ => side.span,
            };
            let reach = if side.period().is_some() { side.span } else { reach };
            let depth = |h: f64, p: Vec2| side.foot(p, h, reach);
            let mut last: Option<(f64, f64)> = None;
            for &(h, p) in list.iter() {
                let Some((_, far)) = depth(h, p) else {
                    last = None;
                    continue;
                };
                // A corner may begin on another side
                if far.abs() < 1e-7 && last.is_none() {
                    continue;
                }
                if let Some((before, old)) = last
                    && (old < 0.0) != (far < 0.0)
                {
                    let off = |h: f64| depth(h, self.point(corner, h)).map_or(old, |(_, far)| far);
                    let height = search(off, before, h);
                    if let Some((u, far)) = depth(height, self.point(corner, height))
                        && far.abs() < SAME
                    {
                        found.push((height, number, u));
                    }
                }
                last = Some((h, far));
            }
            // At the very end it may just arrive
            if let (Some((h, far)), Some(&(end, p))) = (last, list.last())
                && h == end
                && far.abs() < SAME
                && let Some((u, _)) = depth(end, p)
            {
                found.push((end, number, u));
            }
        }
        found
    }

    /// The height at which a piece has no length any more.
    fn vanishes(&self, piece: &Piece) -> Option<f64> {
        let side = &self.sides[piece.side];
        let [start, end] = piece.ends.map(|corner| &self.corners[corner]);
        let folds = if side.kind == Kind::Arc { side.folds(0.0) } else { None };
        let limit = start.track.end().min(end.track.end()).min(self.top);
        let width = |h: f64| {
            let [a, b] = self.span(piece, h);
            (b - a) * side.size
        };
        let mut heights = [self.heights(start, 1), self.heights(end, 1)].concat();
        heights.retain(|h| *h > self.now && *h < limit);
        heights.extend([self.now, limit]);
        heights.sort_unstable_by(f64::total_cmp);
        let mut found = None;
        for ends in heights.windows(2) {
            let (one, two) = (width(ends[0]), width(ends[1]));
            if one > 0.0 && two <= 0.0 {
                found = Some(search(width, ends[0], ends[1]));
                break;
            }
        }
        if found.is_none() && limit == self.top && width(limit) < SAME {
            found = Some(limit);
        }
        match (found, folds) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The live piece of a side in which a parameter lies at a height, and the parameter there: that of an arc may be a
    /// turn away.
    fn holds(&self, number: usize, u: f64, h: f64) -> Option<(usize, f64)> {
        let side = &self.sides[number];
        let room = 2.0 * SAME / side.size.max(1e-9);
        for (i, piece) in self.pieces.iter().enumerate() {
            let Some(piece) = piece.filter(|piece| piece.side == number) else { continue };
            let [low, high] = self.span(&piece, h);
            let u = match side.period() {
                Some(period) => low - room + (u - low + room).rem_euclid(period),
                None => u,
            };
            if u >= low - room && u <= high + room {
                return Some((i, u));
            }
        }
        None
    }

    /// What happens next, and at which height. Everything that happens there at once comes together.
    fn next(&mut self) -> std::result::Result<Option<(f64, Vec<Event>)>, Stop> {
        let near = SAME / self.fast;
        let mut events: Vec<(f64, Event)> = Vec::new();
        let mut fold: Option<(f64, usize, f64)> = None;
        for (i, piece) in self.pieces.iter().enumerate() {
            let Some(piece) = piece else { continue };
            if let Some(h) = self.vanishes(piece) {
                events.push((h, Event::Vanish(i)));
            }
            let mut within = self.span(piece, self.now);
            while let Some((u, h)) = self.sides[piece.side].first_fold(within, self.top) {
                let then = self.span(piece, h);
                if then[0] < u && u < then[1] {
                    if h > self.now && fold.is_none_or(|(least, ..)| h < least) {
                        fold = Some((h, piece.side, u));
                    }
                    break;
                }
                if then[1] - then[0] >= within[1] - within[0] || then[1] <= then[0] {
                    break;
                }
                within = then;
            }
        }
        let mut lost: Option<f64> = None;
        for (i, corner) in self.corners.iter().enumerate().filter(|(_, corner)| !corner.done) {
            for &(h, side, u) in corner.hits.iter().filter(|(h, ..)| *h > self.now + near) {
                if let Some((piece, u)) = self.holds(side, u, h) {
                    events.push((h, Event::Hit(i, piece, u)));
                }
            }
            if let (Track::Still([u, v, _]), [Some(a), Some(b)]) = (&corner.track, corner.sides) {
                for (side, u) in [(a, *u), (b, *v)] {
                    if self.sides[side].kind == Kind::Free
                        && let Some(h) = self.sides[side].folds(u)
                        && h > self.now + near
                    {
                        events.push((h, Event::Open(i)));
                    }
                }
            }
            if corner.track.is_lost() {
                lost = Some(lost.map_or(corner.track.end(), |least: f64| least.min(corner.track.end())));
            }
        }
        for contact in self.contacts.iter().filter(|contact| contact.height > self.now + near) {
            let h = contact.height;
            let [i, j] = contact.sides;
            let Some(sum) = contact.along.map(|_| contact.at[0] + contact.at[1]) else {
                let ends = [self.holds(i, contact.at[0], h), self.holds(j, contact.at[1], h)];
                if let [Some((p, u)), Some((q, v))] = ends {
                    events.push((h, Event::Touch([p, q], [u, v])));
                }
                continue;
            };
            events.extend(self.along([i, j], sum, h));
        }
        let first = events.iter().map(|(h, _)| *h).fold(f64::INFINITY, f64::min);
        if let Some((h, side, u)) = fold
            && h <= first + near
            && h <= self.top
        {
            return Err(Stop::Fold(side, u));
        }
        // A corner beside an arc that shrinks into its centre ends just before it
        if let Some(h) = lost
            && h < self.top - near
            && first > h + 1e-5 * (1.0 + h)
        {
            return Err(Stop::Failed(apart()));
        }
        if first > self.top + near {
            return Ok(None);
        }
        // What happens just below the top happens there
        let height = if first > self.top - near { self.top } else { first };
        let events = events.into_iter().filter(|(h, _)| *h <= height + near).map(|(_, event)| event).collect();
        Ok(Some((height, events)))
    }

    /// The pieces of two parallel sides that lie on each other at a height.
    fn along(&self, [i, j]: [usize; 2], sum: f64, h: f64) -> Vec<(f64, Event)> {
        let mut found = Vec::new();
        let period = self.sides[i].period();
        for (p, one) in self.pieces.iter().enumerate() {
            let Some(one) = one.filter(|piece| piece.side == i) else { continue };
            let [low, high] = self.span(&one, h);
            for (q, two) in self.pieces.iter().enumerate() {
                let Some(two) = two.filter(|piece| piece.side == j) else { continue };
                let [start, end] = self.span(&two, h);
                for turn in [-2.0, -1.0, 0.0, 1.0, 2.0] {
                    let Some(shift) = period.map_or((turn == 0.0).then_some(0.0), |period| Some(period * turn)) else {
                        continue;
                    };
                    let sum = sum + shift;
                    let (from, to) = (low.max(sum - end), high.min(sum - start));
                    if (to - from) * self.sides[i].size > SAME {
                        found.push((h, Event::Along([p, q], [from, to], sum)));
                    }
                }
            }
        }
        found
    }

    /// The node at a place, a new one if there is none.
    fn node(&mut self, at: Vec2, height: f64, first: usize) -> usize {
        let near = |node: &Node| (node.at - at).length() < POINT;
        if let Some(i) = self.walked.nodes[first..].iter().position(near) {
            return first + i;
        }
        self.walked.nodes.push(Node { at, height });
        self.walked.nodes.len() - 1
    }

    /// Takes the outline apart where something happens, and puts it together anew.
    fn happen(&mut self, h: f64, events: &[Event]) -> Result<()> {
        let first = self.walked.nodes.len();
        let mut cuts: Vec<(usize, f64, usize)> = Vec::new();
        let mut vanished = vec![false; self.pieces.len()];
        let mut ridges: Vec<([usize; 2], [f64; 2], f64)> = Vec::new();
        for event in events {
            match *event {
                Event::Vanish(piece) => {
                    let Some(gone) = self.pieces[piece] else { continue };
                    let side = &self.sides[gone.side];
                    let at = match &side.curve {
                        geom::Curve::Circle { frame, .. } if side.stretch(0.0, h) * side.size < SAME => {
                            super::side::flat(frame.origin)
                        }
                        _ => self.point(&self.corners[gone.ends[0]], h),
                    };
                    self.node(at, h, first);
                    vanished[piece] = true;
                }
                Event::Hit(corner, piece, u) => {
                    let node = self.node(self.point(&self.corners[corner], h), h, first);
                    cuts.push((piece, u, node));
                }
                Event::Touch([p, q], [u, v]) => {
                    let side = self.pieces[p].map(|piece| &self.sides[piece.side]);
                    let at = side.map_or(Vec2::ZERO, |side| side.at(u, h));
                    let node = self.node(at, h, first);
                    cuts.extend([(p, u, node), (q, v, node)]);
                }
                Event::Along(pieces, [from, to], sum) => {
                    let Some(piece) = self.pieces[pieces[0]] else { continue };
                    for u in [from, to] {
                        let at = self.sides[piece.side].at(u, h);
                        let node = self.node(at, h, first);
                        cuts.extend([(pieces[0], u, node), (pieces[1], sum - u, node)]);
                    }
                    ridges.push((pieces, [from, to], sum));
                }
                Event::Open(corner) => {
                    self.node(self.point(&self.corners[corner], h), h, first);
                }
            }
        }
        // The corners that end in one of the nodes
        let mut ends: Vec<Option<usize>> = vec![None; self.corners.len()];
        for (i, corner) in self.corners.iter().enumerate().filter(|(_, corner)| !corner.done) {
            let at = self.point(corner, h);
            let node = self.walked.nodes[first..].iter().position(|node| (node.at - at).length() < 2.0 * POINT);
            ends[i] = node.map(|node| first + node);
        }

        let mut parts = self.apart(h, &cuts, &ends, &vanished);
        if self.open && parts.len() > self.pieces.iter().flatten().count() {
            return Err(Error::refused("with this taper the walls of an open outline run into each other"));
        }
        self.cover(h, &mut parts, &ridges, first);
        let links = self.links(h, &parts, first)?;

        for (i, end) in ends.iter().enumerate() {
            let Some(node) = end else { continue };
            let corner = &mut self.corners[i];
            corner.done = true;
            let track = std::mem::replace(&mut corner.track, Track::Still([0.0; 3]));
            let nodes = [corner.node, *node];
            self.walked.seams.push(Seam { sides: corner.sides, track, nodes, heights: [corner.since, h] });
        }
        // The new pieces
        self.pieces.iter_mut().for_each(|piece| *piece = None);
        let mut numbers = vec![None; parts.len()];
        for (i, part) in parts.iter().enumerate().filter(|(_, part)| !part.gone) {
            let corner = |end: End| if let End::Corner(corner) = end { corner } else { usize::MAX };
            self.pieces.push(Some(Piece { side: part.side, ends: part.ends.map(corner) }));
            let number = self.pieces.len() - 1;
            numbers[i] = Some(number);
            for (end, place) in [(0, 1), (1, 0)] {
                if let End::Corner(corner) = part.ends[end] {
                    self.corners[corner].beside[place] = Some(number);
                }
            }
        }
        for [a, b] in links {
            let node = match (a.map(|a| parts[a].ends[1]), b.map(|b| parts[b].ends[0])) {
                (Some(End::Node(node)), _) | (None, Some(End::Node(node))) => node,
                _ => return Err(Error::broken("a corner of a taper without a place")),
            };
            let u = a.map_or(0.0, |a| parts[a].span[1]);
            let v = b.map_or(u, |b| parts[b].span[0]);
            let u = if a.is_none() { v } else { u };
            self.corner([a, b].map(|part| part.and_then(|part| numbers[part])), [u, v], node)?;
        }
        Ok(())
    }

    /// The pieces, cut at the nodes.
    fn apart(&self, h: f64, cuts: &[(usize, f64, usize)], ends: &[Option<usize>], vanished: &[bool]) -> Vec<Part> {
        let mut parts: Vec<Part> = Vec::new();
        let mut firsts = vec![usize::MAX; self.pieces.len()];
        let mut lasts = vec![usize::MAX; self.pieces.len()];
        for (i, piece) in self.pieces.iter().enumerate() {
            let Some(piece) = piece else { continue };
            let side = &self.sides[piece.side];
            let span = self.span(piece, h);
            let [start, end] = piece.ends.map(|corner| ends[corner].map_or(End::Corner(corner), End::Node));
            let room = POINT / (side.size * side.stretch((span[0] + span[1]) / 2.0, h).abs().max(1e-3));
            let mut own: Vec<(f64, usize)> = cuts.iter().filter(|cut| cut.0 == i).map(|cut| (cut.1, cut.2)).collect();
            own.retain(|(u, node)| {
                let at_start = start == End::Node(*node) && (u - span[0]).abs() < 8.0 * room;
                let at_end = end == End::Node(*node) && (u - span[1]).abs() < 8.0 * room;
                !(at_start || at_end)
            });
            own.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            own.dedup_by(|b, a| a.1 == b.1 && (b.0 - a.0).abs() < 8.0 * room);
            firsts[i] = parts.len();
            let (mut from, mut begin) = (span[0], start);
            for (to, until) in own.into_iter().map(|(u, node)| (u, End::Node(node))).chain([(span[1], end)]) {
                let middle = side.stretch((from + to) / 2.0, h);
                let short = (to - from) * side.size * middle.max(0.0) < 2.0 * POINT;
                let gone = begin == until && matches!(begin, End::Node(_)) && (short || vanished[i]);
                let next = Some(parts.len() + 1);
                let part =
                    Part { side: piece.side, span: [from, to], ends: [begin, until], gone, covered: false, next };
                parts.push(part);
                (from, begin) = (to, until);
            }
            lasts[i] = parts.len() - 1;
        }
        for (i, piece) in self.pieces.iter().enumerate() {
            let Some(piece) = piece else { continue };
            parts[lasts[i]].next = self.corners[piece.ends[1]].beside[1].map(|next| firsts[next]);
        }
        parts
    }

    /// Takes away the parts of two sides that lie on each other, and leaves a level edge there.
    fn cover(&mut self, h: f64, parts: &mut [Part], ridges: &[([usize; 2], [f64; 2], f64)], first: usize) {
        for ([p, q], [from, to], sum) in ridges {
            let [Some(p), Some(q)] = [self.pieces[*p], self.pieces[*q]] else { continue };
            let sides = [p.side, q.side];
            let room = POINT / self.sides[sides[0]].size;
            for (side, [low, high]) in [(sides[0], [*from, *to]), (sides[1], [sum - to, sum - from])] {
                for part in parts.iter_mut().filter(|part| part.side == side && !part.gone) {
                    let [a, b] = part.span;
                    if a > low - 2.0 * room && b < high + 2.0 * room {
                        (part.gone, part.covered) = (true, true);
                    }
                }
            }
            // Every node on the edge belongs to it, also where only one of the two was cut
            let side = &self.sides[sides[0]];
            let on = |number: usize| {
                let node = &self.walked.nodes[number];
                let (mut u, far) = side.foot(node.at, h, [*from, *to])?;
                if let Some(period) = side.period() {
                    u = from - room + (u - from + room).rem_euclid(period);
                }
                (far.abs() < 2.0 * POINT && u > from - 2.0 * room && u < to + 2.0 * room)
                    .then_some((number, [u, sum - u]))
            };
            let mut places: Vec<(usize, [f64; 2])> = (first..self.walked.nodes.len()).filter_map(on).collect();
            // Two sides that both close around have one node, at the start and at the end
            if let [(node, [u, _])] = places[..]
                && side.period().is_some_and(|period| to - from > period - 1e-6)
            {
                places = vec![(node, [u, sum - u]), (node, [u + TAU, sum - u - TAU])];
            }
            places.sort_unstable_by(|a, b| a.1[0].total_cmp(&b.1[0]));
            self.walked.ridges.push(Ridge { sides, places });
        }
    }

    /// Which part goes on into which at the nodes.
    fn links(&self, h: f64, parts: &[Part], first: usize) -> Result<Vec<[Option<usize>; 2]>> {
        let mut links = Vec::new();
        for node in first..self.walked.nodes.len() {
            let at = End::Node(node);
            let live = || parts.iter().enumerate().filter(|(_, part)| !part.gone);
            let ins: Vec<usize> = live().filter(|(_, part)| part.ends[1] == at).map(|(i, _)| i).collect();
            let outs: Vec<usize> = live().filter(|(_, part)| part.ends[0] == at).map(|(i, _)| i).collect();
            // The part that came after this one at the node before
            let after = |i: usize| {
                let mut next = parts[i].next;
                while let Some(part) = next.filter(|next| parts[*next].gone) {
                    if parts[part].covered {
                        return None;
                    }
                    next = parts[part].next;
                }
                next.filter(|next| parts[*next].ends[0] == at)
            };
            match (&ins[..], &outs[..]) {
                ([], []) => {}
                ([a], [b]) => links.push([Some(*a), Some(*b)]),
                ([a], []) if self.open => links.push([Some(*a), None]),
                ([], [b]) if self.open => links.push([None, Some(*b)]),
                ([a, b], [_, _]) if after(*a).is_some() && after(*b).is_some() && after(*a) != after(*b) => {
                    links.extend([[Some(*a), after(*b)], [Some(*b), after(*a)]]);
                }
                _ if ins.len() == outs.len() => {
                    // Seen from the node, the area of a side that arrives lies clockwise beside it, up to the next one
                    let angle = |way: Vec2| way.y.atan2(way.x);
                    let mut arms: Vec<(f64, bool, usize)> = Vec::new();
                    for &i in &ins {
                        let side = &self.sides[parts[i].side];
                        arms.push((angle(-side.direction(parts[i].span[1])), true, i));
                    }
                    for &i in &outs {
                        let side = &self.sides[parts[i].side];
                        arms.push((angle(side.direction(parts[i].span[0])), false, i));
                    }
                    arms.sort_by(|a, b| b.0.total_cmp(&a.0));
                    for k in 0..arms.len() {
                        let (one, two) = (arms[k], arms[(k + 1) % arms.len()]);
                        if one.1 {
                            if two.1 || (one.0 - two.0).abs() < 1e-7 {
                                return Err(missing("a taper on which more than two sides touch in one point"));
                            }
                            links.push([Some(one.2), Some(two.2)]);
                        }
                    }
                }
                _ => {
                    let place = self.walked.nodes[node].at;
                    let text =
                        format!("a taper whose sides do not fit together at {} {}, {h} mm away", place.x, place.y);
                    return Err(missing(&text));
                }
            }
        }
        Ok(links)
    }

    /// Everything that is left goes on to the top.
    fn finish(&mut self) -> Result<()> {
        let h = self.top;
        let mut nodes = vec![usize::MAX; self.corners.len()];
        for i in 0..self.corners.len() {
            if self.corners[i].done {
                continue;
            }
            if self.corners[i].since >= h {
                // It has begun here
                nodes[i] = self.corners[i].node;
                continue;
            }
            let at = self.point(&self.corners[i], h);
            self.walked.nodes.push(Node { at, height: h });
            nodes[i] = self.walked.nodes.len() - 1;
            let corner = &mut self.corners[i];
            let track = corner.track.clone();
            let seam = Seam { sides: corner.sides, track, nodes: [corner.node, nodes[i]], heights: [corner.since, h] };
            self.walked.seams.push(seam);
        }
        let mut seen = vec![false; self.pieces.len()];
        let live = |i: &usize| self.pieces[*i].is_some();
        // Open outlines first, each from its start
        let starts = |i: &usize| self.pieces[*i].is_some_and(|piece| self.corners[piece.ends[0]].beside[0].is_none());
        let all: Vec<usize> = (0..self.pieces.len()).filter(live).collect();
        let order: Vec<usize> = all.iter().copied().filter(starts).chain(all.iter().copied()).collect();
        for begin in order {
            let mut run = Vec::new();
            let mut at = Some(begin);
            while let Some(i) = at.filter(|i| !seen[*i]) {
                seen[i] = true;
                let Some(piece) = self.pieces[i] else { break };
                let span = self.span(&piece, h);
                let side = &self.sides[piece.side];
                if span[1] <= span[0] || side.stretch((span[0] + span[1]) / 2.0, h) <= 0.0 {
                    return Err(Error::broken("a side of a taper runs backwards at its end"));
                }
                if side.period().is_some_and(|period| span[1] - span[0] > period + 1e-6) {
                    return Err(Error::broken("a side of a taper runs more than once around"));
                }
                run.push(Last { side: piece.side, span, nodes: piece.ends.map(|corner| nodes[corner]) });
                at = self.corners[piece.ends[1]].beside[1];
            }
            if !run.is_empty() {
                self.walked.top.push(run);
            }
        }
        Ok(())
    }
}
