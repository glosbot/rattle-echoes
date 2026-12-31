// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rolls a plane around the carriers of a hull.
//!
//! A plane that touches two carriers can still turn one way: it rolls over both, and the lines between the two places where
//! it touches make a strip of the hull. It ends where a third carrier touches the plane: there is a flat side, or, where two
//! of the three places are the same, a strip between another pair begins. Behind each border of a flat side lies the next
//! strip. What does not hang together this way, as two balls or the rim of a disc, is found by looking around in many
//! directions first.

use super::carrier::Limit;
use super::envelope::{Envelope, PLACE, Stop, angle, turned};
use super::facet::{Facet, Side, facet};
use num::{Error, Result, Vec3};
use std::collections::VecDeque;

/// The largest step of a rolling plane, in radians, and the largest turn of a place on its circle.
const STEP: f64 = 0.04;
const TURN: f64 = 0.15;
/// A carrier that sticks out by more than this, in millimetres, stops the plane.
const OVER: f64 = 1e-9;
/// More steps than this in one strip, or more strips and flat sides, are no hull that this program can make.
const MOST: usize = 20_000;

/// The planes that touch a pair of carriers, from one flat side to the next. The way goes to the right of the line from the
/// first place to the second, seen from outside.
#[derive(Clone, Debug)]
pub(super) struct Strip {
    pub pair: [usize; 2],
    /// The normals, near enough to each other to go from one to the next.
    pub path: Vec<Vec3>,
    /// Where it touches both carriers at the beginning and at the end. Where a circle lies flat on the plane, the normal
    /// alone does not tell.
    pub first: [Vec3; 2],
    pub last: [Vec3; 2],
    /// It comes back to its beginning.
    pub closed: bool,
}

/// Everything that a hull is made of but for the faces of balls and tubes, which are what is left between.
#[derive(Default)]
pub(super) struct Rolled {
    pub facets: Vec<Facet>,
    pub strips: Vec<Strip>,
}

impl Strip {
    /// Puts another strip of the same pair before this one.
    fn begin_with(&mut self, mut before: Strip) {
        before.path.pop();
        before.path.append(&mut self.path);
        self.path = before.path;
        self.first = before.first;
    }
}

/// How rolling ended.
enum End {
    /// At this flat side, at this place in its border.
    Facet(usize, usize),
    /// Where it began.
    Closed,
}

/// Rolls planes around everything. `seeds` are more directions to look into.
pub(super) fn roll(envelope: &Envelope, seeds: &[Vec3]) -> Result<Rolled> {
    let mut rolled = Rolled::default();
    let mut waiting = VecDeque::new();
    let mut covered = Vec::new();
    // The flat sides that rest on a whole circle come first: beside such a normal the place on the circle turns too fast to
    // find the side by rolling.
    for &i in &envelope.live {
        let Some(round) = envelope.carriers[i].round() else { continue };
        for normal in [round.frame.z, -round.frame.z] {
            let known = rolled.facets.iter().any(|facet| angle(facet.normal, normal) < 1e-9);
            let (_, most) = envelope.winner(normal)?;
            let ties = envelope.ties(normal, most);
            if !known && !ties.contains(&i) {
                // Something sticks out through the disc, maybe only a little
                covered.push(normal);
            }
            if known || !ties.contains(&i) {
                continue;
            }
            if let Some(facet) = facet(envelope, normal, &ties)? {
                waiting.push_back(rolled.facets.len());
                rolled.facets.push(facet);
            }
        }
    }
    // Where a flat side was found already nothing sticks out
    covered.retain(|normal| rolled.facets.iter().all(|facet| angle(facet.normal, *normal) > 1e-6));
    covered.extend(seeds);
    rolled.behind(envelope, &mut waiting)?;
    for (n, pair) in found(envelope, &covered)? {
        if rolled.knows(envelope, n, pair) {
            continue;
        }
        rolled.both_ways(envelope, n, pair, &mut waiting)?;
        rolled.behind(envelope, &mut waiting)?;
    }
    Ok(rolled)
}

