// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places where faces and a rolling ball meet, and curves through them.

use super::super::{SAME, missing};
use super::ball::{Place, Side, settle};
use super::bevelled;
use super::law::Law;
use super::roll::{STEP, Way, reach};
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};

/// A distance in millimetres that is 0 where one wants to be, and the direction in which it grows.
pub(super) type Slope = (f64, Vec3);

/// The place near a guess where three distances are 0. None when there is no such place nearby.
pub(super) fn common(guess: Vec3, mut distances: impl FnMut(Vec3) -> Option<[Slope; 3]>) -> Option<Vec3> {
    const NEAR: f64 = 1e-10;
    let mut p = guess;
    for _ in 0..50 {
        let [a, b, c] = distances(p)?;
        if [a, b, c].iter().all(|(distance, _)| distance.abs() < NEAR) {
            return Some(p);
        }
        let across = [b.1.cross(c.1), c.1.cross(a.1), a.1.cross(b.1)];
        let space = a.1.dot(across[0]);
        if space.abs() < 1e-6 {
            return None;
        }
        p = p - (across[0] * a.0 + across[1] * b.0 + across[2] * c.0) / space;
    }
    None
}

/// The curve from one place to another through the places that `find` tells. It gets a guess and a plane square to the
/// straight way between two places next to each other (a point on it and its direction), and looks for the place in that
/// plane. Where the curve bends sharply the places are closer together: a face that lies almost along a rounding cuts it
/// off in a curve that is long and straight, and turns within some hundredths of a millimetre at its end.
pub(super) fn through(from: Vec3, to: Vec3, mut find: impl FnMut(Vec3, Vec3, Vec3) -> Option<Vec3>) -> Result<Segment> {
    /// The curve lies this close to the places between those through which it goes, in millimetres.
    const NEAR: f64 = 1e-7;
    const FEWEST: usize = 8;
    const MOST: usize = 4096;
    let mut points = vec![from, to];
    // Between each two of them, once it is known
    let mut middles: Vec<Option<Vec3>> = vec![None];
    while points.len() <= MOST {
        let few = points.len() <= FEWEST;
        let curve = Spline::through(&points, None, None).map_err(Error::broken)?;
        let (mut finer, mut left, mut at) = (vec![from], Vec::new(), 0.0);
        for (pair, middle) in points.windows(2).zip(&mut middles) {
            // The parameter of the curve is the length of the straight ways between its places.
            let way = pair[1] - pair[0];
            let half = at + way.length() / 2.0;
            at += way.length();
            let normal = way.unit().ok_or_else(|| missing("a rounding that ends in a point"))?;
            let known = middle.or_else(|| find(curve.point(half), (pair[0] + pair[1]) / 2.0, normal));
            let p =
                known.ok_or_else(|| missing("a rounding that does not end cleanly at the faces across its edges"))?;
            *middle = known;
            if few || (curve.point(curve.nearest_from(p, half)) - p).length() >= NEAR {
                finer.push(p);
                left.extend([None, None]);
            } else {
                left.push(known);
            }
            finer.push(pair[1]);
        }
        if finer.len() == points.len() {
            let between = points[1..].iter().zip(&middles).flat_map(|(p, middle)| [*middle, Some(*p)]).flatten();
            let points: Vec<Vec3> = std::iter::once(from).chain(between).collect();
            let curve = Spline::through(&points, None, None).map_err(Error::broken)?;
            let (start, end) = curve.domain();
            return Ok(Segment { curve: Curve::Spline(curve.into()), start, end });
        }
        (points, middles) = (finer, left);
    }
    Err(missing("a rounding whose end at the faces across its edges is not smooth"))
}

/// A ball on its way, which also rolls on where the faces that it touches have ended.
pub(super) struct Rolling<'a, 'b> {
    way: &'b Way<'a, 'b>,
    sides: [Side<'a>; 2],
    pub places: Vec<Place>,
    pub along: Vec3,
}

impl<'a, 'b> Rolling<'a, 'b> {
    pub fn new(way: &'b Way<'a, 'b>, sides: [Side<'a>; 2], places: Vec<Place>, along: Vec3) -> Rolling<'a, 'b> {
        Rolling { way, sides, places, along }
    }

    pub fn last(&self) -> Result<Place> {
        self.places.last().copied().ok_or_else(|| Error::broken("a ball is nowhere"))
    }

    /// How far a place stands outside of the face on one side, and the way out there.
    pub fn look(&mut self, side: usize, p: Vec3) -> Option<Slope> {
        self.sides[side].look(p)
    }

    /// The length of one step.
    pub fn step(&self) -> f64 {
        self.way.ring.radius * STEP
    }

    /// Rolls on by one step, or by less.
    pub fn on(&mut self, length: f64) -> Result<Place> {
        let last = self.last()?;
        let guess = last.centre + self.along * length;
        let place = match &self.way.ring.law {
            Some(law) => self.way.grown(law, &mut self.sides, &last, self.along * length),
            None => settle(&mut self.sides, guess, guess, self.along, reach(self.way.ring)),
        };
        let place = place.ok_or_else(|| match &self.way.ring.law {
            Some(law) => self.way.lost(law, &last),
            None => missing("a rounding whose ball cannot roll on to the faces across its edges"),
        })?;
        self.along = self.way.onwards(&place, self.along)?;
        self.places.push(place);
        Ok(place)
    }

