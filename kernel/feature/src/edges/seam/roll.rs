// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way of a ball along a chain of edges.

use super::super::site::{Sight, Sights};
use super::super::{SAME, agree, missing};
use super::ball::{Finders, Place, Side, settle};
use super::band::NEAR;
use super::hollow::{Crease, Fold, SLIGHT};
use super::ring::Ring;
use body::{Shapes, Topology};
use geom::Surface;
use num::{Error, Result, Vec3};

/// How far the ball moves in one step, as a part of its radius.
pub(super) const STEP: f64 = 1.0 / 16.0;

/// Where the ball is farther away after a step than so many steps, it lost its way.
pub(super) const FAR: f64 = 1.5;

/// Where two faces go on into each other with a slight bend, the ball jumps from one to the other. A jump of up to this
/// length, in millimetres, is no more than `band` leaves between the ball and the surface behind it.
pub(super) const JUMP: f64 = 4.0 * NEAR;

pub(super) const LOST: &str = "a rounding whose ball loses the faces beside its edges";

/// What a ball touches on one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Touch {
    Face(u32),
    Edge(u32),
}

/// Where the place that the ball touches reaches an edge at the end of a face: there it touches both. Or where that
/// place turns back on an edge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stop {
    /// 0 on the left of the way, 1 on the right.
    pub side: usize,
    pub edge: u32,
    /// The parameter on the edge.
    pub at: f64,
    face: u32,
    pub place: Place,
}

impl Stop {
    fn same(&self, other: &Stop) -> bool {
        (self.side, self.edge) == (other.side, other.edge) && (self.place.centre - other.place.centre).length() < SAME
    }
}

/// A part of the way on which the ball touches the same two sides.
#[derive(Clone, Debug)]
pub(super) struct Stretch {
    /// On the left and on the right of the way.
    pub touches: [Touch; 2],
    /// Some places on it, in walking order, with those at its ends.
    pub places: Vec<Place>,
    /// Its ends. None where the chain ends, and at a crease. Also none when the ball comes back to where it began without
    /// any stop; the last place is the first one again.
    pub stops: [Option<Stop>; 2],
    /// The creases at its ends.
    pub creases: [Option<Crease>; 2],
}

/// The way of the ball up to a stop, or back to where it began.
pub(super) struct Walk {
    pub places: Vec<Place>,
    pub stop: Option<Stop>,
    /// Where it went through bends that are narrower than the ball.
    pub folds: Vec<Fold>,
}

impl Place {
    /// The same place on the way back, where left is right.
    pub fn turned(&self) -> Place {
        let ([left, right], [one, other]) = (self.out, self.touch);
        Place { out: [right, left], touch: [other, one], ..*self }
    }
}

impl Stretch {
    /// The same stretch on the way back.
    pub fn turned(&self) -> Stretch {
        let turned = |stop: Stop| Stop { side: 1 - stop.side, place: stop.place.turned(), ..stop };
        let ([left, right], [from, to]) = (self.touches, self.stops);
        let [first, last] = self.creases.each_ref().map(|crease| crease.as_ref().map(Crease::turned));
        Stretch {
            touches: [right, left],
            places: self.places.iter().rev().map(Place::turned).collect(),
            stops: [to.map(turned), from.map(turned)],
            creases: [last, first],
        }
    }

    /// Does it come back to where it began, without a border in between?
    pub fn whole_ring(&self) -> bool {
        self.stops[0].is_none() && self.creases[0].is_none()
    }
}

/// How far outside of the body the centre of the ball lies.
pub(super) fn reach(ring: &Ring) -> f64 {
    ring.sign() * ring.radius
}

pub(super) struct Way<'a, 'b> {
    pub shapes: &'a Shapes,
    pub topology: &'a Topology,
    pub finders: &'b Finders<'a>,
    pub ring: &'b Ring,
}

