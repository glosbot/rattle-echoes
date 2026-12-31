// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that vanish on the way of a skin, and corners that fall apart.
//!
//! All faces move at once, each at its own speed, from where they are to where they shall go. On this way edges become
//! shorter. When one has no length any more, something changes there:
//!
//! - Its two corners become one. Where four or more faces meet in it now, it falls apart into others (`fork`): the two
//!   faces that the edge lay between part, and the two at its ends become neighbours.
//! - A face whose edges have all gone is no more. One that has become a line, as a bevel, leaves an edge between the two
//!   faces beside it; a round one around an axis does so all around.
//! - Two faces that come to lie back to back, as those of a rib that is thinner than two walls, take each other away.
//!   Only inside: outer walls that meet in a slot run into each other, and that is an error with the names of both.
//!
//! So the way is walked from one such event to the next until nothing happens any more before its end. For flat faces the
//! places in between are exact; for others the next event is found among sixteen steps of the way. What happens far
//! from all edges, as when a pocket reaches a floor, is not seen here: `thin` refuses it.
//!
//! The same is known for flat outlines and roofs as the straight skeleton (Aichholzer and Aurenhammer 1995).

mod fork;
mod net;
mod view;

use super::face::Face;
use super::{SAME, missing};
use body::Topology;
use fork::{Around, Fork, fork};
use geom::{Curve, Segment, Surface};
use net::{Net, Side, Wedge};
use num::{Error, Vec3};
use view::{Touch, View};

/// What is left at the end of the way.
pub(super) struct Rest {
    /// Every face keeps its number.
    pub topology: Topology,
    pub smooth: Vec<bool>,
    /// The faces that have vanished.
    pub gone: Vec<bool>,
    /// For each old edge its new number, and for each old corner.
    pub edges: Vec<Option<u32>>,
    pub corners: Vec<u32>,
    /// Where the new corners are.
    pub places: Vec<Vec3>,
}

/// So many steps of the way are looked at when faces are not flat.
const STEPS: usize = 16;
/// The search for the place of an event ends after so many steps.
const SEARCH: usize = 100;
/// The shortest part of the way between an event and the next look.
const NEXT: f64 = 1e-9;

/// Why the way cannot be walked: with an error that says so, or without one when only the caller knows a better word.
type Walked<T> = Result<T, Option<Error>>;

/// Walks the way of all faces. `smooth` says which edges have faces that go on into each other.
pub(super) fn fade(topology: &Topology, faces: &[Face], smooth: &[bool]) -> Walked<Rest> {
    let mut rest = Rest {
        topology: topology.clone(),
        smooth: smooth.to_vec(),
        gone: vec![false; topology.faces.len()],
        edges: (0..topology.edges.len() as u32).map(Some).collect(),
        corners: (0..topology.corners.len() as u32).collect(),
        places: Vec::new(),
    };
    let mut now = 0.0;
    rest.fall_apart(faces, now)?;
    // Each event takes an edge or a face away for good, or turns an edge around
    for _ in 0..4 * topology.edges.len() + 16 {
        let Some((next, short)) = rest.next(faces, now)? else { return rest.arrived(faces) };
        now = next;
        rest.happens(faces, now, &short)?;
        rest.fall_apart(faces, now)?;
    }
    Err(None)
}

/// The faces after a part of their way.
fn part<'a>(faces: &[Face<'a>], part: f64) -> Vec<Face<'a>> {
    faces.iter().map(|face| face.part(part)).collect()
}

/// What has no size any more at an event.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Short {
    Edge(u32),
    /// A face between two edges, one on each side of it or both around an axis.
    Face(usize),
}

impl Rest {
    fn look<T>(&self, faces: &[Face], at: f64, ask: impl Fn(&View) -> Option<T>) -> Option<T> {
        let faces = part(faces, at);
        ask(&View::new(&self.topology, &self.smooth, &faces)?)
    }

    fn measure(&self, view: &View, what: Short) -> Option<f64> {
        match what {
            Short::Edge(edge) => view.length(edge),
            Short::Face(face) => {
                let [one, two] = self.pair(face)?;
                view.across(face, [one.0, two.0])
            }
        }
    }