    /// The ball between two places, at this part of the way from one to the other.
    pub fn between(&mut self, [from, to]: [Place; 2], part: f64) -> Option<Place> {
        self.way.between(&mut self.sides, [&from, &to], part)
    }

    /// The ball that comes nearest to a place: seen from its centre, the place lies square to the way.
    pub fn beside(&mut self, p: Vec3) -> Option<Place> {
        let far = |place: &&Place| (place.centre - p).length();
        let mut place = *self.places.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
        if let Some(law) = self.way.ring.law.as_ref().filter(|law| law.bevel.is_some()) {
            let at = law.square(place.at, |_| Some(p))?;
            return law.ball(&mut self.sides, place.centre, at, self.way.ring.sign());
        }
        if let Some(law) = &self.way.ring.law {
            let (sides, sign) = (&mut self.sides, self.way.ring.sign());
            let mut guess = place.centre;
            let at = law.zero(place.at, &mut |length| {
                let ball = law.ball(sides, guess, length, sign)?;
                guess = ball.centre;
                let along = ball.along().ok()?;
                Some((p - guess).dot(along) * law.at(length)?.1.dot(along).signum())
            })?;
            return law.ball(&mut self.sides, guess, at, sign);
        }
        for _ in 0..200 {
            let next = settle(&mut self.sides, place.centre, p, place.along().ok()?, reach(self.way.ring))?;
            let moved = (next.centre - place.centre).length();
            place = next;
            if moved < 1e-11 {
                return Some(place);
            }
        }
        None
    }

    /// How far a place lies outside of the ball that comes nearest to it. There it is more than 0 between the edge and
    /// the ball.
    pub fn gap(&mut self, p: Vec3) -> Option<Slope> {
        let place = self.beside(p)?;
        let away = p - place.centre;
        let (off, out) = (away.length() - place.radius, away.unit()?);
        let Some(law) = &self.way.ring.law else { return Some((off, out)) };
        if law.bevel.is_some() {
            // The bevel beside a place that moves along the way changes too
            let step = 1e-4 * place.radius;
            let next = law.ball(&mut self.sides, place.centre, place.at + step, self.way.ring.sign())?;
            let ((off, out), (then, _)) = (bevelled::gap(&place, p)?, bevelled::gap(&next, p)?);
            return Some((off, out + law.at(place.at)?.1 * ((then - off) / step)));
        }
        // When the place moves along the way, the ball beside it changes too
        let step = 1e-4 * place.radius;
        let next = law.ball(&mut self.sides, place.centre, place.at + step, self.way.ring.sign())?;
        let grown = (next.centre - place.centre).dot(out) + next.radius - place.radius;
        Some((off, out - law.at(place.at)?.1 * (grown / step)))
    }

    /// The way ends where the ball has just passed all of these places.
    pub fn end_at(&mut self, needed: &[Place]) -> Result<()> {
        const MOST: usize = 1000;
        if let Some(law) = self.way.ring.law.clone() {
            return self.end_on(&law, needed);
        }
        for place in needed {
            for _ in 0..MOST {
                let left = (place.centre - self.last()?.centre).dot(self.along);
                if left <= SAME {
                    break;
                }
                self.on(left.min(self.step()))?;
            }
        }
        let mut end = (0, 0.0, self.places[0]);
        for place in needed {
            // The step in which the ball passes this place, and how much of it
            let on = |number: usize| {
                let (from, to) = (self.places[number].centre, self.places[number + 1].centre);
                let way = to - from;
                let part = ((place.centre - from).dot(way) / way.dot(way)).clamp(0.0, 1.0);
                ((from + way * part - place.centre).length(), number, part)
            };
            let best = (0..self.places.len() - 1).map(on).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, number, part)) = best
                && (number, part) > (end.0, end.1)
            {
                end = (number, part, *place);
            }
        }
        self.places.truncate(end.0 + 1);
        if (self.last()?.centre - end.2.centre).length() < SAME {
            self.places.pop();
        }
        self.places.push(end.2);
        Ok(())
    }

    /// The same by the length walked on the edges.
    fn end_on(&mut self, law: &Law, needed: &[Place]) -> Result<()> {
        const MOST: usize = 1000;
        let start = self.places[0].at;
        // The way of the last place, compared with the edge there: between the start and the end it may turn far
        let sign = law.sign(self.last()?.at, self.along).ok_or_else(|| Error::broken("an edge stands still"))?;
        let walked = |place: &Place| law.walked(start, place.at, sign);
        let Some(end) = needed.iter().max_by(|a, b| walked(a).total_cmp(&walked(b))) else { return Ok(()) };
        for _ in 0..MOST {
            let left = walked(end) - walked(&self.last()?);
            if left <= SAME {
                break;
            }
            self.on(left.min(self.step()))?;
        }
        self.places.retain(|place| walked(place) < walked(end) - SAME);
        self.places.push(*end);
        Ok(())
    }
}
