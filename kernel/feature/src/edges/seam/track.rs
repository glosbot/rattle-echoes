// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball that rolls through a narrow bend, and where the arcs of its rounding meet there.

use super::super::missing;
use super::ball::{Place, Side, lean};
use super::band::NEAR;
use super::ring::Ring;
use super::roll::reach;
use geom::{Curve, DISTANCE, Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// An arc that comes out of the face at a smaller angle than this, in radians, does so at its beginning.
const GONE: f64 = 1e-4;

pub(super) fn odd() -> Error {
    missing("a rounding in a narrow bend of this shape")
}

/// The ball along the way that it touches on one side, by the length of that way.
pub(super) struct Track<'a> {
    sides: [Side<'a>; 2],
    places: &'a [Place],
    /// The parameters on both sides at each of the places.
    feet: Vec<[Option<(f64, f64)>; 2]>,
    side: usize,
    reach: f64,
    /// 1 where the direction of an arc is that of the way, or -1.
    forwards: f64,
    /// Up to each of the places.
    pub lengths: Vec<f64>,
}

/// One arc of the rounding.
pub(super) struct Arc {
    centre: Vec3,
    /// Square to the arc.
    along: Vec3,
    /// From the centre to the face with the bend, and square to that towards the other side.
    ways: [Vec3; 2],
    /// The angle from one side to the other.
    whole: f64,
}

impl Arc {
    pub fn point(&self, radius: f64, turn: f64) -> Vec3 {
        self.centre + (self.ways[0] * turn.cos() + self.ways[1] * turn.sin()) * radius
    }

    /// The direction in which the point moves when the angle grows.
    fn onwards(&self, radius: f64, turn: f64) -> Vec3 {
        (self.ways[1] * turn.cos() - self.ways[0] * turn.sin()) * radius
    }
}

impl<'a> Track<'a> {
    pub fn new(mut sides: [Side<'a>; 2], places: &'a [Place], side: usize, ring: &Ring) -> Track<'a> {
        let mut feet = Vec::with_capacity(places.len());
        for place in places {
            feet.push([0, 1].map(|side| {
                sides[side].look(place.touch[side]);
                sides[side].last()
            }));
        }
        let mut lengths = vec![0.0];
        for pair in places.windows(2) {
            lengths.push(lengths[lengths.len() - 1] + (pair[1].touch[side] - pair[0].touch[side]).length());
        }
        let ahead = |pair: &[Place]| pair[0].out[0].cross(pair[0].out[1]).dot(pair[1].centre - pair[0].centre);
        let forwards = places.windows(2).next().map_or(1.0, ahead).signum();
        Track { sides, places, feet, side, reach: reach(ring), forwards, lengths }
    }

    /// The ball at a length of the way.
    pub fn at(&mut self, length: f64) -> Option<Place> {
        let next = self.lengths.partition_point(|l| *l <= length).clamp(1, self.lengths.len() - 1);
        let [from, to] = [next - 1, next].map(|number| self.places[number].touch[self.side]);
        let way = (to - from).unit()?;
        for (side, at) in self.sides.iter_mut().zip(self.feet[next - 1]) {
            side.near(at);
        }
        lean(&mut self.sides, self.side, from + way * (length - self.lengths[next - 1]), way, self.reach)
    }

    /// The lengths at which the ball touches both walls: there the way of its centre crosses itself.
    pub fn corner(&mut self) -> Option<[f64; 2]> {
        let step = 1e-4 * self.reach.abs();
        let mut ends = [0.0, self.lengths[self.lengths.len() - 1]];
        for _ in 0..30 {
            let [one, two] = ends.map(|end| {
                let [before, here, after] = [end - step, end, end + step].map(|length| self.at(length));
                Some((here?, (after?.centre - before?.centre) / (2.0 * step)))
            });
            let ((one, way), (two, back)) = (one?, two?);
            let off = two.centre - one.centre;
            if off.length() < 1e-10 {
                return Some(ends);
            }
            let [first, last, _] = solve([way, -back, one.out[1 - self.side]], off)?;
            ends = [ends[0] + first, ends[1] + last];
        }
        None
    }

    pub fn arc(&mut self, length: f64) -> Option<Arc> {
        let place = self.at(length)?;
        let [face, other] =
            [self.side, 1 - self.side].map(|side| (place.touch[side] - place.centre) / self.reach.abs());
        let across = (other - face * other.dot(face)).unit()?;
        let along = place.out[0].cross(place.out[1]).unit()?;
        Some(Arc { centre: place.centre, along, ways: [face, across], whole: other.dot(across).atan2(other.dot(face)) })
    }

    /// Where the crease ends: the length of the way at the ground of the bend, and the angle on the ball there.
    ///
    /// In the bend, neighbouring arcs of the rounding cross. The farther from the face the wider is the part of the way on
    /// which they do. The crease ends where that part begins. `turns` are the lengths at which the centre turns back and on.
    pub fn ground(&mut self, turns: [f64; 2]) -> Result<(f64, f64)> {
        let radius = self.reach.abs();
        let step = 5e-3 * radius;
        let [mut low, mut high] = turns;
        for _ in 0..40 {
            let length = (low + high) / 2.0;
            let [before, turn, after] = [length - step, length, length + step].map(|length| self.narrow(length));
            let (before, turn, after) = (before.ok_or_else(odd)?, turn.ok_or_else(odd)?, after.ok_or_else(odd)?);
            // The point where the arcs cross moves along the arc, and the arc itself may also turn around its centre
            let [from, to] = [length - step, length + step].map(|length| self.arc(length));
            let moved = to.ok_or_else(odd)?.point(radius, turn) - from.ok_or_else(odd)?.point(radius, turn);
            let turned = moved.dot(self.arc(length).ok_or_else(odd)?.onwards(radius, turn)) / (radius * radius);
            if after - before + turned < 0.0 { low = length } else { high = length }
        }
        let length = (low + high) / 2.0;
        let turn = self.narrow(length).ok_or_else(odd)?;
        let whole = self.arc(length).ok_or_else(odd)?.whole;
        let inside = low > turns[0] && high < turns[1] && turn < whole;
        inside.then_some((length, turn)).ok_or_else(odd)
    }

    /// The angle at which an arc of the rounding crosses its neighbours, the smallest one.
    fn narrow(&mut self, length: f64) -> Option<f64> {
        let step = 5e-4 * self.reach.abs();
        let [before, here, after] = [length - step, length, length + step].map(|length| self.arc(length));
        let (before, here, after) = (before?, here?, after?);
        // There `moved` = cos * face + sin * across
        let moved = (after.centre - before.centre).dot(here.along) / self.reach.abs();
        let turned = after.along - before.along;
        let [face, across] = here.ways.map(|way| way.dot(turned));
        let beside = (moved / face.hypot(across)).acos();
        let angles = [-beside, beside].map(|beside| (across.atan2(face) + beside).rem_euclid(TAU));
        beside.is_finite().then_some(angles[0].min(angles[1]))
    }

    /// The crease from a corner on, where two arcs of the rounding meet that lie more and more closely together. `ends`
    /// are the lengths at the two arcs of the ball that touches both walls, `last` is how far apart the last two arcs
    /// are. From there the crease goes on to `end`.
    pub fn ridge(&mut self, ends: [f64; 2], corner: Vec3, last: f64, end: Option<Vec3>) -> Result<Segment> {
        let whole = ends[1] - ends[0];
        let closer = (whole - last) / f64::from(FIRST);
        let mut meeting = self.meeting(ends, closer).ok_or_else(odd)?;
        let [length, one, two] = meeting.now;
        let mut points = vec![([whole, length, one, two], corner)];
        for number in 1..=FIRST {
            let apart = whole - closer * f64::from(number);
            let point = self.next(&mut meeting, apart).ok_or_else(odd)?;
            let [length, one, two] = meeting.now;
            points.push(([apart, length, one, two], point));
        }
        curve(points, end, |[apart, length, one, two]| {
            let mut now = [length, one, two];
            let point = self.meet(&mut now, apart)?;
            Some(([apart, now[0], now[1], now[2]], point))
        })
    }

    /// Where the crease comes out on the face with the bend. None where it ends inside of the rounding.
    ///
    /// It comes out where the bend runs across the way of the ball at a slant: there the arcs of the rounding cross each
    /// other as far out as on the face.
    pub fn exit(&mut self, ends: [f64; 2]) -> Result<Option<Exit>> {
        const STEPS: u32 = 40;
        const CLOSEST: f64 = 0.1;
        let whole = ends[1] - ends[0];
        let closer = whole / f64::from(STEPS);
        let mut meeting = self.meeting(ends, closer).ok_or_else(odd)?;
        let mut apart = whole;
        while apart > CLOSEST * whole {
            apart -= closer;
            let point = self.next(&mut meeting, apart).ok_or_else(odd)?;
            let [length, one, two] = meeting.now;
            if let Some(part) = [one, two].iter().position(|turn| *turn <= 0.0) {
                let exit = Exit { part, lengths: [length, length + apart], turn: [two, one][part] };
                return self.touched(exit).map(Some);
            }
            if self.inside(point).ok_or_else(odd)? < -NEAR {
                return Err(odd());
            }
        }
        Ok(None)
    }

    /// The exact end of a crease on the face, from a guess.
    fn touched(&mut self, mut exit: Exit) -> Result<Exit> {
        let part = exit.part;
        for _ in 0..30 {
            let (from, moved, _) = self.moves(exit.lengths[part], 0.0).ok_or_else(odd)?;
            let (to, moves, turns) = self.moves(exit.lengths[1 - part], exit.turn).ok_or_else(odd)?;
            let off = from - to;
            if off.length() < 1e-10 {
                let forth = self.forth(exit.lengths[part]).ok_or_else(odd)? > 0.0;
                return if forth && exit.turn > 0.0 { Ok(exit) } else { Err(odd()) };
            }
            let steps = solve([-moved, moves, turns], off).ok_or_else(odd)?;
            exit.lengths[part] += steps[0];
            exit.lengths[1 - part] += steps[1];
            exit.turn += steps[2];
        }
        Err(odd())
    }

    /// From the end of a crease on the face, the border at which the other part of the rounding cuts the face, up to the
    /// place where its ball touches the face. There this part ends, at the length that is the second answer.
    ///
    /// The bend is narrower than the ball, so the arcs of this part come out of the face again. They do so closer and
    /// closer to their beginning, until the place that the ball touches goes back: that arc lies outside from its
    /// beginning on.
    ///
    /// Where the pieces of a spline surface meet, the face can bend a little less from one side to the other. If the
    /// place that the ball touches has gone back just before, it goes on again there, and the arcs still come out
    /// farther on. The border passes over such a place.
    pub fn cut(&mut self, exit: &Exit) -> Result<(Segment, f64)> {
        let part = 1 - exit.part;
        let from = exit.lengths[part];
        let (way, end) = self.comes_out(from, exit.turn, exit.lengths[exit.part])?;
        let last = self.at(end).ok_or_else(odd)?.touch[self.side];
        // How far on from there, without the folds
        let folds = self.folds(&way)?;
        let sign = (end - from).signum();
        let hidden: Vec<[f64; 2]> =
            folds.iter().map(|[before, behind]| [(before - from) * sign, (behind - before) * sign]).collect();
        let whole = (end - from).abs() - hidden.iter().map(|[_, long]| long).sum::<f64>();
        let length =
            |on: f64| from + sign * hidden.iter().fold(on, |on, [at, long]| if on > *at { on + long } else { on });
        let mut points = vec![([0.0, exit.turn], way[0].place)];
        for number in 1..FIRST {
            let on = whole * f64::from(number) / f64::from(FIRST);
            let near = way.partition_point(|out| (out.length - length(on)) * sign < 0.0).min(way.len() - 1);
            let out = self.across(length(on), way[near].turn).ok_or_else(odd)?;
            points.push(([on, out.turn], out.place));
        }
        points.push(([whole, 0.0], last));
        let border = curve(points, None, |[on, turn]| {
            let out = self.across(length(on), turn)?;
            Some(([on, out.turn], out.place))
        })?;
        Ok((border, end))
    }

    /// The places where the arcs from one length on come out of the face, in even steps, and the length at which they do so
    /// at their beginning.
    fn comes_out(&mut self, from: f64, turn: f64, to: f64) -> Result<(Vec<Out>, f64)> {
        const STEPS: u32 = 256;
        let place = self.arc(from).ok_or_else(odd)?.point(self.reach.abs(), turn);
        let mut way = vec![Out { length: from, turn, place }];
        let (mut before, mut forth) = (turn, self.forth(from).ok_or_else(odd)?);
        for number in 1..=STEPS {
            let length = from + (to - from) * f64::from(number) / f64::from(STEPS);
            let last = way[way.len() - 1];
            let guess = (2.0 * last.turn - before).max(0.5 * last.turn);
            let now = self.forth(length).ok_or_else(odd)?;
            if forth > 0.0 && now <= 0.0 {
                let (mut front, mut back) = (last.length, length);
                for _ in 0..50 {
                    let middle = (front + back) / 2.0;
                    if self.forth(middle).ok_or_else(odd)? > 0.0 { front = middle } else { back = middle }
                }
                if self.across(back, guess).is_none_or(|out| out.turn < GONE) {
                    return Ok((way, back));
                }
            }
            way.push(self.across(length, guess).ok_or_else(odd)?);
            (before, forth) = (last.turn, now);
        }
        Err(odd())
    }

    /// Where a border goes back for a short way and then on again: the lengths before and behind that at which it goes
    /// through the same place.
    ///
    /// The rounding folds over there, and the exact one has a crease where its two sheets cross. Sheets that lie closer
    /// together than a tenth of what the facets may be off look like one. Then the crease is left out: the border goes from
    /// the one sheet on to the other, and they stay one surface.
    fn folds(&mut self, way: &[Out]) -> Result<Vec<[f64; 2]>> {
        const THIN: f64 = DISTANCE / 10.0;
        let step = |at: usize| way[at + 1].place - way[at].place;
        let turns: Vec<usize> = (1..way.len() - 1).filter(|at| step(*at).dot(step(at - 1)) < 0.0).collect();
        let mut folds = Vec::new();
        for turns in turns.chunks(2) {
            let [back, on] = *turns else { return Err(odd()) };
            let along = step(on).unit().ok_or_else(odd)?;
            let aside = along.cross(self.at(way[on].length).ok_or_else(odd)?.out[self.side]);
            let (_, widest) = self.beside(&way[on..], along, way[back].place).ok_or_else(odd)?;
            let widest = widest.dot(aside);
            if widest.abs() > THIN {
                return Err(odd());
            }
            // Before the fold, up to where the two sheets cross
            let mut high = way[back];
            let mut before = way[..back].iter().rev();
            let mut low = loop {
                let out = *before.next().ok_or_else(odd)?;
                if self.beside(&way[on..], along, out.place).ok_or_else(odd)?.1.dot(aside) * widest <= 0.0 {
                    break out;
                }
                high = out;
            };
            for _ in 0..40 {
                let middle = self.between(low, high).ok_or_else(odd)?;
                let off = self.beside(&way[on..], along, middle.place).ok_or_else(odd)?.1;
                if off.dot(aside) * widest <= 0.0 { low = middle } else { high = middle }
            }
            let (behind, off) = self.beside(&way[on..], along, low.place).ok_or_else(odd)?;
            if off.length() > NEAR {
                return Err(odd());
            }
            folds.push([low.length, behind]);
        }
        Ok(folds)
    }

    /// Where a border goes past a place, seen square to the direction `along`: the length there, and the way to it.
    fn beside(&mut self, way: &[Out], along: Vec3, place: Vec3) -> Option<(f64, Vec3)> {
        let next = way.iter().position(|out| (out.place - place).dot(along) >= 0.0)?;
        let [mut low, mut high] = [way[next.checked_sub(1)?], way[next]];
        for _ in 0..40 {
            let middle = self.between(low, high)?;
            if (middle.place - place).dot(along) < 0.0 { low = middle } else { high = middle }
        }
        Some((high.length, high.place - place))
    }

    /// Where the arc in the middle between two others comes out.
    fn between(&mut self, one: Out, other: Out) -> Option<Out> {
        self.across((one.length + other.length) / 2.0, (one.turn + other.turn) / 2.0)
    }

    /// Where an arc crosses the face with the bend, other than at its beginning, near a guess: the angle and the place.
    ///
    /// At a small angle the arc leaves the face so slowly that the last digits of a place decide over the angle. Then the
    /// steps never get short, and the best place is the one on the face to those digits.
    fn across(&mut self, length: f64, guess: f64) -> Option<Out> {
        let radius = self.reach.abs();
        let arc = self.arc(length)?;
        let digits = 16.0 * f64::EPSILON * (1.0 + arc.centre.length());
        let mut best: Option<(f64, f64)> = None;
        // At its beginning the arc touches the face, so the distance grows with the square of the angle there
        let mut off = |turn: f64| Some(self.inside(arc.point(radius, turn))? / (turn * turn));
        let (mut before, mut turn) = (guess * 1.01, guess);
        let mut far = off(before)?;
        for _ in 0..40 {
            let now = off(turn)?;
            if best.is_none_or(|(least, _)| now.abs() < least) {
                best = Some((now.abs(), turn));
            }
            if now == far {
                break;
            }
            let step = now * (turn - before) / (now - far);
            (before, far) = (turn, now);
            turn -= step.clamp(-0.5 * turn, 0.5 * turn);
            if step.abs() < 1e-9 {
                return Some(Out { length, turn, place: arc.point(radius, turn) });
            }
        }
        let (least, turn) = best?;
        let on_face = turn >= GONE && least * turn * turn < digits;
        on_face.then(|| Out { length, turn, place: arc.point(radius, turn) })
    }

    /// How fast the place that the ball touches in the bend goes on along the way, and not across it.
    fn forth(&mut self, length: f64) -> Option<f64> {
        let step = 1e-4 * self.reach.abs();
        let [before, after] = [length - step, length + step].map(|length| self.at(length));
        let along = self.arc(length)?.along;
        Some((after?.touch[self.side] - before?.touch[self.side]).dot(along) * self.forwards / (2.0 * step))
    }

    /// How deep a place lies inside of the face with the bend, on the side where the ball is.
    fn inside(&mut self, p: Vec3) -> Option<f64> {
        Some(self.sides[self.side].look(p)?.0 * self.reach.signum())
    }

    /// The two arcs at a corner of the crease, and how the first step from there changes them.
    fn meeting(&mut self, ends: [f64; 2], closer: f64) -> Option<Meeting> {
        let now = [ends[0], self.arc(ends[0])?.whole, self.arc(ends[1])?.whole];
        Some(Meeting { now, change: self.first(ends, closer)? })
    }

    /// The next point of the crease, where the two arcs are so far apart.
    fn next(&mut self, meeting: &mut Meeting, apart: f64) -> Option<Vec3> {
        let before = meeting.now;
        meeting.now = [0, 1, 2].map(|place| before[place] + meeting.change[place]);
        let point = self.meet(&mut meeting.now, apart)?;
        meeting.change = [0, 1, 2].map(|place| meeting.now[place] - before[place]);
        Some(point)
    }

    /// A point of an arc, and the ways on which it moves when the length and when the angle grows.
    fn moves(&mut self, length: f64, turn: f64) -> Option<(Vec3, Vec3, Vec3)> {
        let radius = self.reach.abs();
        let step = 1e-4 * radius;
        let here = self.arc(length)?;
        let [before, after] = [length - step, length + step].map(|length| self.arc(length));
        let moved = (after?.point(radius, turn) - before?.point(radius, turn)) / (2.0 * step);
        Some((here.point(radius, turn), moved, here.onwards(radius, turn)))
    }

    /// How the length at the first arc and both angles change on the first step from the corner, when the two arcs get
    /// closer by `closer`. Both arcs end on the other face there, and they leave it in the same way.
    fn first(&mut self, ends: [f64; 2], closer: f64) -> Option<[f64; 3]> {
        let [one, two] = ends.map(|end| {
            let turn = self.arc(end)?.whole;
            self.moves(end, turn)
        });
        let ((_, moved, turned), (_, moves, turns)) = (one?, two?);
        let [length, turn, _] = solve([moved - moves, turns - turned, turned.cross(turns)], moves * -closer)?;
        Some([length, -turn, -turn])
    }

    /// The point where two arcs meet that are so far apart. `now` has the length at the first one and the angles on both;
    /// it begins as a guess.
    fn meet(&mut self, now: &mut [f64; 3], apart: f64) -> Option<Vec3> {
        for _ in 0..30 {
            let [length, one, two] = *now;
            let (from, moved, turned) = self.moves(length, one)?;
            let (to, moves, turns) = self.moves(length + apart, two)?;
            let off = from - to;
            if off.length() < 1e-10 {
                return Some((from + to) * 0.5);
            }
            let steps = solve([moves - moved, -turned, turns], off)?;
            // No farther than the two arcs are apart
            let most = (steps[0].abs() / (0.5 * apart)).max(steps[1].abs()).max(steps[2].abs()).max(1.0);
            for (now, step) in now.iter_mut().zip(steps) {
                *now += step / most;
            }
        }
        None
    }
}

/// Two arcs that meet at a point of the crease.
struct Meeting {
    /// The length at the first one, and the angles on both.
    now: [f64; 3],
    /// What the last step changed.
    change: [f64; 3],
}

/// Where an arc comes out of the face with the bend.
#[derive(Clone, Copy)]
struct Out {
    length: f64,
    turn: f64,
    place: Vec3,
}

/// The end of a crease on the face with the bend.
pub(super) struct Exit {
    /// The part of the rounding whose ball touches the face there: 0 before the bend, 1 behind it.
    pub part: usize,
    /// The lengths at the arcs of both parts that meet there.
    pub lengths: [f64; 2],
    /// The angle on the arc of the other part.
    turn: f64,
}

/// A curve through so many steps is the first guess.
const FIRST: u32 = 16;

/// A curve through points that lie closely enough together, and maybe on to one more at its `end`. Each point comes with
/// the numbers from which it was found. Every second point is only measured. Where the curve is not close enough to it,
/// there are more: `between` finds a point from the numbers in the middle between those of two others.
///
/// A few points are enough where the way is smooth. But where the pieces of a spline surface meet, it bends suddenly.
fn curve<const N: usize>(
    mut points: Vec<([f64; N], Vec3)>,
    end: Option<Vec3>,
    mut between: impl FnMut([f64; N]) -> Option<([f64; N], Vec3)>,
) -> Result<Segment> {
    const MOST: usize = 4000;
    const CLOSE: f64 = NEAR / 4.0;
    while points.len() <= 2 * MOST {
        let through: Vec<Vec3> = points.iter().step_by(2).map(|(_, point)| *point).chain(end).collect();
        let curve = Spline::through(&through, None, None).map_err(|why| Error::broken(format!("rounding: {why}")))?;
        let mut finer = Vec::new();
        // The parameter of the curve is the length of the straight ways between its points
        let mut length = curve.domain().0;
        for three in points.windows(3).step_by(2) {
            let [from, middle, to] = three else { continue };
            finer.push(*from);
            let nearest = curve.nearest_from(middle.1, length + (middle.1 - from.1).length());
            length += (to.1 - from.1).length();
            let off = (curve.point(nearest) - middle.1).length();
            if off < CLOSE {
                finer.push(*middle);
                continue;
            }
            let mut half = |to: &([f64; N], Vec3)| {
                let (one, other) = (middle.0, to.0);
                between(std::array::from_fn(|place| (one[place] + other[place]) / 2.0)).ok_or_else(odd)
            };
            finer.extend([half(from)?, *middle, half(to)?]);
        }
        finer.extend(points.last());
        if finer.len() == points.len() {
            let (start, end) = curve.domain();
            return Ok(Segment { curve: Curve::Spline(curve.into()), start, end });
        }
        points = finer;
    }
    Err(odd())
}

/// The parts of three ways that lead together to a place.
fn solve(ways: [Vec3; 3], to: Vec3) -> Option<[f64; 3]> {
    let across = [ways[1].cross(ways[2]), ways[2].cross(ways[0]), ways[0].cross(ways[1])];
    let space = ways[0].dot(across[0]);
    (space != 0.0).then(|| across.map(|across| to.dot(across) / space))
}