/// Rolls the ball once around a closed chain. Its stretches follow each other; each begins where the one before ends.
pub(super) fn roll(way: &Way) -> Result<Vec<Stretch>> {
    let (mut touches, start, along) = way.start()?;
    let Walk { places, stop, folds } = way.stretch(touches, start, along, None)?;
    // The way begins at the first stop, because the place where the ball was put down is no border.
    let Some(first) = stop else {
        let stretch = Stretch { touches, places, stops: [None; 2], creases: [None, None] };
        return way.creased(vec![(stretch, folds)]);
    };
    let mut along = way.arriving(&places, along)?;
    let mut stretches: Vec<(Stretch, Vec<Fold>)> = Vec::new();
    let mut from = first;
    while stretches.len() < 1000 {
        touches[from.side] = way.beyond(touches, &from)?;
        let Walk { mut places, stop, folds } = way.stretch(touches, from.place, along, Some(&from))?;
        let mut stop = stop.ok_or_else(|| Error::broken("a ball rolls on without end"))?;
        let back = stop.same(&first);
        if back {
            places.pop();
            places.push(first.place);
            stop = first;
        }
        along = way.arriving(&places, along)?;
        let stretch = Stretch { touches, places, stops: [Some(from), Some(stop)], creases: [None, None] };
        stretches.push((stretch, folds));
        if back {
            return way.creased(stretches);
        }
        from = stop;
    }
    Err(Error::broken("a ball does not come back to where it began"))
}

