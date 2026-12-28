// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that are followed by a parameter: where they are, where they head and how they bend at a place, how long they
//! are, and how all that changes with the numbers of the sketch.

use std::cell::{OnceCell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;

use geom::{Follows, Segment, Spline};
use num::{Vec2, Vec3};

use super::equations::{Heading, Leg, Oval, Radius, Reader, Slot, Space};
use super::number::{Number, Pair};

/// From here on a slot names a number that is worked out from others, see `Derived`.
pub const BEYOND: Slot = 1 << 40;
/// How many slots each `Derived` has.
pub const WIDE: usize = 6;

/// How a curve follows from the numbers of the sketch.
#[derive(Clone, Debug)]
pub enum Track {
    /// The parameter runs from 0 to 1 between its points and goes on beyond them.
    Line(Leg),
    /// A circle, or the whole circle of an arc. The parameter is the angle.
    Round(Slot, Radius),
    /// The whole ellipse. The parameter is the angle from its first axis, before it is squeezed.
    Oval(Oval),
    /// A curve through its points: its place in `System::fits`. The parameter runs from 0 to 1.
    Fitted(usize),
    /// A spline that its points pull. Those of `spline` count for nothing, only its knots do.
    Pulled { points: Vec<Slot>, spline: Spline, closed: bool },
    /// It never moves. The parameter runs from 0 to 1.
    Exact(Segment),
}

/// The points of a curve that passes them, and the angles at which it leaves the first and reaches the last one.
#[derive(Clone, Debug)]
pub struct Fit {
    pub points: Vec<Slot>,
    pub closed: bool,
    pub ends: [Option<Slot>; 2],
}

/// A parameter of a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// A number of the sketch.
    Own(Slot),
    /// Always the same.
    Fixed(f64),
    /// Of an ellipse: where this point, which lies on it, is.
    Under(Slot),
    /// Of a curve through points: where it passes this one of them.
    Through(usize),
}

/// Numbers that are worked out from others.
#[derive(Clone, Copy, Debug)]
pub enum What {
    /// Six numbers: x and y of a place on the curve, of the first and of the second derivative there.
    Spot(At),
    /// One number: the length from one parameter to the other. Around an ellipse it runs counter-clockwise.
    Length(At, At),
}

#[derive(Clone, Copy, Debug)]
pub struct Derived {
    pub track: usize,
    pub what: What,
}

/// A number with what it does when the unknowns move.
type Slopes = Vec<(usize, f64)>;

/// The numbers of a sketch at one state, with what follows from them. Each thing is worked out when it is asked for.
pub struct View<'a> {
    /// `None` when nothing moves: then the values are those of the sketch.
    space: Option<&'a Space>,
    values: &'a [f64],
    known: &'a Known,
    follows: Vec<OnceCell<Option<Rc<Follows>>>>,
    spots: Vec<OnceCell<[f64; WIDE]>>,
    slopes: Vec<OnceCell<[Slopes; WIDE]>>,
}

/// All curves that are followed by a parameter, and what is asked of them.
#[derive(Debug, Default)]
pub struct Known {
    pub tracks: Vec<Track>,
    pub fits: Vec<Fit>,
    pub derived: Vec<Derived>,
    /// The curves through points that were worked out last. They take most of the time, and the solver often comes back
    /// to where it was.
    memory: RefCell<Vec<(Given, Option<Rc<Follows>>)>>,
}

/// The points and the directions at the ends of a curve through points.
type Given = (Vec<Vec3>, bool, [Option<Vec3>; 2]);

/// How many curves are remembered.
const MEMORY: usize = 16;

impl Known {
    /// Finds what is remembered about a curve, or works it out and remembers it.
    fn remembered(&self, given: Given) -> Option<Rc<Follows>> {
        let mut memory = self.memory.borrow_mut();
        let known = memory.iter().position(|known| known.0 == given);
        let own = match known {
            Some(known) => memory.remove(known),
            None => {
                let made = Spline::follows(&given.0, given.1, given.2).ok().map(Rc::new);
                (given, made)
            }
        };
        let made = own.1.clone();
        memory.insert(0, own);
        memory.truncate(MEMORY);
        made
    }

    /// Lets the direction at an end of a curve through points count.
    pub fn lead(&mut self, track: usize, end: usize, slot: Slot) {
        if let Track::Fitted(fit) = self.tracks[track] {
            self.fits[fit].ends[end] = Some(slot);
        }
    }