    /// The two edges of a face that has no more.
    fn pair(&self, face: usize) -> Option<[Side; 2]> {
        let sides: Vec<Side> =
            self.topology.faces[face].loops.iter().flat_map(|border| border.edges.iter().copied()).collect();
        let [one, two] = sides[..] else { return None };
        let [a, b] = [self.beside(one.0, face)?, self.beside(two.0, face)?];
        (a != b && one.0 != two.0).then_some([one, two])
    }

    fn beside(&self, edge: u32, face: usize) -> Option<usize> {
        let faces = &self.topology.edges[edge as usize].faces;
        faces.iter().map(|other| *other as usize).find(|other| *other != face)
    }

    /// Everything that can lose its size, with the sign that it has now.
    fn sizes(&self, faces: &[Face], now: f64) -> Vec<(Short, f64)> {
        let edges = (0..self.topology.edges.len() as u32).map(|edge| (Short::Edge(edge), 1.0));
        let pairs = (0..self.gone.len()).filter(|face| !self.gone[*face] && self.pair(*face).is_some());
        let sign = |face: usize| {
            let size = self.look(faces, now, |view| self.measure(view, Short::Face(face)))?;
            (size.abs() > SAME).then_some((Short::Face(face), size.signum()))
        };
        edges.chain(pairs.filter_map(sign)).collect()
    }

    /// The next event and what is involved, none when there is none before the end.
    fn next(&self, faces: &[Face], now: f64) -> Walked<Option<(f64, Vec<Short>)>> {
        if now >= 1.0 {
            return Ok(None);
        }
        let all = self.sizes(faces, now);
        let flat = |face: usize| self.gone[face] || matches!(faces[face].surface(), Surface::Plane { .. });
        let steps = if (0..faces.len()).all(flat) { 1 } else { STEPS };
        let mut low = now;
        for step in 1..=steps {
            let high = if step == steps { 1.0 } else { now + (1.0 - now) * step as f64 / steps as f64 };
            // At the end nothing may be left that is shorter than what counts as one place
            let least = if step == steps { SAME } else { 0.0 };
            let there = part(faces, high);
            let Some(view) = View::new(&self.topology, &self.smooth, &there) else { return Err(None) };
            let fine = |(what, sign): &(Short, f64)| self.measure(&view, *what).is_some_and(|size| size * sign > least);
            let bad: Vec<(Short, f64)> = all.iter().filter(|size| !fine(size)).copied().collect();
            if bad.is_empty() {
                low = high;
                continue;
            }
            let mut events: Vec<(f64, Short)> = Vec::with_capacity(bad.len());
            for (what, sign) in bad {
                let size = |at: f64| Some(self.look(faces, at, |view| self.measure(view, what))? * sign);
                let at = root(&size, low.max(now + NEXT * (1.0 - now)), high)?;
                // A face around an axis is still wide when one of its borders is no more: that border is the event
                let is_wide = matches!(what, Short::Face(_)) && size(at).is_none_or(|size| size > SAME);
                if !is_wide {
                    events.push((at, what));
                }
            }
            if events.is_empty() {
                return Err(None);
            }
            let first = events.iter().map(|event| event.0).fold(f64::INFINITY, f64::min);
            let mut short: Vec<Short> = events.iter().filter(|event| event.0 == first).map(|event| event.1).collect();
            // What has as little left there goes with it
            let there = part(faces, first);
            let Some(view) = View::new(&self.topology, &self.smooth, &there) else { return Err(None) };
            for (what, sign) in &all {
                let size = self.measure(&view, *what).map(|size| size * sign);
                if !short.contains(what) && size.is_some_and(|size| size < SAME) {
                    short.push(*what);
                }
            }
            return Ok(Some((first, short)));
        }
        Ok(None)
    }