impl Rolled {
    /// Rolls over the borders of all flat sides that wait.
    fn behind(&mut self, envelope: &Envelope, waiting: &mut VecDeque<usize>) -> Result<()> {
        while let Some(number) = waiting.pop_front() {
            for place in 0..self.facets[number].sides.len() {
                let Side::Line { from, to, done: false } = self.facets[number].sides[place] else { continue };
                let normal = self.facets[number].normal;
                let ends = [from, to].map(|p| self.at(envelope, number, p));
                let way = (to - from).cross(normal).unit();
                let way = way.ok_or_else(|| Error::broken("a hull: a flat side with a border of no length"))?;
                self.mark(number, place);
                let end = self.go(envelope, (normal, way), [from, to], ends, None, waiting)?;
                match end {
                    End::Facet(facet, side) => self.mark(facet, side),
                    End::Closed => return Err(Error::broken("a hull: a strip that comes back without a flat side")),
                }
            }
            if self.facets.len() + self.strips.len() > MOST {
                return Err(Error::limit("a hull with more than 20,000 strips"));
            }
        }
        Ok(())
    }

    /// Rolls from a plane in the middle of a strip in both directions.
    fn both_ways(
        &mut self,
        envelope: &Envelope,
        n: Vec3,
        [a, b]: [usize; 2],
        waiting: &mut VecDeque<usize>,
    ) -> Result<()> {
        let way = |pair| {
            envelope.across(n, pair).cross(n).unit().ok_or_else(|| Error::broken("a hull: a strip without a width"))
        };
        let first = self.strips.len();
        let places = [a, b].map(|i| envelope.carriers[i].place(n));
        match self.go(envelope, (n, way([a, b])?), places, [vec![a], vec![b]], Some(n), waiting)? {
            // The last strip leads to the beginning of the first one
            End::Closed if self.strips.len() > first + 1 => {
                if let Some(last) = self.strips.pop() {
                    self.strips[first].begin_with(last);
                }
                return Ok(());
            }
            End::Closed => return Ok(()),
            End::Facet(facet, side) => self.mark(facet, side),
        }
        let second = self.strips.len();
        match self.go(envelope, (n, way([b, a])?), [places[1], places[0]], [vec![b], vec![a]], None, waiting)? {
            End::Closed => return Err(Error::broken("a hull: a strip that comes back only one way")),
            End::Facet(facet, side) => self.mark(facet, side),
        }
        // Both halves of the strip in which it began become one
        let mut back = self.strips.remove(second);
        back.path.reverse();
        (back.first, back.last) = ([back.last[1], back.last[0]], [back.first[1], back.first[0]]);
        self.strips[first].begin_with(back);
        Ok(())
    }

    fn mark(&mut self, facet: usize, side: usize) {
        if let Side::Line { done, .. } = &mut self.facets[facet].sides[side] {
            *done = true;
        }
    }

    /// The carriers that touch a flat side at this corner.
    fn at(&self, envelope: &Envelope, facet: usize, corner: Vec3) -> Vec<usize> {
        let Facet { normal, ties, .. } = &self.facets[facet];
        let is_there = |i: &usize| {
            let carrier = &envelope.carriers[*i];
            match carrier.round().filter(|round| round.is_flat_on(*normal)) {
                Some(round) => {
                    let out = corner - *normal * round.tube;
                    (round.point(round_angle(round, out)) - out).length() <= 10.0 * PLACE
                }
                None => (carrier.place(*normal) - corner).length() <= 10.0 * PLACE,
            }
        };
        ties.iter().copied().filter(is_there).collect()
    }

    /// Whether a strip is there already at this normal.
    fn knows(&self, envelope: &Envelope, n: Vec3, [a, b]: [usize; 2]) -> bool {
        let places = [a, b].map(|i| envelope.carriers[i].place(n));
        self.strips.iter().any(|strip| {
            let same = strip.pair == [a, b] || strip.pair == [b, a];
            // The same places may belong to other carriers that touch there as well
            let near = |at: Vec3| {
                let theirs = strip.pair.map(|i| envelope.carriers[i].place(at));
                let gap = |one: Vec3, two: Vec3| (one - two).length() < 0.02 * (places[0] - places[1]).length();
                gap(theirs[0], places[0]) && gap(theirs[1], places[1])
                    || gap(theirs[0], places[1]) && gap(theirs[1], places[0])
            };
            strip.path.windows(2).any(|pair| {
                let (way, length) = (pair[1] - pair[0], (pair[1] - pair[0]).length());
                let part =
                    if length > 0.0 { ((n - pair[0]).dot(way) / (length * length)).clamp(0.0, 1.0) } else { 0.0 };
                let foot = pair[0] + way * part;
                (foot - n).length() < 1e-3 + 0.1 * length * length && (same || near(foot))
            })
        })
    }