    /// Whether the directions at both ends count.
    pub fn leads(&self, track: usize) -> bool {
        matches!(self.tracks[track], Track::Fitted(fit) if self.fits[fit].ends.iter().all(Option::is_some))
    }

    /// The numbers of the sketch that a number hangs on which is worked out from them.
    pub fn slots(&self, derived: Slot) -> Vec<Slot> {
        let Derived { track, what } = self.derived[(derived - BEYOND) / WIDE];
        let mut slots = Vec::new();
        let point = |slots: &mut Vec<Slot>, point: Slot| slots.extend([point, point + 1]);
        let oval = |slots: &mut Vec<Slot>, oval: &Oval| {
            point(slots, oval.centre);
            slots.extend([oval.sizes, oval.sizes + 1, oval.sizes + 2]);
        };
        match &self.tracks[track] {
            Track::Line((start, end)) => [*start, *end].into_iter().for_each(|end| point(&mut slots, end)),
            Track::Round(centre, radius) => {
                point(&mut slots, *centre);
                match *radius {
                    Radius::Own(radius) => slots.push(radius),
                    Radius::Span(_, start) => point(&mut slots, start),
                }
            }
            Track::Oval(own) => oval(&mut slots, own),
            Track::Fitted(fit) => {
                let fit = &self.fits[*fit];
                fit.points.iter().for_each(|&own| point(&mut slots, own));
                slots.extend(fit.ends.iter().flatten());
            }
            Track::Pulled { points, .. } => points.iter().for_each(|&own| point(&mut slots, own)),
            Track::Exact(_) => {}
        }
        let ends = match what {
            What::Spot(at) => vec![at],
            What::Length(from, to) => vec![from, to],
        };
        for at in ends {
            match at {
                At::Own(slot) => slots.push(slot),
                At::Under(own) => point(&mut slots, own),
                At::Fixed(_) | At::Through(_) => {}
            }
        }
        slots
    }
}

/// Three numbers with their slopes: a place, and the first two derivatives.
type Jet = [Pair; 3];

impl Track {
    /// The parameters between which the curve lies, and whether it goes around. `None` when it has no end.
    pub fn domain(&self, known: &Known) -> Option<(f64, f64, bool)> {
        match self {
            Track::Line(_) => None,
            Track::Round(..) | Track::Oval(_) => Some((0.0, TAU, true)),
            Track::Fitted(fit) => Some((0.0, 1.0, known.fits[*fit].closed)),
            Track::Pulled { spline, closed, .. } => {
                let (from, to) = spline.domain();
                Some((from, to, *closed))
            }
            Track::Exact(piece) => Some((0.0, 1.0, (piece.start_point() - piece.end_point()).length() < 1e-9)),
        }
    }

    /// Into how many pieces it falls that are simple enough to be sampled at a few places.
    pub fn pieces(&self, known: &Known) -> usize {
        match self {
            Track::Line(_) => 1,
            Track::Round(..) | Track::Oval(_) => 4,
            Track::Fitted(fit) => 2 * known.fits[*fit].points.len(),
            Track::Pulled { spline, .. } => spline.points.len(),
            Track::Exact(piece) => match &piece.curve {
                geom::Curve::Spline(spline) => spline.points.len(),
                _ => 4,
            },
        }
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.y)
}

impl<'a> View<'a> {
    pub fn new(known: &'a Known, space: &'a Space, values: &'a [f64]) -> View<'a> {
        View { space: Some(space), ..View::of(known, values) }
    }

    /// The numbers of a sketch as they are.
    pub fn of(known: &'a Known, numbers: &'a [f64]) -> View<'a> {
        View {
            space: None,
            values: numbers,
            known,
            follows: vec![OnceCell::new(); known.fits.len()],
            spots: vec![OnceCell::new(); known.derived.len()],
            slopes: vec![OnceCell::new(); known.derived.len()],
        }
    }