    /// Takes away what has no size any more, and joins what then lies on each other.
    fn happens(&mut self, faces: &[Face], now: f64, short: &[Short]) -> Walked<()> {
        let there = part(faces, now);
        let mut net = Net::new(&self.topology, &self.smooth, &self.gone);
        let view = View::new(&self.topology, &self.smooth, &there).ok_or(None)?;
        let place = |net: &mut Net, corner: u32| {
            if let Some(place) = view.corner(corner) {
                net.topology.corners[corner as usize] = place;
            }
        };
        for what in short {
            if let Short::Edge(edge) = what {
                for corner in self.topology.edges[*edge as usize].corners.into_iter().flatten() {
                    place(&mut net, corner);
                }
            }
        }
        for what in short {
            if let Short::Edge(edge) = what {
                net.shrink(*edge);
            }
        }
        net.sweep();
        // Edges and corners are looked up in the old numbers: `Net` adds new ones only behind them
        let folds = Folds { view: &view, faces, count: self.topology.edges.len() as u32 };
        while folds.fold(&mut net)? {}
        if net.gone.iter().all(|gone| *gone) {
            // The face that most of what vanishes here belongs to
            let touched = |face: &usize| {
                let has = |edge: u32| self.topology.edges[edge as usize].faces.contains(&(*face as u32));
                short.iter().filter(|what| matches!(what, Short::Edge(edge) if has(*edge))).count()
            };
            let Some(last) = (0..faces.len()).rev().max_by_key(touched) else { return Err(None) };
            let (name, far) = (&faces[last].name, faces[last].out.abs());
            let text = format!("no room is left behind walls of {far} mm: {name} vanishes there, and all others too");
            return Err(Some(Error::refused(text)));
        }
        folds.straighten(&mut net)?;
        // A narrow face that only one place of its sides has reached runs into itself there
        if short.iter().any(|what| matches!(what, Short::Face(face) if !net.gone[*face])) {
            return Err(None);
        }
        self.take(net);
        Ok(())
    }

    /// The new numbers.
    fn take(&mut self, net: Net) {
        let (topology, smooth, gone, new) = net.finished();
        for edge in &mut self.edges {
            *edge = edge.and_then(|edge| new.edges[edge as usize]);
        }
        for corner in &mut self.corners {
            *corner = new.corners[*corner as usize];
        }
        (self.topology, self.smooth, self.gone) = (topology, smooth, gone);
    }

    /// Divides the corners whose faces go different ways from here.
    fn fall_apart(&mut self, faces: &[Face], now: f64) -> Walked<()> {
        let there = part(faces, now);
        let mut net = Net::new(&self.topology, &self.smooth, &self.gone);
        let view = View::new(&self.topology, &self.smooth, &there).ok_or(None)?;
        let mut any = false;
        for corner in net.used() {
            let Some(around) = net.around(corner).filter(|around| around.len() > 3) else { continue };
            // Smooth neighbours go the same way; that the others meet them there is asked at the end
            if around.iter().any(|wedge| self.smooth.get(wedge.out.0 as usize).is_some_and(|smooth| *smooth)) {
                continue;
            }
            let place = self.topology.corners[corner as usize];
            let normals = around.iter().map(|wedge| view.normal(wedge.face, place)).collect::<Option<Vec<Vec3>>>();
            let normals = normals.ok_or(None)?;
            let mut all = Vec::with_capacity(around.len());
            for (i, wedge) in around.iter().enumerate() {
                let next = normals[(i + 1) % normals.len()];
                let way = view.way(wedge.out, place, [normals[i], next]).ok_or(None)?;
                all.push(Around { normal: normals[i], out: faces[wedge.face].out, way });
            }
            let same = |a: usize, b: usize| around[a].face == around[b].face;
            let fork = fork(&all, &same).ok_or(None)?;
            if fork.corners > 1 {
                divide(&mut net, corner, place, &around, &fork);
                any = true;
            }
        }
        if any {
            self.take(net);
        }
        Ok(())
    }

    /// The places at the end of the way.
    fn arrived(mut self, faces: &[Face]) -> Walked<Rest> {
        if (0..faces.len()).any(|face| !self.gone[face] && faces[face].vanishes()) {
            return Err(None);
        }
        let view = View::new(&self.topology, &self.smooth, faces).ok_or(None)?;
        let places = (0..self.topology.corners.len() as u32).map(|corner| view.corner(corner));
        let places = places.collect::<Option<Vec<Vec3>>>().ok_or(None)?;
        self.places = places;
        Ok(self)
    }
}