    /// Rolls from a normal in a direction until the next flat side, through as many strips as it takes. `ends` are the
    /// carriers that touch at both ends of the line on which the plane rolls. With `around` it may come back there.
    fn go(
        &mut self,
        envelope: &Envelope,
        (start, way): (Vec3, Vec3),
        places: [Vec3; 2],
        ends: [Vec<usize>; 2],
        around: Option<Vec3>,
        waiting: &mut VecDeque<usize>,
    ) -> Result<End> {
        let (mut n, mut way, mut places, mut ends) = (start, way, places, ends);
        let mut first = None;
        for _ in 0..MOST {
            let (pair, begin) = chosen(envelope, n, way, &ends)?;
            let mut path = vec![n];
            let leaving = first.is_none();
            let around = around.filter(|_| *first.get_or_insert(pair) == pair);
            let (last, stop) = self.along(envelope, pair, begin, leaving.then_some(start), around, &mut path)?;
            let closed = matches!(stop, Halt::Closed);
            let begin = places;
            places = pair.map(|i| envelope.carriers[i].place(last));
            self.strips.push(Strip { pair, path, first: begin, last: places, closed });
            if closed {
                return Ok(End::Closed);
            }
            if let Halt::Facet(facet, side) = stop {
                return Ok(self.ended(facet, side));
            }
            let reach = envelope.carriers[pair[0]].reach(last);
            let ties = envelope.ties(last, reach);
            // A flat side that is there already, a little beside this normal
            let known = self.facets.iter().enumerate().filter(|(_, facet)| angle(facet.normal, last) < 1e-5);
            if let Some((number, side)) =
                known.into_iter().find_map(|(i, facet)| Some((i, facet.line(places[1], places[0])?)))
            {
                return Ok(self.ended(number, side));
            }
            if let Some(facet) = facet(envelope, last, &ties)? {
                let side = facet.line(places[1], places[0]);
                let side = side.ok_or_else(|| Error::broken("a hull: a strip that ends beside its flat side"))?;
                waiting.push_back(self.facets.len());
                self.facets.push(facet);
                return Ok(self.ended(self.facets.len() - 1, side));
            }
            way = (places[1] - places[0])
                .cross(last)
                .unit()
                .ok_or_else(|| Error::broken("a hull: a strip without a width"))?;
            ends = places.map(|place| {
                let is_there = |i: &usize| (envelope.carriers[*i].place(last) - place).length() <= 10.0 * PLACE;
                ties.iter().copied().filter(is_there).collect()
            });
            n = last;
        }
        Err(Error::limit("a hull: a plane that rolls through more than 20,000 strips"))
    }

    /// Lets the last strip end exactly at this side of a facet.
    fn ended(&mut self, facet: usize, side: usize) -> End {
        if let Side::Line { from, to, .. } = self.facets[facet].sides[side]
            && let Some(strip) = self.strips.last_mut()
        {
            strip.last = [to, from];
            if let Some(last) = strip.path.last_mut() {
                *last = self.facets[facet].normal;
            }
        }
        End::Facet(facet, side)
    }

