// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a rounding ends: at the faces that stand across its edges.
//!
//! The ball rolls on along the surfaces of the two faces beside the edges, as if these had no end, and the faces across
//! cut off what it leaves. Where the ball adds material they grow, and where it takes some away they shrink. An edge
//! between two of these faces gets longer or shorter until it meets the rounding, or it goes away.
//!
//! Measured on one body of Fusion, at an inner edge: a face beside the edge ended before the edge did, at a flat face,
//! and Fusion cut the rounding off at that face instead of rolling the ball around the end of the first one.

use super::super::site::Sight;
use super::super::{SAME, missing};
use super::ball::{Place, Side};
use super::band::across as way_across;
use super::rest::Rest;
use super::roll::{STEP, Stop, Stretch, Touch, Walk, Way, reach};
use super::trace::{Rolling, Slope, common, through};
use body::Topology;
use geom::{Curve, Segment, angle_near};
use num::{Error, Result, Vec3};

/// The ball rolls on over at most so many times its radius. Where a face across lies almost along the edges, the rounding
/// gets narrower and narrower there: at 5 degrees over 11 times the radius.
const LONGEST: f64 = 40.0;

/// The end of a rounding. Seen on the way out, everything is in order from the left to the right.
pub(super) struct Cap {
    /// The faces across, each with the border that the rounding gives it, from knot to knot.
    pub cuts: Vec<(u32, Segment)>,
    /// One more than there are faces across: where the borders between the faces beside and across meet the rounding.
    pub knots: Vec<Knot>,
    /// Edges of which nothing is left.
    pub gone: Vec<u32>,
    /// The ball where the end begins: there it leaves the first of the two faces.
    pub begin: Place,
    /// So many places of the way lie behind that.
    pub behind: usize,
    /// The ball on which it ends, where edges branch. Then there are no faces across.
    pub rest: Option<Rest>,
}

pub(super) struct Knot {
    pub edge: u32,
    pub place: Vec3,
    pub now: Now,
}

/// What becomes of an edge that ends at a rounding.
pub(super) enum Now {
    /// It ends at this parameter.
    Shorter(f64),
    /// It goes on from the corner with this number along this curve.
    Longer(u32, Segment),
}

/// Where a face beside the edges ends for the ball.
struct Exit {
    edge: u32,
    /// The parameter on the edge. None when the edge ends before the ball reaches it.
    at: Option<f64>,
    place: Place,
}

/// An edge, walked away from the corner where the rounding ends.
struct Leaving {
    edge: u32,
    corner: u32,
    from: f64,
    to: f64,
    along: Vec3,
}

fn odd() -> Error {
    missing("a rounding along an ellipse or a spline that ends in a corner of this kind")
}

fn long() -> Error {
    missing("a rounding that leaves the face beside it long before its end")
}

impl Leaving {
    fn new(topology: &Topology, (edge, backwards): (u32, bool)) -> Result<Leaving> {
        let known = &topology.edges[edge as usize];
        let curve = &known.curve;
        let [start, end] = known.corners.ok_or_else(odd)?;
        let (corner, from, to) =
            if backwards { (end, curve.end, curve.start) } else { (start, curve.start, curve.end) };
        let along = curve.curve.tangent(from).ok_or_else(|| Error::broken("an edge stands still"))?;
        Ok(Leaving { edge, corner, from, to, along: if to >= from { along } else { -along } })
    }
}