/// Puts the corners and edges of a fork in place of a corner.
fn divide(net: &mut Net, corner: u32, place: Vec3, around: &[Wedge], fork: &Fork) {
    let mut corners = vec![corner];
    corners.extend((1..fork.corners).map(|_| net.corner(place)));
    for (wedge, end) in around.iter().zip(&fork.ends) {
        let (edge, backwards) = wedge.out;
        if let Some(ends) = &mut net.topology.edges[edge as usize].corners {
            ends[usize::from(backwards)] = corners[*end];
        }
    }
    let mut edges = Vec::with_capacity(fork.edges.len());
    for new in &fork.edges {
        // Only a direction to begin with: the edge itself is where its faces cross
        let curve = Segment { curve: Curve::Line { origin: place, direction: new.way }, start: 0.0, end: 1.0 };
        let faces = new.faces.map(|i| around[i].face);
        edges.push(net.edge(curve, faces, new.corners.map(|end| corners[end])));
    }
    for (i, wedge) in around.iter().enumerate() {
        // From the corner of the edge before to that of the edge behind, along the new edges of this face
        let last = fork.ends[i];
        let mut from = fork.ends[(i + around.len() - 1) % around.len()];
        let mut left: Vec<usize> = (0..edges.len()).filter(|e| fork.edges[*e].faces.contains(&i)).collect();
        let mut sides: Vec<Side> = Vec::new();
        while let Some(k) = left.iter().position(|e| fork.edges[*e].corners.contains(&from)).filter(|_| from != last) {
            let e = left.remove(k);
            let [one, two] = fork.edges[e].corners;
            sides.push((edges[e], one != from));
            from = if one == from { two } else { one };
        }
        net.insert(wedge, &sides);
    }
}

/// Finds what lies on each other at an event.
struct Folds<'a> {
    view: &'a View<'a>,
    faces: &'a [Face<'a>],
    /// How many edges the view knows.
    count: u32,
}