    /// Rolls over one pair. `path` gets the normals.
    fn along(
        &self,
        envelope: &Envelope,
        pair: [usize; 2],
        begin: Vec3,
        left: Option<Vec3>,
        around: Option<Vec3>,
        path: &mut Vec<Vec3>,
    ) -> Result<(Vec3, Halt)> {
        let mut n = begin;
        let mut step = angle(path[0], begin).max(1e-6);
        path.push(n);
        let ending: Vec<usize> = (0..self.facets.len())
            .filter(|&i| pair.iter().all(|carrier| self.facets[i].ties.contains(carrier)))
            .filter(|&i| left.is_none_or(|left| angle(self.facets[i].normal, left) > 1e-9))
            .collect();
        while path.len() < MOST {
            let way = ahead(envelope, n, pair)?;
            // Straight to a flat side that is known and near
            for &i in &ending {
                let normal = self.facets[i].normal;
                let far = angle(n, normal);
                let places = pair.map(|carrier| envelope.carriers[carrier].place(n));
                if far < 1e-12 || far > 1.5 * step.max(1e-6) || (normal - n).dot(way) < 0.99 * far.sin() {
                    continue;
                }
                let sides = self.facets[i].sides.iter().enumerate().filter_map(|(number, side)| {
                    let Side::Line { from, to, .. } = side else { return None };
                    // The places move by about as much as the normal
                    let near = |gap: f64, i: usize| gap <= 2.0 * far * size(envelope, i) + 10.0 * PLACE;
                    let gaps = [(*from - places[1]).length(), (*to - places[0]).length()];
                    (near(gaps[0], pair[1]) && near(gaps[1], pair[0])).then_some((number, gaps[0] + gaps[1]))
                });
                // Several sides may be this near when they are short
                let sides = sides.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(number, _)| number);
                if let Some(side) = sides
                    && envelope.is_free(n, normal, pair[0])
                {
                    path.push(normal);
                    return Ok((normal, Halt::Facet(i, side)));
                }
            }
            let Some(next) = envelope.level(turned(n, way, step), pair) else {
                return Err(Error::broken("a hull: a plane that loses the pair on which it rolls"));
            };
            let bends = ahead(envelope, next, pair).map_or(f64::INFINITY, |after| angle(way, after));
            let moved = angle(n, next);
            if step > 1e-9
                && (envelope.turn(pair, n, next) > TURN || bends > TURN || !(0.5 * step..2.0 * step).contains(&moved))
            {
                step /= 3.0;
                continue;
            }
            if let Some(stop) = stopped(envelope, n, next, pair, way)? {
                path.push(stop);
                return Ok((stop, Halt::Other));
            }
            if let Some(start) = around
                && path.len() > 3
                && (start - n).dot(way) > 0.0
                && angle(n, start) <= 1.0001 * moved
            {
                path.push(start);
                return Ok((start, Halt::Closed));
            }
            path.push(next);
            n = next;
            step = (step * 1.5).min(STEP);
        }
        Err(Error::limit("a hull: a strip with more than 20,000 steps"))
    }
}

enum Halt {
    Facet(usize, usize),
    Closed,
    Other,
}

/// How far a carrier reaches from its own middle, for how fast its places move.
fn size(envelope: &Envelope, i: usize) -> f64 {
    let carrier = &envelope.carriers[i];
    carrier.round().map_or(0.0, |round| round.largest() * 2.0)
        + if carrier.is_smooth() { carrier.reach(Vec3::X) - carrier.place(Vec3::X).dot(Vec3::X) } else { 0.0 }
        + 1.0
}

fn round_angle(round: &super::carrier::Round, p: Vec3) -> f64 {
    let local = round.frame.local(p);
    (local.y / round.radii[1]).atan2(local.x / round.radii[0])
}

/// The way in which the normal turns when the plane rolls on.
fn ahead(envelope: &Envelope, n: Vec3, pair: [usize; 2]) -> Result<Vec3> {
    envelope
        .across(n, pair)
        .cross(n)
        .unit()
        .ok_or_else(|| Error::broken("a hull: two carriers that touch in one place"))
}