    pub fn known(&self) -> &'a Known {
        self.known
    }

    /// Another one of the same numbers.
    pub fn again(&self) -> View<'a> {
        View { space: self.space, ..View::of(self.known, self.values) }
    }

    /// The unknown that a number of the sketch follows, with its weight.
    pub fn column(&self, slot: Slot) -> Option<(usize, f64)> {
        let space = self.space?;
        space.follows[slot].0.map(|column| (column, space.weights[column]))
    }

    /// The size of the box around a curve, for a line its length.
    pub fn size(&self, track: usize) -> f64 {
        let (from, to, _) = self.known.tracks[track].domain(self.known).unwrap_or((0.0, 1.0, false));
        let places = (0..=16).map(|i| self.spot(track, from + (to - from) * i as f64 / 16.0)[0]);
        let (mut low, mut high) = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
        for p in places {
            low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
            high = Vec2::new(high.x.max(p.x), high.y.max(p.y));
        }
        (high - low).length()
    }

    pub fn at(&self, slot: Slot) -> f64 {
        self.space.map_or_else(|| self.values[slot], |space| space.at(slot, self.values))
    }

    fn place(&self, slot: Slot) -> Vec3 {
        Vec3::new(self.at(slot), self.at(slot + 1), 0.0)
    }

    fn given(&self, fit: usize) -> Given {
        let fit = &self.known.fits[fit];
        let ends = fit.ends.map(|end| {
            end.map(|slot| {
                let (sin, cos) = self.at(slot).sin_cos();
                Vec3::new(cos, sin, 0.0)
            })
        });
        (fit.points.iter().map(|&point| self.place(point)).collect(), fit.closed, ends)
    }

    /// `None` where the points have no curve; everything about it is then no number.
    fn follow(&self, fit: usize) -> Option<&Follows> {
        let find = || self.known.remembered(self.given(fit));
        self.follows[fit].get_or_init(find).as_deref()
    }

    fn curve(&self, fit: usize) -> Option<&Spline> {
        self.follow(fit).map(|follows| &follows.curve)
    }

    /// A number that is worked out from others.
    pub fn value(&self, slot: Slot) -> f64 {
        let (id, part) = ((slot - BEYOND) / WIDE, (slot - BEYOND) % WIDE);
        self.spots[id].get_or_init(|| {
            let Derived { track, what } = self.known.derived[id];
            match what {
                What::Spot(at) => {
                    let [p, one, two, _] = self.spot(track, self.parameter(track, at));
                    [p.x, p.y, one.x, one.y, two.x, two.y]
                }
                What::Length(from, to) => {
                    let sum = self.leaves(track, from, to).iter().map(|&(_, weight, speed)| weight * speed).sum();
                    [sum, 0.0, 0.0, 0.0, 0.0, 0.0]
                }
            }
        })[part]
    }

    /// What it does when the unknowns move, each by its weight.
    pub fn slope(&self, slot: Slot) -> &[(usize, f64)] {
        let (id, part) = ((slot - BEYOND) / WIDE, (slot - BEYOND) % WIDE);
        let slopes = self.slopes[id].get_or_init(|| {
            let Derived { track, what } = self.known.derived[id];
            match what {
                What::Spot(at) => self.jet(track, at),
                What::Length(from, to) => {
                    let whole = self.length_slopes(track, from, to);
                    [whole, Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()]
                }
            }
        });
        &slopes[part]
    }

    pub fn parameter(&self, track: usize, at: At) -> f64 {
        match at {
            // Behind the seam a closed curve begins again.
            At::Own(slot) => match self.known.tracks[track].domain(self.known) {
                Some((from, to, true)) => from + (self.at(slot) - from).rem_euclid(to - from),
                _ => self.at(slot),
            },
            At::Fixed(t) => t,
            At::Under(point) => match &self.known.tracks[track] {
                Track::Oval(oval) => Reader::new(self).under(*oval, point).value,
                _ => f64::NAN,
            },
            At::Through(point) => match &self.known.tracks[track] {
                Track::Fitted(fit) => self.follow(*fit).map_or(f64::NAN, |follows| follows.place(point).0),
                _ => f64::NAN,
            },
        }
    }

    /// The parameter on an open spline next to a given one, and how far that one lies beyond it. There the spline goes on
    /// as a parabola, which stays near for longer than its own last piece would.
    fn beyond(&self, track: usize, t: f64) -> (f64, f64) {
        let own = matches!(self.known.tracks[track], Track::Fitted(_) | Track::Pulled { .. } | Track::Exact(_));
        match self.known.tracks[track].domain(self.known) {
            Some((from, to, false)) if own && t.is_finite() => (t.clamp(from, to), t - t.clamp(from, to)),
            _ => (t, 0.0),
        }
    }

    /// The place at a parameter and the first three derivatives there.
    pub fn spot(&self, track: usize, t: f64) -> [Vec2; 4] {
        let (t, by) = self.beyond(track, t);
        let spot = self.inner_spot(track, t);
        if by == 0.0 {
            return spot;
        }
        let [p, one, two, _] = spot;
        [p + one * by + two * (0.5 * by * by), one + two * by, two, Vec2::new(0.0, 0.0)]
    }

    fn inner_spot(&self, track: usize, t: f64) -> [Vec2; 4] {
        let none = Vec2::new(f64::NAN, f64::NAN);
        let sum = |spline: &Spline, point: &dyn Fn(usize) -> Vec2| {
            let (first, shares) = spline.shares(t);
            let mut sums = [Vec2::new(0.0, 0.0); 4];
            for (j, share) in shares.iter().enumerate() {
                for (sum, share) in sums.iter_mut().zip(share) {
                    *sum = *sum + point(first + j) * *share;
                }
            }
            sums
        };
        match &self.known.tracks[track] {
            Track::Fitted(fit) => match self.curve(*fit) {
                Some(curve) => sum(curve, &|i| flat(curve.points[i])),
                None => [none; 4],
            },
            Track::Pulled { points, spline, .. } => sum(spline, &|i| flat(self.place(points[i % points.len()]))),
            Track::Exact(piece) => {
                let way = piece.end - piece.start;
                let there = |t: f64| {
                    let [p, one, two] = piece.curve.derivatives(piece.start + way * t);
                    [flat(p), flat(one) * way, flat(two) * (way * way)]
                };
                let [p, one, two] = there(t);
                // It only steers the search, and what the search finds is checked with the others.
                let three = (there(t + 1e-5)[2] - there(t - 1e-5)[2]) * 0.5e5;
                [p, one, two, three]
            }
            Track::Line(_) | Track::Round(..) | Track::Oval(_) => {
                let [p, one, two] = self
                    .simple(&mut Reader::new(self), track, Number::constant(t))
                    .map(|v| Vec2::new(v.x.value, v.y.value));
                let three = if matches!(self.known.tracks[track], Track::Line(_)) { Vec2::new(0.0, 0.0) } else { -one };
                [p, one, two, three]
            }
        }
    }

    /// The jet of a curve that hangs on few numbers.
    fn simple(&self, reader: &mut Reader, track: usize, t: Number) -> Jet {
        let zero = Pair { x: Number::constant(0.0), y: Number::constant(0.0) };
        match &self.known.tracks[track] {
            Track::Line((start, end)) => {
                let (from, along) = (reader.point(*start), reader.between(*start, *end));
                [from + along.times(t), along, zero]
            }
            Track::Round(centre, radius) => {
                let (centre, radius) = (reader.point(*centre), reader.term(radius.term()));
                let out = Pair { x: t.cos(), y: t.sin() }.times(radius);
                [centre + out, out.left(), zero - out]
            }
            Track::Oval(oval) => {
                let (axis, first, second) = reader.oval(*oval);
                let centre = reader.point(oval.centre);
                let (x, y) = (axis.times(first), axis.left().times(second));
                let out = x.times(t.cos()) + y.times(t.sin());
                [centre + out, y.times(t.cos()) - x.times(t.sin()), zero - out]
            }
            _ => [zero; 3],
        }
    }

    /// Adds what a number of the sketch does.
    fn push(&self, slopes: &mut Slopes, slot: Slot, factor: f64) {
        if let Some((column, weight)) = self.column(slot)
            && factor != 0.0
        {
            slopes.push((column, factor * weight));
        }
    }

    fn jet(&self, track: usize, at: At) -> [Slopes; WIDE] {
        let mut jet: [Slopes; WIDE] = Default::default();
        match &self.known.tracks[track] {
            Track::Line(_) | Track::Round(..) | Track::Oval(_) => {
                let mut reader = Reader::new(self);
                let t = match (at, &self.known.tracks[track]) {
                    (At::Own(slot), _) => reader.number(slot),
                    (At::Under(point), Track::Oval(oval)) => reader.under(*oval, point),
                    _ => Number::constant(self.parameter(track, at)),
                };
                let numbers = self.simple(&mut reader, track, t);
                for (i, number) in numbers.iter().flat_map(|pair| [pair.x, pair.y]).enumerate() {
                    jet[i] = reader.slopes(&number);
                }
                return jet;
            }
            Track::Fitted(id) => {
                let Some(follows) = self.follow(*id) else { return jet };
                let fit = &self.known.fits[*id];
                let (t, by) = self.beyond(track, self.parameter(track, at));
                let pulls = [0, 1, 2].map(|order| follows.at(t, order));
                for (order, factor, pulls) in taylor(by).map(|(to, from, factor)| (to, factor, &pulls[from])) {
                    for (point, pull) in fit.points.iter().zip(&pulls.points) {
                        for (own, pull) in pull[..2].iter().enumerate() {
                            self.push(&mut jet[2 * order], point + own, factor * pull.x);
                            self.push(&mut jet[2 * order + 1], point + own, factor * pull.y);
                        }
                    }
                    for (end, share) in fit.ends.iter().zip(pulls.ends) {
                        if let Some(slot) = *end {
                            let (sin, cos) = self.at(slot).sin_cos();
                            self.push(&mut jet[2 * order], slot, -sin * share * factor);
                            self.push(&mut jet[2 * order + 1], slot, cos * share * factor);
                        }
                    }
                }
                if let At::Through(point) = at {
                    let spot = self.spot(track, t);
                    for (slot, pull) in fit.points.iter().zip(follows.place(point).1) {
                        for order in 0..3 {
                            for (own, pull) in [pull.x, pull.y].into_iter().enumerate() {
                                self.push(&mut jet[2 * order], slot + own, spot[order + 1].x * pull);
                                self.push(&mut jet[2 * order + 1], slot + own, spot[order + 1].y * pull);
                            }
                        }
                    }
                }
            }
            Track::Pulled { points, spline, .. } => {
                let (t, by) = self.beyond(track, self.parameter(track, at));
                let (first, shares) = spline.shares(t);
                for (j, share) in shares.iter().enumerate() {
                    let point = points[(first + j) % points.len()];
                    for (order, from, factor) in taylor(by) {
                        self.push(&mut jet[2 * order], point, share[from] * factor);
                        self.push(&mut jet[2 * order + 1], point + 1, share[from] * factor);
                    }
                }
            }
            Track::Exact(_) => {}
        }
        if let At::Own(slot) = at {
            let spot = self.spot(track, self.parameter(track, at));
            for order in 0..3 {
                self.push(&mut jet[2 * order], slot, spot[order + 1].x);
                self.push(&mut jet[2 * order + 1], slot, spot[order + 1].y);
            }
        }
        jet
    }

    /// The limits of a length. One around an ellipse is more than nothing and at most a whole turn.
    pub fn limits(&self, track: usize, from: At, to: At) -> (f64, f64) {
        let (from, to) = (self.parameter(track, from), self.parameter(track, to));
        let around = matches!(self.known.tracks[track], Track::Oval(_));
        let turn = if around { (to - from).rem_euclid(TAU) } else { to - from };
        (from, if around && turn == 0.0 { from + TAU } else { from + turn })
    }

    /// Parameters, their weights and the speeds there, whose products add up to a length. Gauss' rule is taken on pieces
    /// that are halved until halving changes nothing.
    fn leaves(&self, track: usize, from: At, to: At) -> Vec<(f64, f64, f64)> {
        let (from, to) = self.limits(track, from, to);
        if !(from.is_finite() && to.is_finite()) {
            return vec![(f64::NAN, f64::NAN, f64::NAN)];
        }
        let known = &self.known.tracks[track];
        let mut borders = vec![from];
        let knots: Vec<f64> = match known {
            Track::Fitted(fit) => self.curve(*fit).map_or(Vec::new(), |curve| curve.knots.clone()),
            Track::Pulled { spline, .. } => spline.knots.clone(),
            _ => (1..8).map(|i| from + (to - from) * i as f64 / 8.0).collect(),
        };
        let (low, high) = (from.min(to), from.max(to));
        borders.extend(knots.into_iter().filter(|&t| t > low && t < high));
        borders.push(to);
        if to < from {
            borders[1..].sort_by(|a, b| b.total_cmp(a));
        }
        borders.dedup();
        let mut leaves = Vec::new();
        let mut open: Vec<(f64, f64, usize)> = borders.windows(2).rev().map(|pair| (pair[0], pair[1], 0)).collect();
        let sum = |leaves: &[(f64, f64, f64)]| -> f64 { leaves.iter().map(|leaf| leaf.1 * leaf.2).sum() };
        // Of a curve far from the origin the rounding is more than the limit, and halving would not end
        let mut left = 1000 + 32 * open.len();
        while let Some((a, b, depth)) = open.pop() {
            let middle = 0.5 * (a + b);
            let whole = self.gauss(track, a, b);
            let mut halves = self.gauss(track, a, middle);
            halves.extend(self.gauss(track, middle, b));
            if depth >= 24 || left == 0 || !((sum(&whole) - sum(&halves)).abs() > 1e-13 * sum(&halves).abs()) {
                leaves.extend(halves);
            } else {
                left -= 1;
                open.push((middle, b, depth + 1));
                open.push((a, middle, depth + 1));
            }
        }
        leaves
    }

    fn gauss(&self, track: usize, a: f64, b: f64) -> Vec<(f64, f64, f64)> {
        let (middle, half) = (0.5 * (a + b), 0.5 * (b - a));
        let one = |x: f64, weight: f64| {
            let t = middle + half * x;
            (t, half * weight, self.spot(track, t)[1].length())
        };
        GAUSS.iter().flat_map(|&(x, weight)| [one(-x, weight), one(x, weight)]).collect()
    }

    fn length_slopes(&self, track: usize, from: At, to: At) -> Slopes {
        let mut sums = vec![0.0; self.values.len()];
        let mut add = |jet: [Slopes; WIDE], way: Vec2, factor: f64| {
            for (slopes, factor) in jet[2..4].iter().zip([way.x * factor, way.y * factor]) {
                for &(column, slope) in slopes {
                    sums[column] += factor * slope;
                }
            }
        };
        for (t, weight, speed) in self.leaves(track, from, to) {
            let way = self.spot(track, t)[1];
            if speed > 0.0 {
                add(self.jet(track, At::Fixed(t)), way * (1.0 / speed), weight);
            }
        }
        // The ends of the piece move as well.
        for (at, sign) in [(from, -1.0), (to, 1.0)] {
            let speed = self.spot(track, self.parameter(track, at))[1].length();
            for (column, slope) in self.parameter_slopes(track, at) {
                sums[column] += sign * speed * slope;
            }
        }
        sums.into_iter().enumerate().filter(|&(_, slope)| slope != 0.0).collect()
    }

    fn parameter_slopes(&self, track: usize, at: At) -> Slopes {
        let mut slopes = Vec::new();
        match (at, &self.known.tracks[track]) {
            (At::Own(slot), _) => self.push(&mut slopes, slot, 1.0),
            (At::Under(point), Track::Oval(oval)) => {
                let mut reader = Reader::new(self);
                let angle = reader.under(*oval, point);
                slopes = reader.slopes(&angle);
            }
            (At::Through(point), Track::Fitted(id)) => {
                if let Some(follows) = self.follow(*id) {
                    for (slot, pull) in self.known.fits[*id].points.iter().zip(follows.place(point).1) {
                        self.push(&mut slopes, *slot, pull.x);
                        self.push(&mut slopes, slot + 1, pull.y);
                    }
                }
            }
            _ => {}
        }
        slopes
    }
}