impl<'a> Way<'a, '_> {
    /// Rolls the ball from a place on an open chain to its end.
    pub fn out(&self, mut touches: [Touch; 2], mut from: Place, mut along: Vec3) -> Result<(Vec<Stretch>, Cap)> {
        let mut stretches = Vec::new();
        let mut last: Option<Stop> = None;
        let mut length = 0.0;
        while length < self.longest() {
            let Walk { places, stop, folds } = self.stretch(touches, from, along, last.as_ref())?;
            if !folds.is_empty() {
                return Err(missing("a rounding in a narrow bend on edges that do not come back to where they begin"));
            }
            length += places.windows(2).map(|pair| (pair[1].centre - pair[0].centre).length()).sum::<f64>();
            let stop = stop.ok_or_else(|| Error::broken("a ball comes back on a chain with two ends"))?;
            along = self.arriving(&places, along)?;
            if let (Some(rest), [Touch::Face(left), Touch::Face(right)]) = (&self.ring.rests[1], touches) {
                let last_faces = self.ring.faces.last() == Some(&[left, right]);
                let mut rolling = Rolling::new(self, self.sides(touches), places.clone(), along);
                if last_faces && let Some(cap) = rest.cap(&mut rolling, [left, right], self.ring.radius)? {
                    stretches.push(Stretch {
                        touches,
                        places: rolling.places,
                        stops: [last, None],
                        creases: [None, None],
                    });
                    return Ok((stretches, cap));
                }
            }
            if Sight::new(self.shapes, self.topology, stop.edge, stop.at)?.smooth() {
                stretches.push(Stretch { touches, places, stops: [last, Some(stop)], creases: [None, None] });
                touches[stop.side] = self.beyond(touches, &stop)?;
                (from, last) = (stop.place, Some(stop));
                continue;
            }
            if self.ring.rests[1].is_some() {
                return Err(missing(
                    "a rounding along edges that branch, whose ball leaves a face before it comes to rest",
                ));
            }
            self.fits_beside(&stop, along)?;
            let mut rolling = Rolling::new(self, self.sides(touches), places, along);
            let cap = match self.ring.across[1] {
                Some(across) => self.turned_cap(&mut rolling, touches, &stop, across)?,
                None => self.cap(&mut rolling, touches, &stop)?,
            };
            stretches.push(Stretch { touches, places: rolling.places, stops: [last, None], creases: [None, None] });
            return Ok((stretches, cap));
        }
        // Behind the edges it finds only faces that go on into each other.
        Err(missing("a rounding that finds no face across the end of its edges"))
    }

    /// The end of the chain, once the ball has come to an edge that it cannot cross.
    fn cap(&self, rolling: &mut Rolling, touches: [Touch; 2], stop: &Stop) -> Result<Cap> {
        let (Some((edge, _)), Some(faces)) = (self.ring.edges.last(), self.ring.faces.last()) else {
            return Err(Error::broken("a chain without edges"));
        };
        if touches != faces.map(Touch::Face) {
            return Err(long());
        }
        let mut beside = [self.steps(faces[0], *edge)?, self.steps(faces[1], *edge)?];
        // On the right the border runs towards the chain.
        beside[1] = beside[1].iter().rev().map(|(edge, backwards)| (*edge, !backwards)).collect();
        let exits = self.exits(rolling, touches, stop, &beside)?;
        let mut gone = Vec::new();
        for side in 0..2 {
            let passed = beside[side].iter().position(|(edge, _)| *edge == exits[side].edge);
            let passed = passed.ok_or_else(|| missing("a rounding that divides a face beside its edges"))?;
            gone.extend(beside[side][..passed].iter().map(|(edge, _)| *edge));
        }
        let (across, knots) = self.knots(rolling, *faces, &exits, &mut gone)?;
        self.closed(rolling, &exits.map(|exit| exit.place), &across, knots, gone)
    }

    /// The end where the ball leaves the faces beside the edges at these `exits`, with the borders of the faces across.
    pub fn closed(
        &self,
        rolling: &mut Rolling,
        exits: &[Place; 2],
        across: &[u32],
        knots: Vec<Knot>,
        gone: Vec<u32>,
    ) -> Result<Cap> {
        let step = rolling.step();
        let law = self.ring.law.as_ref();
        let far = |place: &Place, exit: &Place| match law {
            Some(law) => law.between(place.at, exit.at).abs(),
            None => (place.centre - exit.centre).length(),
        };
        let reached = |place: &Place| exits.iter().any(|exit| far(place, exit) < step);
        let first = rolling.places.iter().position(reached).unwrap_or(0);
        let begin = rolling.places[first];
        let mut needed = exits.to_vec();
        let mut cuts = Vec::new();
        for (face, ends) in across.iter().zip(knots.windows(2)) {
            let (curve, balls) = self.cut(rolling, *face, [ends[0].place, ends[1].place])?;
            needed.extend(balls);
            cuts.push((*face, curve));
        }
        rolling.end_at(&needed)?;
        Ok(Cap { cuts, knots, gone, begin, behind: rolling.places.len().saturating_sub(first), rest: None })
    }

    /// The border of a face behind one of its edges, once around, with "walked from its end to its start".
    fn steps(&self, face: u32, edge: u32) -> Result<Vec<(u32, bool)>> {
        for border in &self.topology.faces[face as usize].loops {
            if let Some(at) = border.edges.iter().position(|(other, _)| *other == edge) {
                return Ok(border.edges[at + 1..].iter().chain(&border.edges[..at]).copied().collect());
            }
        }
        Err(Error::broken("a face does not know its own edge"))
    }

    fn other_face(&self, edge: u32, face: u32) -> Result<u32> {
        let mut faces = self.topology.edges[edge as usize].faces.iter().copied();
        faces.find(|other| *other != face).ok_or_else(odd)
    }

    fn face(&self, face: u32) -> Side<'a> {
        self.side(Touch::Face(face))
    }

    /// Does an edge run along between the ball and the chain, from a corner there?
    fn hidden(&self, rolling: &mut Rolling, leaving: &Leaving, sides: &[usize]) -> Option<bool> {
        let corner = self.topology.corners[leaving.corner as usize];
        let sign = reach(self.ring).signum();
        let mut all = true;
        for side in sides {
            let (distance, out) = rolling.look(*side, corner)?;
            all &= distance * sign > SAME || out.dot(leaving.along) * sign > 1e-6;
        }
        Some(all)
    }

    /// Where the ball leaves the faces on the left and on the right. It has already left one of them. `beside` are the
    /// borders of these faces behind the end of the chain, walked away from there.
    fn exits(
        &self,
        rolling: &mut Rolling,
        touches: [Touch; 2],
        stop: &Stop,
        beside: &[Vec<(u32, bool)>; 2],
    ) -> Result<[Exit; 2]> {
        let mut away = [false; 2];
        let mut next = Vec::new();
        for side in 0..2 {
            let leaving = Leaving::new(self.topology, *beside[side].first().ok_or_else(odd)?)?;
            away[side] = !self.hidden(rolling, &leaving, &[1 - side]).ok_or_else(odd)?;
            next.push(leaving);
        }
        if away[stop.side] {
            return Err(odd());
        }
        let one = Exit { edge: stop.edge, at: Some(stop.at), place: stop.place };
        let side = 1 - stop.side;
        let other = if away[side] {
            let face = match touches[side] {
                Touch::Face(face) => self.other_face(next[side].edge, face)?,
                Touch::Edge(_) => return Err(odd()),
            };
            Exit { edge: next[side].edge, at: None, place: self.passing(rolling, side, face, next[side].corner)? }
        } else {
            self.leaving(rolling, touches, side)?
        };
        Ok(if stop.side == 0 { [one, other] } else { [other, one] })
    }

    /// The ball at the edge where it leaves the face on this side.
    fn leaving(&self, rolling: &mut Rolling, touches: [Touch; 2], side: usize) -> Result<Exit> {
        let stops: Vec<Stop> = self.stops(touches)?.into_iter().filter(|stop| stop.side == side).collect();
        let step = rolling.step();
        for _ in 0..(LONGEST / STEP) as u32 {
            let last = rolling.last()?;
            let along = rolling.along;
            let ahead = |stop: &'_ Stop| {
                let part = self.ahead(&last, &stop.place, along, step)?;
                (part > -SAME && part <= step).then_some((part, *stop))
            };
            if let Some((_, stop)) = stops.iter().filter_map(ahead).min_by(|a, b| a.0.total_cmp(&b.0)) {
                if Sight::new(self.shapes, self.topology, stop.edge, stop.at)?.smooth() {
                    return Err(missing("a rounding that ends where one face beside it goes on into another"));
                }
                return Ok(Exit { edge: stop.edge, at: Some(stop.at), place: stop.place });
            }
            rolling.on(step)?;
        }
        Err(long())
    }

    /// The ball where its touch on one side comes through the surface of a face across, which has the end of the chain
    /// as a corner.
    pub fn passing(&self, rolling: &mut Rolling, side: usize, face: u32, corner: u32) -> Result<Place> {
        let mut across = self.face(face);
        let (_, forward) = self.ring.at(self.topology, self.ring.edges.len() - 1, 1.0)?;
        let (_, out) = across.look(self.topology.corners[corner as usize]).ok_or_else(odd)?;
        if out.dot(forward).abs() < 1e-3 {
            return Err(odd());
        }
        let mut passed = |place: &Place| {
            let distance = across.look(place.touch[side]).map(|(distance, _)| distance * out.dot(forward).signum());
            distance.map(|distance| distance >= 0.0).ok_or_else(odd)
        };
        for _ in 0..(LONGEST / STEP) as u32 {
            if passed(&rolling.last()?)? {
                break;
            }
            rolling.on(rolling.step())?;
        }
        let mut before = rolling.places.len();
        while before > 0 && passed(&rolling.places[before - 1])? {
            before -= 1;
        }
        if before == rolling.places.len() {
            return Err(long());
        }
        if before == 0 {
            return Err(odd());
        }
        let ends = [rolling.places[before - 1], rolling.places[before]];
        let (mut low, mut high, mut found) = (0.0, 1.0, ends[1]);
        for _ in 0..50 {
            let middle = (low + high) / 2.0;
            let place = rolling.between(ends, middle).ok_or_else(odd)?;
            if passed(&place)? {
                (high, found) = (middle, place);
            } else {
                low = middle;
            }
        }
        Ok(found)
    }

    /// The faces across, and where the edges between them meet the rounding.
    fn knots(
        &self,
        rolling: &mut Rolling,
        beside: [u32; 2],
        exits: &[Exit; 2],
        gone: &mut Vec<u32>,
    ) -> Result<(Vec<u32>, Vec<Knot>)> {
        const MOST: usize = 20;
        let step = |side: usize| {
            let steps = self.topology.faces[beside[side] as usize].loops.iter().flat_map(|border| &border.edges);
            let step = steps.into_iter().find(|(edge, _)| *edge == exits[side].edge).copied();
            step.ok_or_else(|| Error::broken("a face does not know its own edge"))
        };
        // Walked away from the rounding: on the left as in the border of the face, on the right against it
        let first = step(0)?;
        let last = step(1).map(|(edge, backwards)| (edge, !backwards))?;
        'again: for _ in 0..MOST {
            let mut across = vec![self.other_face(first.0, beside[0])?];
            let mut knots = vec![self.outer_knot(&exits[0], 0, first, [beside[0], across[0]])?];
            let mut before = first.0;
            while across.len() < MOST {
                let face = across[across.len() - 1];
                let mut steps = self.steps(face, before)?.into_iter();
                let next = steps.find(|(edge, _)| !gone.contains(edge));
                let next = next.ok_or_else(|| missing("a rounding that covers a whole face across its edges"))?;
                let other = self.other_face(next.0, face)?;
                if next == last && other == beside[1] {
                    knots.push(self.outer_knot(&exits[1], 1, next, [face, other])?);
                    return Ok((across, knots));
                }
                let Some(knot) = self.knot(rolling, next, [face, other])? else {
                    gone.push(next.0);
                    continue 'again;
                };
                knots.push(knot);
                across.push(other);
                before = next.0;
            }
            break;
        }
        Err(odd())
    }

    /// A knot at the border of one of the two faces that the ball touches.
    fn outer_knot(&self, exit: &Exit, side: usize, step: (u32, bool), faces: [u32; 2]) -> Result<Knot> {
        let place = exit.place.touch[side];
        let now = match exit.at {
            Some(at) => Now::Shorter(at),
            None => self.longer(&Leaving::new(self.topology, step)?, faces, place)?,
        };
        Ok(Knot { edge: exit.edge, place, now })
    }

    /// Where an edge between two faces across meets the rounding. None when nothing is left of it.
    fn knot(&self, rolling: &mut Rolling, step: (u32, bool), faces: [u32; 2]) -> Result<Option<Knot>> {
        const STEPS: u32 = 64;
        let leaving = Leaving::new(self.topology, step)?;
        let edge = leaving.edge;
        let curve = &self.topology.edges[edge as usize].curve.curve;
        if self.hidden(rolling, &leaving, &[0, 1]).ok_or_else(odd)? {
            let at = |part: f64| leaving.from + (leaving.to - leaving.from) * part;
            let mut inside = |part: f64| rolling.gap(curve.point(at(part))).map(|(gap, _)| gap < 0.0);
            for number in 1..=STEPS {
                let (mut low, mut high) =
                    (f64::from(number - 1) / f64::from(STEPS), f64::from(number) / f64::from(STEPS));
                if !inside(high).ok_or_else(odd)? {
                    continue;
                }
                for _ in 0..50 {
                    let middle = (low + high) / 2.0;
                    if inside(middle).ok_or_else(odd)? { high = middle } else { low = middle }
                }
                let at = at(high);
                return Ok(Some(Knot { edge, place: curve.point(at), now: Now::Shorter(at) }));
            }
            return Ok(None);
        }
        let mut sides = faces.map(|face| self.face(face));
        let corner = self.topology.corners[leaving.corner as usize];
        let place = common(corner, |p| Some([sides[0].look(p)?, sides[1].look(p)?, rolling.gap(p)?]));
        let place = place.filter(|place| (*place - corner).dot(leaving.along) < 0.0).ok_or_else(odd)?;
        Ok(Some(Knot { edge, place, now: self.longer(&leaving, faces, place)? }))
    }

    /// An edge between two faces goes on beyond its corner to a place.
    fn longer(&self, leaving: &Leaving, faces: [u32; 2], to: Vec3) -> Result<Now> {
        let curve = &self.topology.edges[leaving.edge as usize].curve.curve;
        if !matches!(curve, Curve::Spline(_)) {
            let near = curve.nearest(to);
            let end = if curve.period().is_some() { angle_near(near, leaving.from) } else { near };
            if (curve.point(end) - to).length() < SAME {
                return Ok(Now::Longer(leaving.corner, Segment { curve: curve.clone(), start: leaving.from, end }));
            }
        }
        Ok(Now::Longer(leaving.corner, self.along_both(leaving.corner, faces, to)?))
    }

    /// The curve on two faces from a corner to a place.
    pub fn along_both(&self, corner: u32, faces: [u32; 2], to: Vec3) -> Result<Segment> {
        let mut sides = faces.map(|face| self.face(face));
        through(self.topology.corners[corner as usize], to, |guess, on, normal| {
            common(guess, |p| Some([sides[0].look(p)?, sides[1].look(p)?, plane(p, on, normal)]))
        })
    }

    /// The border between the rounding and a face across, and some places of the ball that leaves it.
    fn cut(&self, rolling: &mut Rolling, face: u32, [from, to]: [Vec3; 2]) -> Result<(Segment, Vec<Place>)> {
        let mut across = self.face(face);
        let [one, other] = [rolling.beside(from).ok_or_else(odd)?, rolling.beside(to).ok_or_else(odd)?];
        if (one.centre - other.centre).length() < 1e-9 {
            // The face may stand square to the way. Then one ball leaves the whole border.
            let arc = way_across(self.ring, &Place { touch: [from, to], ..one })?;
            let on = |part: f64| across.look(arc.curve.point(arc.end * part)).is_some_and(|(far, _)| far.abs() < 1e-9);
            if [0.25, 0.5, 0.75].into_iter().all(on) {
                return Ok((arc, vec![one]));
            }
        }
        let mut balls = vec![one, other];
        let curve = through(from, to, |guess, on, normal| {
            let place = common(guess, |p| Some([across.look(p)?, rolling.gap(p)?, plane(p, on, normal)]))?;
            balls.push(rolling.beside(place)?);
            Some(place)
        })?;
        Ok((curve, balls))
    }
}

/// How far a place is from the plane through `on` with this normal.
fn plane(p: Vec3, on: Vec3, normal: Vec3) -> Slope {
    ((p - on).dot(normal), normal)
}