/// Which pair the plane rolls on, of all that touch at the two ends of its line, and the first normal after the start.
fn chosen(envelope: &Envelope, n: Vec3, way: Vec3, ends: &[Vec<usize>; 2]) -> Result<([usize; 2], Vec3)> {
    let mut last: Option<([usize; 2], Vec3, f64)> = None;
    let mut far = None;
    for step in [1e-3, 1e-4, 1e-5, 1e-6] {
        let mut best: Option<([usize; 2], Vec3, f64, u8)> = None;
        for &a in &ends[0] {
            for &b in ends[1].iter().filter(|b| **b != a) {
                let Some(next) = envelope.level(turned(n, way, step), [a, b]) else { continue };
                let holds = [a, b].iter().all(|i| envelope.carriers[*i].holds(next));
                if !holds || (next - n).dot(way) < 0.5 * step || (next - n).dot(way) > 2.0 * step {
                    continue;
                }
                let (_, most) = envelope.winner(next)?;
                let over = most - envelope.carriers[a].reach(next);
                let rank = envelope.carriers[a].rank() + envelope.carriers[b].rank();
                let better = best
                    .is_none_or(|(_, _, least, known)| over < least - 1e-11 || over < least + 1e-11 && rank > known);
                if better {
                    best = Some(([a, b], next, over, rank));
                }
            }
        }
        if let Some((pair, next, over, _)) = best {
            // Beside the axis of a circle a small step turns the place on it far
            let is_far = envelope.turn(pair, n, next) > TURN && !envelope.is_on_axis(pair, n);
            if over < 1e-11 && !is_far {
                return Ok((pair, next));
            }
            if over < 1e-11 {
                far = far.or(Some((pair, next)));
            }
            if last.is_none_or(|(_, _, least)| over < least) {
                last = Some((pair, next, over));
            }
        }
    }
    if let Some(far) = far {
        return Ok(far);
    }
    match last {
        Some((pair, next, over)) if over < OVER => Ok((pair, next)),
        _ => Err(Error::broken("a hull: a plane that touches two places and cannot roll on")),
    }
}

/// The first normal between two at which something ends the strip.
fn stopped(envelope: &Envelope, from: Vec3, to: Vec3, pair: [usize; 2], way: Vec3) -> Result<Option<Vec3>> {
    let [a, _] = pair;
    let mut stops = Vec::new();
    let turn = to - from;
    for &k in envelope.live.iter().filter(|k| !pair.contains(k)) {
        let (before, after) = (envelope.slack(from, a, k), envelope.slack(to, a, k));
        // A part of a circle that begins where a corner is held: it takes over from the corner without sticking out
        if before.is_infinite() && after < OVER {
            let carrier = &envelope.carriers[k];
            let begins =
                |limit: &Limit| limit.way.dot(from) + limit.rest < 0.0 && limit.way.dot(to) + limit.rest > -1e-9;
            let limits: Vec<Limit> = carrier.limits().into_iter().filter(begins).collect();
            let is_held = |limit: &&Limit| {
                let n = place_of(envelope, from, to, pair, Stop::Limit(**limit), way);
                n.is_some_and(|n| envelope.carriers[a].reach(n) - carrier.reach(n) < OVER)
            };
            if let Some(limit) = limits.iter().find(is_held) {
                stops.push(Stop::Limit(*limit));
                continue;
            }
        }
        let slope = |n: Vec3| (envelope.carriers[a].place(n) - envelope.carriers[k].place(n)).dot(turn);
        if after < -OVER
            || before.is_finite()
                && after.is_finite()
                && slope(from) < 0.0
                && slope(to) > 0.0
                && dips(envelope, from, to, a, k)
        {
            stops.push(Stop::Other(k));
        }
    }
    for i in pair {
        let carrier = &envelope.carriers[i];
        if carrier.holds(to) {
            continue;
        }
        let ends = |limit: &Limit| limit.way.dot(from) + limit.rest > -1e-9 && limit.way.dot(to) + limit.rest < 0.0;
        stops.extend(carrier.limits().into_iter().filter(ends).map(Stop::Limit));
    }
    if stops.is_empty() {
        return Ok(None);
    }
    let mut first: Option<(f64, Vec3)> = None;
    for stop in stops {
        let Some(n) = place_of(envelope, from, to, pair, stop, way) else {
            return Err(Error::broken("a hull: the place where a third body stops the plane was not found"));
        };
        let along = (n - from).dot(way);
        if first.is_none_or(|(least, _)| along < least) {
            first = Some((along, n));
        }
    }
    Ok(first.map(|(_, n)| n))
}

/// Where one of these ends the strip, between two normals.
fn place_of(envelope: &Envelope, from: Vec3, to: Vec3, pair: [usize; 2], stop: Stop, way: Vec3) -> Option<Vec3> {
    let length = (to - from).length();
    // From the near end when the far one leads elsewhere
    let solve = |start: Vec3| {
        let n = envelope.stop(start, pair, stop)?;
        let along = (n - from).dot(way);
        (along > -1e-9 && along <= 1.01 * length).then_some((along, n))
    };
    let middle = (from + to).unit().unwrap_or(from);
    let found = [from, middle, to].into_iter().filter_map(solve).min_by(|a, b| a.0.total_cmp(&b.0));
    found.map(|(_, n)| n).or_else(|| halved(envelope, from, to, pair, stop))
}