impl Reader<'_> {
    /// The parameter of an ellipse at which a point on it lies.
    fn under(&mut self, oval: Oval, point: Slot) -> Number {
        let (axis, first, second) = self.oval(oval);
        let out = self.between(oval.centre, point);
        Pair { x: out.dot(axis) / first, y: axis.cross(out) / second }.angle()
    }
}

/// What the place and its first two derivatives beyond an end are made of: which of them, from which of those at the
/// end, and how much of it.
fn taylor(by: f64) -> impl Iterator<Item = (usize, usize, f64)> {
    let all = [(0, 0, 1.0), (1, 1, 1.0), (2, 2, 1.0), (0, 1, by), (1, 2, by), (0, 2, 0.5 * by * by)];
    all.into_iter().take(if by == 0.0 { 3 } else { 6 })
}

/// The direction of a curve at a place that was worked out.
pub fn way(spot: Slot) -> Heading {
    Heading::Way(spot + 2)
}

/// Gauss' rule with 16 places: the positive places in -1 to 1 and their weights (Abramowitz and Stegun, table 25.4).
const GAUSS: [(f64, f64); 8] = [
    (0.09501250983763744, 0.18945061045506850),
    (0.28160355077925891, 0.18260341504492359),
    (0.45801677765722739, 0.16915651939500254),
    (0.61787624440264375, 0.14959598881657673),
    (0.75540440835500303, 0.12462897125553387),
    (0.86563120238783174, 0.09515851168249278),
    (0.94457502307323258, 0.06225352393864789),
    (0.98940093499164993, 0.02715245941175409),
];