impl<'a> Way<'a, '_> {
    pub fn side(&self, touch: Touch) -> Side<'a> {
        Side::new(self.shapes, self.topology, self.finders, touch, self.ring.outer)
    }

    pub fn sides(&self, touches: [Touch; 2]) -> [Side<'a>; 2] {
        touches.map(|touch| self.side(touch))
    }

    /// Can there be a bend that is narrower than the ball between the last of these places? The ball would touch both
    /// walls of it at once, and the place that it touches jumps from one to the other. In a wide bend that place moves
    /// evenly. The deeper a narrow bend, the farther the walls are apart.
    pub fn jumps(&self, touch: Touch, side: usize, places: &[Place]) -> bool {
        let steps = places.windows(2).map(|pair| {
            let [centre, touch] = [pair[1].centre - pair[0].centre, pair[1].touch[side] - pair[0].touch[side]];
            (centre.length(), touch.length() / centre.length())
        });
        let steps: Vec<(f64, f64)> = steps.collect();
        let Some((step, _)) = steps.last() else { return false };
        let (least, most) =
            steps.iter().fold((f64::INFINITY, 0.0f64), |(l, m), (_, fast)| (l.min(*fast), m.max(*fast)));
        matches!(touch, Touch::Face(_)) && (most - least) * step > (8.0 * self.ring.radius * SLIGHT).sqrt()
    }

    /// The same sides, to be looked at from near this place.
    pub fn beside(&self, touches: [Touch; 2], place: &Place) -> [Side<'a>; 2] {
        let mut sides = self.sides(touches);
        for (side, touch) in sides.iter_mut().zip(place.touch) {
            side.look(touch);
        }
        sides
    }

    /// The ball a step farther on.
    fn next(&self, sides: &mut [Side; 2], here: &Place, step: Vec3) -> Option<Place> {
        if let Some(law) = &self.ring.law {
            return self.grown(law, sides, here, step);
        }
        let guess = here.centre + step;
        let next = settle(sides, guess, guess, step.unit()?, reach(self.ring))?;
        ((next.centre - here.centre).length() < FAR * step.length()).then_some(next)
    }

    /// The direction of the way at a place, from the two that are possible the one that goes on like `before`.
    pub fn onwards(&self, place: &Place, before: Vec3) -> Result<Vec3> {
        let across = place.along()?;
        let along = self.ring.law.as_ref().map_or(Some(across), |law| Some(law.at(place.at)?.1));
        let along = along.ok_or_else(|| Error::broken("an edge stands still"))?;
        Ok(if along.dot(before) < 0.0 { -along } else { along })
    }

    /// The direction in which the ball reaches the last of these places.
    pub fn arriving(&self, places: &[Place], before: Vec3) -> Result<Vec3> {
        match places {
            [.., one, last] => self.onwards(last, last.centre - one.centre),
            _ => Ok(before),
        }
    }

    /// What the ball touches behind a stop.
    ///
    /// Chosen: at the end of a face whose edge sticks out towards the ball, the ball goes on around that edge until it
    /// touches the next face. It could also go on as if the face did not end, and the roundings of both faces would then
    /// meet in a sharp edge. That is not compared with Fusion; this function is the only place that decides it.
    pub fn beyond(&self, touches: [Touch; 2], stop: &Stop) -> Result<Touch> {
        if let Touch::Edge(_) = touches[stop.side] {
            return Ok(Touch::Face(stop.face));
        }
        let sight = Sight::new(self.shapes, self.topology, stop.edge, stop.at)?;
        if sight.smooth() {
            if stop.place.radius * sight.out[0].cross(sight.out[1]).length() > JUMP {
                return Err(missing("a rounding across two faces that almost go on into each other"));
            }
            let mut faces = self.topology.edges[stop.edge as usize].faces.iter().copied();
            let other = faces.find(|face| *face != stop.face);
            return Ok(Touch::Face(other.ok_or_else(|| Error::broken("an edge between one face and itself"))?));
        }
        if sight.outer() == self.ring.outer {
            return Err(self.wider(stop));
        }
        Ok(Touch::Edge(stop.edge))
    }

    /// A place where the ball touches both faces beside an edge, and the way from there. It grows out of the edge.
    pub fn start(&self) -> Result<([Touch; 2], Place, Vec3)> {
        const GROWING: u32 = 32;
        if let Some((law, size)) = self.ring.law.as_ref().and_then(|law| Some((law, law.bevel?))) {
            return self.start_flat(law, size);
        }
        let (mut found, mut tight) = (false, None);
        for part in [0.5, 0.25, 0.75, 0.125, 0.375, 0.625, 0.875] {
            for (number, faces) in self.ring.faces.iter().enumerate() {
                let part = self.ring.between_rests(self.topology, number, part);
                let (at, along) = self.ring.at(self.topology, number, part)?;
                let length = self.ring.law.as_ref().map_or(Some(0.0), |law| law.near(at));
                let length = length.ok_or_else(|| Error::broken("an edge is not on its chain"))?;
                let reach =
                    self.ring.law.as_ref().map_or(self.ring.radius, |law| law.radius(length)) * self.ring.sign();
                let touches = faces.map(Touch::Face);
                let mut sides = self.sides(touches);
                let mut place: Option<Place> = None;
                for step in 1..=GROWING {
                    let depth = reach * f64::from(step) / f64::from(GROWING);
                    let from = if step == 1 { Some(at) } else { place.map(|place| place.centre) };
                    place = from.and_then(|from| settle(&mut sides, from, at, along, depth));
                }
                let Some(place) = place.map(|place| Place { at: length, ..place }) else { continue };
                found = true;
                if self.inside(faces[0], place.touch[0])? && self.inside(faces[1], place.touch[1])? {
                    let along = self.onwards(&place, along)?;
                    // In a bend that is narrower than the ball, another part of the same face is closer to its centre
                    let mut free = |side: &mut Side| {
                        side.near(None);
                        side.look(place.centre).is_some_and(|(away, _)| away.abs() > reach.abs() - SAME)
                    };
                    if sides.iter_mut().all(&mut free) {
                        return Ok((touches, place, along));
                    }
                    tight = tight.or(Some((touches, place, along)));
                }
            }
        }
        if let Some(start) = tight {
            return Ok(start);
        }
        if found {
            return Err(missing("a rounding that is everywhere wider than a face beside it"));
        }
        let radius = self.ring.radius;
        let spline = |face: &u32| {
            matches!(self.shapes.surfaces[self.topology.faces[*face as usize].surface as usize], Surface::Spline(_))
        };
        // Beside a spline surface there may be a place that these steps do not find
        if self.ring.faces.iter().flatten().any(spline) {
            let why = format!(
                "no place was found for a ball with a radius of {radius} mm on a spline surface beside these edges"
            );
            return Err(Error::limit(why));
        }
        Err(Error::refused(format!("no ball with a radius of {radius} mm touches both faces beside these edges")))
    }

    /// Does a place on the surface of a face lie on the face? The nearest place of its borders tells.
    pub fn inside(&self, face: u32, p: Vec3) -> Result<bool> {
        let mut sights = Sights::new(self.shapes, self.topology);
        let (mut nearest, mut inside) = (f64::INFINITY, true);
        for (edge, _) in self.topology.faces[face as usize].loops.iter().flat_map(|border| &border.edges) {
            let known = &self.topology.edges[*edge as usize];
            let at = known.curve.nearest(p);
            let away = p - known.curve.curve.point(at);
            if away.length() < nearest {
                let sight = sights.at(*edge, at)?;
                let own = known.faces.iter().position(|other| *other == face);
                let own = own.ok_or_else(|| Error::broken("an edge does not know its own face"))?;
                (nearest, inside) = (away.length(), away.dot(sight.into[own]) > 0.0);
            }
        }
        Ok(inside)
    }

    /// Rolls the ball from a place to the next stop. `last` is the stop at which it begins. Without one it may also come
    /// back to where it began, and then there is no stop.
    pub fn stretch(&self, touches: [Touch; 2], from: Place, mut along: Vec3, last: Option<&Stop>) -> Result<Walk> {
        let mut stops = self.stops(touches)?;
        stops.retain(|stop| last.is_none_or(|last| !stop.same(last)));
        let mut sides = self.sides(touches);
        let radius = self.ring.radius;
        let step = radius * STEP;
        let (mut places, mut folds) = (vec![from], Vec::new());
        let mut here = from;
        let most = 100 + (self.longest() / step) as usize;
        for number in 0..most {
            // What lies in front, no farther than one step
            let ahead = |place: &Place| {
                // Lengths on edges are round numbers, so a step may end just where a stop lies
                let least = if self.ring.law.is_some() && number > 0 { -SAME } else { 0.0 };
                self.ahead(&here, place, along, step).filter(|part| *part > least && *part <= step)
            };
            let next = stops.iter().filter_map(|stop| Some((ahead(&stop.place)?, stop)));
            if let Some((part, stop)) = next.min_by(|a, b| a.0.total_cmp(&b.0)) {
                if self.ring.law.is_some() && part < SAME && places.len() > 1 {
                    places.pop();
                }
                places.push(stop.place);
                return Ok(Walk { places, stop: Some(*stop), folds });
            }
            if last.is_none() && number > 2 && ahead(&from).is_some() {
                places.push(from);
                return Ok(Walk { places, stop: None, folds });
            }
            if let Some(law) = &self.ring.law {
                let next = self.next(&mut sides, &here, along * step).ok_or_else(|| self.lost(law, &here))?;
                let half = self.between(&mut sides, [&here, &next], 0.5).ok_or_else(|| self.lost(law, &here))?;
                along = self.onwards(&next, along)?;
                places.extend([half, next]);
                self.steady(law, touches, &places[places.len().saturating_sub(4)..])?;
                here = next;
                self.corners(touches, &here)?;
                continue;
            }
            let half = self.next(&mut sides, &here, along * (step / 2.0));
            let next = half.and_then(|half| Some([half, self.next(&mut sides, &here, along * step)?]));
            let bent = |side: usize| {
                let Some([half, next]) = next else { return true };
                let last = places.len().saturating_sub(2);
                self.jumps(touches[side], side, &[&places[last..], &[half, next]].concat())
            };
            let through = self.through(touches, [bent(0), bent(1)], &places, along)?;
            if let Some(through) = through {
                let beside = |stop: &Stop, place: &Place| (place.centre - stop.place.centre).length() < step / 4.0;
                let passes = |stop: &Stop| through.places.iter().any(|place| beside(stop, place));
                if through.fold.is_some() && stops.iter().any(passes) {
                    return Err(missing("a rounding in a narrow bend at the end of a face"));
                }
                folds.extend(through.fold);
                along = through.along;
                places.extend(through.places);
                sides = self.beside(touches, &places[places.len() - 1]);
            } else {
                let next = next.ok_or_else(|| missing(LOST))?;
                along = self.onwards(&next[1], along)?;
                places.extend(next);
            }
            here = places[places.len() - 1];
            self.corners(touches, &here)?;
        }
        Err(Error::broken("a ball rolls on without end"))
    }

    /// The ball must not roll along an edge to its end.
    fn corners(&self, touches: [Touch; 2], here: &Place) -> Result<()> {
        if touches.iter().zip(here.touch).any(|(touch, p)| self.at_corner(*touch, p)) {
            return Err(missing("a rounding that rolls over a corner of the body"));
        }
        Ok(())
    }

    /// The way of a ball is not much longer than its edges. One that is longer than this does not end.
    pub fn longest(&self) -> f64 {
        let length: f64 = self.ring.edges.iter().map(|(edge, _)| self.topology.edges[*edge as usize].length).sum();
        10.0 * (length + self.ring.radius)
    }

    /// A stretch in parts, on each of which the ball rolls in one direction along an edge that it touches.
    ///
    /// The ball can roll around an edge and a little back along it at the same time. It then touches the same places of the
    /// edge twice, from both sides, and leaves two surfaces with a sharp edge between them. So each is a face of its own.
    pub fn divided(&self, stretch: Stretch) -> Result<Vec<Stretch>> {
        let [Some(mut from), Some(last)] = stretch.stops else { return Ok(vec![stretch]) };
        let touches = stretch.touches;
        let mut parts = Vec::new();
        let mut places = vec![stretch.places[0]];
        for pair in stretch.places.windows(2) {
            for side in 0..2 {
                let Some(turn) = self.turn(touches, side, [pair[0], pair[1]])? else { continue };
                // So close to an end it is the end: exact numbers would not turn there.
                let beside = |stop: &Stop| (stop.place.touch[side] - turn.place.touch[side]).length() < SAME;
                if beside(&from) || beside(&last) {
                    continue;
                }
                places.push(turn.place);
                parts.push(Stretch { touches, places, stops: [Some(from), Some(turn)], creases: [None, None] });
                (from, places) = (turn, vec![turn.place]);
            }
            places.push(pair[1]);
        }
        parts.push(Stretch { touches, places, stops: [Some(from), Some(last)], creases: [None, None] });
        Ok(parts)
    }

    /// Where the ball turns back on the edge at this side, between two places that follow each other.
    fn turn(&self, touches: [Touch; 2], side: usize, [from, to]: [Place; 2]) -> Result<Option<Stop>> {
        let Touch::Edge(edge) = touches[side] else { return Ok(None) };
        let known = &self.topology.edges[edge as usize];
        let forwards = |place: &Place| {
            let along = known.curve.curve.tangent(known.curve.nearest(place.touch[side]));
            along.map(|along| along.dot(place.out[0].cross(place.out[1])) > 0.0)
        };
        let before = forwards(&from);
        if before == forwards(&to) {
            return Ok(None);
        }
        let mut sides = self.sides(touches);
        let (mut low, mut high, mut place) = (0.0, 1.0, from);
        for _ in 0..50 {
            let middle = (low + high) / 2.0;
            let found = self.between(&mut sides, [&from, &to], middle);
            place = found.ok_or_else(|| Error::broken("a ball is lost between two places"))?;
            if forwards(&place) == before { low = middle } else { high = middle }
        }
        let face = known.faces[0];
        Ok(Some(Stop { side, edge, at: known.curve.nearest(place.touch[side]), face, place }))
    }

    /// Did the ball roll along an edge to its end?
    fn at_corner(&self, touch: Touch, p: Vec3) -> bool {
        let Touch::Edge(edge) = touch else { return false };
        let known = &self.topology.edges[edge as usize];
        let at = known.curve.nearest(p);
        known.corners.is_some() && (at == known.curve.start || at == known.curve.end)
    }

    /// All places where a ball that touches these two sides reaches the end of a face.
    pub fn stops(&self, touches: [Touch; 2]) -> Result<Vec<Stop>> {
        let mut stops = Vec::new();
        for side in 0..2 {
            let mut borders: Vec<(u32, u32)> = match touches[side] {
                Touch::Edge(edge) => {
                    self.topology.edges[edge as usize].faces.iter().map(|face| (edge, *face)).collect()
                }
                Touch::Face(face) => {
                    let steps = self.topology.faces[face as usize].loops.iter().flat_map(|border| &border.edges);
                    let own = |edge: u32| self.ring.edges.iter().any(|(other, _)| *other == edge);
                    steps.filter(|(edge, _)| !own(*edge)).map(|(edge, _)| (*edge, face)).collect()
                }
            };
            borders.sort_unstable();
            borders.dedup();
            for (edge, face) in borders {
                // The nearest place of a hollow face follows one of its sides, so an edge from one side to the other is
                // walked from both of its ends.
                for backwards in [false, true] {
                    self.crossings(side, (edge, backwards), face, touches[1 - side], &mut stops);
                }
            }
        }
        Ok(stops)
    }

    /// Where a ball that touches a face at its edge touches the other side as well.
    ///
    /// Two faces may go on into each other with a slight bend. There the ball rests on the edge in the direction between
    /// those of the faces, and goes from one to the other in one place.
    fn crossings(&self, side: usize, step: (u32, bool), face: u32, other: Touch, stops: &mut Vec<Stop>) {
        let (edge, backwards) = step;
        let known = &self.topology.edges[edge as usize];
        let curve = &known.curve;
        let both = if side == 0 { [Touch::Face(face), other] } else { [other, Touch::Face(face)] };
        let [mut own, mut other] = self.sides([Touch::Face(face), other]);
        let next = known.faces.iter().find(|next| **next != face);
        let mut next = next.map(|next| self.side(Touch::Face(*next)));
        let mut flat = self.ring.law.as_ref().and_then(|law| Some((law, law.bevel?, self.sides(both))));
        // The ball that touches the face at this parameter, and how far the other side is from it
        let mut ball = |at: f64| {
            let touch = curve.curve.point(at);
            if let Some((law, size, sides)) = &mut flat {
                let place = size.place(law, sides, law.near(touch)?, self.ring.sign())?;
                return Some((size.beyond(law, &place, side, touch)?, place));
            }
            let (_, mut out) = own.look(touch)?;
            if let Some(next) = &mut next
                && let Some((_, beside)) = next.look(touch)
                && agree(out, beside)
            {
                out = (out + beside).unit()?;
            }
            let (at, reach) = self.resting(touch, out)?;
            let centre = touch + out * reach;
            let (away, other_out) = other.look(centre)?;
            let (mut outs, mut touches) = ([out, other_out], [touch, centre - other_out * reach]);
            if side == 1 {
                outs.reverse();
                touches.reverse();
            }
            Some((away - reach, Place { centre, out: outs, touch: touches, radius: reach.abs(), at }))
        };
        let count = (4.0 * known.length / self.ring.radius).clamp(64.0, 4096.0) as u32;
        let (first, last) = if backwards { (curve.end, curve.start) } else { (curve.start, curve.end) };
        let at = |step: u32| first + (last - first) * f64::from(step) / f64::from(count);
        let mut before = ball(at(0)).map(|ball| ball.0);
        for step in 1..=count {
            let gap = ball(at(step)).map(|ball| ball.0);
            if let (Some(low), Some(high)) = (before, gap)
                && (low < 0.0) != (high < 0.0)
            {
                let (mut from, mut to) = (at(step - 1), at(step));
                for _ in 0..60 {
                    let middle = (from + to) / 2.0;
                    match ball(middle) {
                        Some((gap, _)) if (gap < 0.0) == (low < 0.0) => from = middle,
                        _ => to = middle,
                    }
                }
                // Where the nearest place jumps, the distance changes its sign without being 0.
                if let Some((gap, place)) = ball(to)
                    && gap.abs() < 1e-8
                {
                    let stop = Stop { side, edge, at: to, face, place };
                    if !stops.iter().any(|known| known.same(&stop)) {
                        stops.push(stop);
                    }
                }
            }
            before = gap;
        }
    }
}