/// Whether carrier `k` comes out between two normals at both of which it lies behind the plane.
fn dips(envelope: &Envelope, from: Vec3, to: Vec3, a: usize, k: usize) -> bool {
    let (mut low, mut high) = (0.0, 1.0);
    let at = |part: f64| (from * (1.0 - part) + to * part).unit().unwrap_or(from);
    let slack = |part: f64| envelope.slack(at(part), a, k);
    for _ in 0..40 {
        let (one, two) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        let (first, second) = (slack(one), slack(two));
        if first < -OVER || second < -OVER {
            return true;
        }
        if first < second { high = two } else { low = one }
    }
    false
}

/// The same by halving, where Newton's method jumps away.
fn halved(envelope: &Envelope, from: Vec3, to: Vec3, pair: [usize; 2], stop: Stop) -> Option<Vec3> {
    // A limit can be crossed either way
    let ends = matches!(stop, Stop::Limit(limit) if limit.way.dot(to) + limit.rest < 0.0);
    let is_over = |n: Vec3| match stop {
        Stop::Other(k) => envelope.slack(n, pair[0], k) < 0.0,
        Stop::Limit(limit) => (limit.way.dot(n) + limit.rest < 0.0) == ends,
    };
    let (mut low, mut high) = (from, to);
    for _ in 0..60 {
        let middle = envelope.level((low + high).unit()?, pair)?;
        if is_over(middle) { high = middle } else { low = middle }
    }
    Some(high)
}

/// Normals at which two carriers hold the plane in different places, one for each pair that neighbours in a grid of
/// directions show.
fn found(envelope: &Envelope, seeds: &[Vec3]) -> Result<Vec<(Vec3, [usize; 2])>> {
    const ROUND: usize = 36;
    const HIGH: usize = 18;
    let at = |i: usize, j: usize| {
        // Beside the axes, on which most things stand
        let (u, v) = ((i as f64 + 0.37) / ROUND as f64, (j as f64 + 0.43) / HIGH as f64);
        let (sin, cos) = (std::f64::consts::TAU * u).sin_cos();
        let (out, up) = (std::f64::consts::PI * v).sin_cos();
        Vec3::new(out * cos, out * sin, up)
    };
    let mut looks = Vec::new();
    for j in 0..HIGH {
        for i in 0..ROUND {
            let n = at(i, j);
            looks.push((n, at((i + 1) % ROUND, j)));
            if j + 1 < HIGH {
                looks.push((n, at(i, j + 1)));
            }
        }
    }
    for seed in seeds {
        // To a point of the grid all around, at an angle of about a tenth
        let Some(side) = seed.cross(if seed.x.abs() < 0.6 { Vec3::X } else { Vec3::Y }).unit() else { continue };
        let other = seed.cross(side);
        for way in [side, other, -side, -other] {
            looks.push((*seed, turned(*seed, way, 0.1)));
        }
    }
    let mut result: Vec<(Vec3, [usize; 2])> = Vec::new();
    for (from, to) in looks {
        let (one, two) = (envelope.winner(from)?.0, envelope.winner(to)?.0);
        let mut parts = vec![(from, one, to, two)];
        while let Some((from, one, to, two)) = parts.pop() {
            if one == two {
                continue;
            }
            let gap = angle(from, to);
            let Some(middle) = (from + to).unit() else { continue };
            if gap > 1e-7 {
                let between = envelope.winner(middle)?.0;
                parts.push((from, one, middle, between));
                parts.push((middle, between, to, two));
                continue;
            }
            let pair = [one, two];
            // The end of an arc and its last point, or a ball and its rim: there is no strip between them
            if envelope.across(middle, pair).length() < 1e-5 {
                continue;
            }
            if let Some(n) = envelope.level(middle, pair)
                && angle(n, middle) < 1e-5
                && envelope.winner(n)?.1 - envelope.carriers[one].reach(n) < OVER
            {
                result.push((n, pair));
            }
        }
    }
    Ok(result)
}