impl Folds<'_> {
    fn known(&self, side: Side) -> Walked<Side> {
        if side.0 < self.count { Ok(side) } else { Err(None) }
    }

    /// Do two edges lie on each other? Both have the same corners, or none.
    fn meet(&self, one: Side, two: Side) -> bool {
        let on = |share: f64| {
            let place = self.view.place(one.0, share)?;
            self.view.on(two.0, place)
        };
        [0.25, 0.5, 0.75].into_iter().all(|share| on(share).is_some())
    }

    /// Joins the first pair of sides that lie on each other; false when there is none.
    fn fold(&self, net: &mut Net) -> Walked<bool> {
        for face in net.faces().collect::<Vec<_>>() {
            let loops = net.topology.faces[face].loops.clone();
            // Around an axis, or a cap without width
            if let [one, two] = &loops[..]
                && let ([one], [two]) = (&one.edges[..], &two.edges[..])
                && net.end(*one).is_none()
                && net.end(*two).is_none()
                && one.0 != two.0
                && self.meet(self.known(*one)?, self.known(*two)?)
            {
                let edge = net.join(*one, *two).ok_or(None)?;
                net.drop_face(face);
                self.settle(net, edge)?;
                return Ok(true);
            }
            for (number, border) in loops.iter().enumerate() {
                if let [one, two] = border.edges[..]
                    && one.0 != two.0
                    && self.meet(self.known(one)?, self.known(two)?)
                {
                    let edge = net.join(one, two).ok_or(None)?;
                    net.drop_border(face, number);
                    self.settle(net, edge)?;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// What kind of edge two others have left.
    fn settle(&self, net: &mut Net, edge: u32) -> Walked<()> {
        let [one, two] = net.topology.edges[edge as usize].faces[..] else { return Err(None) };
        let [one, two] = [one as usize, two as usize];
        if one == two {
            net.dissolve(edge);
            net.sweep();
            return Ok(());
        }
        let place = self.view.place(edge, 0.5).ok_or(None)?;
        match self.view.touch([one, two], place).ok_or(None)? {
            Touch::Sharp => Ok(()),
            Touch::Smooth => {
                net.smooth[edge as usize] = true;
                let (a, b) = (&self.faces[one], &self.faces[two]);
                if (a.out - b.out).abs() > SAME {
                    return Err(Some(missing(&format!(
                        "a step that is lower than the wall behind it, where {} and {} pass each other",
                        a.name, b.name
                    ))));
                }
                Ok(())
            }
            Touch::BackToBack => self.close(net, edge, [one, two]),
        }
    }

    /// Two faces lie back to back, with an edge between them. When they cover each other they are no more.
    fn close(&self, net: &mut Net, edge: u32, both: [usize; 2]) -> Walked<()> {
        let into = || {
            let [a, b] = both.map(|face| &self.faces[face].name);
            let far = both.map(|face| self.faces[face].out.abs()).into_iter().fold(0.0, f64::max);
            Some(missing(&format!("walls of {far} mm that run into each other, behind {a} and {b}")))
        };
        // A rib that is thinner than two walls becomes solid. A slot between two outer walls would be filled instead
        if both.map(|face| self.faces[face].out).iter().sum::<f64>() > 0.0 {
            return Err(into());
        }
        let sides = both.map(|face| net.sides(face).into_iter().filter(|side| side.0 != edge).collect::<Vec<Side>>());
        let mut open = sides[1].clone();
        let mut pairs = Vec::with_capacity(sides[0].len());
        for side in &sides[0] {
            let own = self.known(*side)?;
            let fits = |other: &Side| {
                other.0 < self.count
                    && self.meet(own, *other)
                    && self.meet(*other, own)
                    && [(net.start(own), net.end(*other)), (net.end(own), net.start(*other))].into_iter().all(|ends| {
                        let (Some(a), Some(b)) = ends else { return ends == (None, None) };
                        let near = |corner: u32| self.view.corner(corner);
                        a == b || near(a).zip(near(b)).is_some_and(|(a, b)| (a - b).length() < SAME)
                    })
            };
            let Some(k) = open.iter().position(fits) else { return Err(into()) };
            pairs.push((own, open.remove(k)));
        }
        if !open.is_empty() {
            return Err(into());
        }
        let mut left = Vec::with_capacity(pairs.len());
        for (one, two) in pairs {
            left.push(net.join(one, two).ok_or(None)?);
        }
        both.into_iter().for_each(|face| net.drop_face(face));
        net.take_away(edge);
        for edge in left {
            self.settle(net, edge)?;
        }
        Ok(())
    }

    /// Two edges between the same two faces, one after the other, are one when they lie on one line or circle.
    fn straighten(&self, net: &mut Net) -> Walked<()> {
        for corner in net.used() {
            let Some(around) = net.around(corner) else { continue };
            let [one, two] = around[..] else { continue };
            if one.face == two.face {
                return Err(None);
            }
            net.unbend(one.into, one.out).ok_or(None)?;
        }
        Ok(())
    }
}

/// The last place of the way at which a size is above 0, or so close to it that it makes no difference.
fn root(size: &dyn Fn(f64) -> Option<f64>, mut low: f64, mut high: f64) -> Walked<f64> {
    let (mut first, mut last) = (size(low), size(high));
    if first.is_none() {
        return Err(None);
    }
    if first.is_some_and(|first| first <= 0.0) {
        return Ok(low);
    }
    if last.is_some_and(|last| last > 0.0) {
        return Ok(high);
    }
    for step in 0..SEARCH {
        let next = match (first, last) {
            (Some(a), Some(b)) if step % 3 != 2 => low + (high - low) * (a / (a - b)),
            _ => (low + high) / 2.0,
        };
        if next <= low || next >= high {
            break;
        }
        let there = size(next);
        match there {
            Some(size) if size.abs() < 1e-12 => return Ok(next),
            Some(size) if size > 0.0 => (low, first) = (next, there),
            _ => (high, last) = (next, there),
        }
    }
    Ok(low)
}

/// Do the edges of a body fit together at the end of the way, as far as their number and order go? A narrow face around
/// an axis whose two borders have passed each other has no corner that would show it.
pub(super) fn turns_over(topology: &Topology, faces: &[Face], smooth: &[bool]) -> Option<usize> {
    let rest = Rest {
        topology: topology.clone(),
        smooth: smooth.to_vec(),
        gone: faces.iter().map(Face::vanishes).collect(),
        edges: Vec::new(),
        corners: Vec::new(),
        places: Vec::new(),
    };
    let is_round = |edge: u32| topology.edges[edge as usize].corners.is_none();
    let pairs = (0..faces.len()).filter(|face| {
        !rest.gone[*face] && rest.pair(*face).is_some_and(|pair| pair.iter().all(|side| is_round(side.0)))
    });
    let size = |face: usize, at: f64| rest.look(faces, at, |view| rest.measure(view, Short::Face(face)));
    pairs.into_iter().find(|face| {
        let [before, after] = [size(*face, 0.0), size(*face, 1.0)];
        before.zip(after).is_some_and(|(before, after)| before.abs() > SAME && before * after <= 0.0)
    })
}
