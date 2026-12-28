// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Equations between the numbers of a sketch, and by how much they are missed.

use std::f64::consts::TAU;

use super::Link;
use super::number::{Number, Pair, WIDTH};
use super::track::{BEYOND, View};

/// The place of a number in `System::start`. A point is named by the place of its x; its y follows. From `BEYOND` on it
/// names a number that is worked out from others.
pub type Slot = usize;

/// Two points of a line, by their slots.
pub type Leg = (Slot, Slot);

/// The sum of its terms, each times its factor, is `value`.
#[derive(Clone, Debug)]
pub struct Equation {
    /// `None` for what an arc demands by itself: that both its ends have the same distance from the centre.
    pub link: Option<Link>,
    pub terms: Vec<(f64, Term)>,
    /// The sum may as well be the opposite of `value`.
    pub either_sign: bool,
    pub value: f64,
    /// It asks for the foot of a shortest way on a curve, by its parameter. When the parameter is held, because the curve
    /// ends there, it says nothing.
    pub foot: Option<Slot>,
}

/// What an equation adds up; all in millimetres but for the angles, sines and bends, whose factors make up for it.
#[derive(Clone, Copy, Debug)]
pub enum Term {
    Slot(Slot),
    /// The distance of two points.
    Span(Slot, Slot),
    /// How far a spot lies to the left of a line.
    Beside(Leg, Spot),
    /// How much further along a line the second point lies.
    Ahead(Leg, Slot, Slot),
    /// How far an ellipse reaches to each side of a line through its centre with the direction of this line.
    Reach(Leg, Oval),
    /// 1 on an ellipse, 0 in its centre.
    Within(Slot, Oval),
    Sine(Heading, Heading),
    Cosine(Heading, Heading),
    /// The angle from the first direction to the second, less the given one, from -pi to pi.
    Turn(Heading, Heading, f64),
    /// How much a polyline bends at its second point: the curvature of a spline pulled by it, but for a factor.
    /// Times the lengths of its first leg and of the given one, so that it gets no smaller by moving points far away.
    Bend([Slot; 3], Leg),
    /// The same, seen in the direction of that leg: times the cosine between it and the first leg.
    BendAlong([Slot; 3], Leg),
    /// The curvature of the spline at the first of the three points, times how far a centre lies to the left of it
    /// there, less 1: 0 for the centre of curvature. The factor is that from the bend to the curvature.
    CentreBeside([Slot; 3], f64, Slot),
    /// How much one radius is larger than the other, whichever it is.
    Between(Radius, Radius),
    /// How far two circles with these radii are apart when they cross at right angles.
    Hypot(Radius, Radius),
    /// The curvature of a curve at a place that was worked out, positive when it bends to the left.
    Curvature(Slot),
    /// The curvature at the first place, seen in the direction that the curve at the second place has.
    CurvatureAlong(Slot, Slot),
    /// The curvature at a place that was worked out, times how far a centre lies to the left there, less 1.
    CentreAt(Slot, Slot),
    /// How much further the second point lies in a direction.
    Forward(Heading, Slot, Slot),
    /// The angle of an arc from more than 0 to a whole turn: its centre, its start and its end.
    Sweep(Slot, Slot, Slot),
    /// The length of an arc.
    Bow(Slot, Slot, Slot),
    /// The length of a vector.
    Long(Slot),
    /// How far a point lies from where another one goes when it is turned around a centre by a number of steps. The last
    /// one tells whether it is along x (0) or along y (1).
    Swung {
        centre: Slot,
        from: Slot,
        to: Slot,
        step: Slot,
        times: f64,
        own: usize,
    },
    /// The angle `to` less `from` less a number of steps, less a number.
    Swept {
        from: Slot,
        to: Slot,
        step: Slot,
        times: f64,
        less: f64,
    },
}

/// The radius of a circle, or of an arc by its centre and its start.
#[derive(Clone, Copy, Debug)]
pub enum Radius {
    Own(Slot),
    Span(Slot, Slot),
}

impl Radius {
    pub fn term(self) -> Term {
        match self {
            Radius::Own(slot) => Term::Slot(slot),
            Radius::Span(centre, start) => Term::Span(centre, start),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Spot {
    Point(Slot),
    Middle(Slot, Slot),
    Mirrored(Slot, Leg),
}

/// The centre of an ellipse, and where its direction and its two radii begin.
#[derive(Clone, Copy, Debug)]
pub struct Oval {
    pub centre: Slot,
    pub sizes: Slot,
}

/// The direction of a curve at a point on it.
#[derive(Clone, Copy, Debug)]
pub enum Heading {
    Leg(Slot, Slot),
    /// Around a centre, at a point.
    Around(Slot, Slot),
    Oval(Oval, Slot),
    Angle(Slot),
    /// A vector.
    Way(Slot),
    /// Always the same angle.
    Fixed(f64),
    /// The direction of an angle, mirrored at a line.
    Mirrored(Slot, Leg),
}

/// Reads numbers for one equation and keeps apart which unknowns they came from.
pub struct Reader<'a> {
    view: &'a View<'a>,
    /// Unknowns, or slots of numbers that were worked out.
    columns: [usize; WIDTH],
    used: usize,
}

/// How the numbers of a sketch follow from the unknowns that are really free.
#[derive(Clone, Debug, Default)]
pub struct Space {
    /// For each slot the unknown that it follows, if it is not constant, and what is added to it.
    pub follows: Vec<(Option<usize>, f64)>,
    /// For each unknown how far it goes when the solver goes one step of length 1.
    pub weights: Vec<f64>,
}

impl Space {
    pub fn at(&self, slot: Slot, values: &[f64]) -> f64 {
        let (column, offset) = self.follows[slot];
        match column {
            Some(column) => values[column] + offset,
            None => offset,
        }
    }
}

impl<'a> Reader<'a> {
    pub fn new(view: &'a View<'a>) -> Reader<'a> {
        Reader { view, columns: [0; WIDTH], used: 0 }
    }

    /// What the unknowns do to a number that was made of numbers from here.
    pub fn slopes(&self, number: &Number) -> Vec<(usize, f64)> {
        let mut slopes = Vec::with_capacity(self.used);
        for (&column, &slope) in self.columns[..self.used].iter().zip(&number.slope) {
            if column < BEYOND {
                slopes.push((column, slope));
            } else {
                slopes.extend(self.view.slope(column).iter().map(|&(unknown, own)| (unknown, own * slope)));
            }
        }
        if self.columns[..self.used].iter().any(|&column| column >= BEYOND) {
            slopes.sort_by_key(|entry| entry.0);
            slopes.dedup_by(|next, before| {
                let same = next.0 == before.0;
                if same {
                    before.1 += next.1;
                }
                same
            });
        }
        slopes
    }

    fn column(&mut self, column: usize) -> usize {
        let mut i = 0;
        while i < self.used && self.columns[i] != column {
            i += 1;
        }
        if i == self.used {
            self.columns[i] = column;
            self.used += 1;
        }
        i
    }

    pub fn number(&mut self, slot: Slot) -> Number {
        if slot >= BEYOND {
            let mut number = Number::constant(self.view.value(slot));
            number.slope[self.column(slot)] = 1.0;
            return number;
        }
        let mut number = Number::constant(self.view.at(slot));
        if let Some((column, weight)) = self.view.column(slot) {
            number.slope[self.column(column)] = weight;
        }
        number
    }

    pub fn point(&mut self, slot: Slot) -> Pair {
        Pair { x: self.number(slot), y: self.number(slot + 1) }
    }

    pub fn between(&mut self, from: Slot, to: Slot) -> Pair {
        let from = self.point(from);
        self.point(to) - from
    }

    fn heading(&mut self, heading: Heading) -> Pair {
        match heading {
            Heading::Leg(from, to) => self.between(from, to),
            Heading::Around(centre, at) => self.between(centre, at).left(),
            Heading::Oval(oval, at) => {
                let (axis, first, second) = self.oval(oval);
                let out = self.between(oval.centre, at);
                let (u, v) = (out.dot(axis) / (first * first), axis.cross(out) / (second * second));
                (axis.times(u) + axis.left().times(v)).left()
            }
            Heading::Angle(slot) => {
                let angle = self.number(slot);
                Pair { x: angle.cos(), y: angle.sin() }
            }
            Heading::Way(slot) => self.point(slot),
            Heading::Fixed(angle) => Pair { x: Number::constant(angle.cos()), y: Number::constant(angle.sin()) },
            Heading::Mirrored(slot, axis) => {
                let angle = self.number(slot);
                Pair { x: angle.cos(), y: angle.sin() }.mirrored(self.between(axis.0, axis.1))
            }
        }
    }

    /// The direction of its first axis and its two radii.
    pub fn oval(&mut self, oval: Oval) -> (Pair, Number, Number) {
        let axis = self.heading(Heading::Angle(oval.sizes));
        (axis, self.number(oval.sizes + 1), self.number(oval.sizes + 2))
    }

    pub fn term(&mut self, term: Term) -> Number {
        match term {
            Term::Slot(slot) => self.number(slot),
            Term::Span(from, to) => self.between(from, to).length(),
            Term::Beside(line, spot) => {
                let along = self.between(line.0, line.1);
                let spot = match spot {
                    Spot::Point(slot) => self.between(line.0, slot),
                    Spot::Middle(one, two) => {
                        let (one, two) = (self.between(line.0, one), self.between(line.0, two));
                        (one + two).times(Number::constant(0.5))
                    }
                    Spot::Mirrored(slot, axis) => {
                        let mirrored = self.between(axis.0, slot).mirrored(self.between(axis.0, axis.1));
                        mirrored + self.between(line.0, axis.0)
                    }
                };
                along.cross(spot) / along.length()
            }
            Term::Ahead(line, from, to) => {
                let along = self.between(line.0, line.1);
                along.dot(self.between(from, to)) / along.length()
            }
            Term::Reach(line, oval) => {
                let along = self.between(line.0, line.1);
                let (axis, first, second) = self.oval(oval);
                let (u, v) = (first * along.cross(axis), second * along.dot(axis));
                (u * u + v * v).sqrt() / along.length()
            }
            Term::Within(point, oval) => {
                let out = self.between(oval.centre, point);
                let (axis, first, second) = self.oval(oval);
                Pair { x: out.dot(axis) / first, y: axis.cross(out) / second }.length()
            }
            Term::Sine(one, two) => {
                let (one, two) = (self.heading(one), self.heading(two));
                one.cross(two) / (one.length() * two.length())
            }
            Term::Cosine(one, two) => {
                let (one, two) = (self.heading(one), self.heading(two));
                one.dot(two) / (one.length() * two.length())
            }
            Term::Turn(one, two, less) => {
                let (one, two) = (self.heading(one), self.heading(two));
                let turn = Pair { x: one.dot(two), y: one.cross(two) };
                let less = Pair { x: Number::constant(less.cos()), y: Number::constant(less.sin()) };
                Pair { x: less.dot(turn), y: less.cross(turn) }.angle()
            }
            Term::Bend([a, b, c], leg) => {
                let (one, two) = (self.between(a, b), self.between(b, c));
                one.cross(two) * self.between(leg.0, leg.1).length() / one.dot(one)
            }
            Term::Between(one, two) => {
                let difference = self.term(one.term()) - self.term(two.term());
                if difference.value < 0.0 { -difference } else { difference }
            }
            Term::BendAlong([a, b, c], leg) => {
                let (one, two, leg) = (self.between(a, b), self.between(b, c), self.between(leg.0, leg.1));
                one.cross(two) * one.dot(leg) / (one.dot(one) * one.length())
            }
            Term::CentreBeside([a, b, c], factor, centre) => {
                let (one, two, out) = (self.between(a, b), self.between(b, c), self.between(a, centre));
                let square = one.dot(one);
                one.cross(two) * one.cross(out) * factor / (square * square) - Number::constant(1.0)
            }
            Term::Hypot(one, two) => {
                let (one, two) = (self.term(one.term()), self.term(two.term()));
                Pair { x: one, y: two }.length()
            }
            Term::Curvature(spot) => {
                let (one, two) = (self.point(spot + 2), self.point(spot + 4));
                let speed = one.length();
                one.cross(two) / (speed * speed * speed)
            }
            Term::CurvatureAlong(spot, other) => {
                let (one, two, along) = (self.point(spot + 2), self.point(spot + 4), self.point(other + 2));
                let square = one.dot(one);
                one.cross(two) * one.dot(along) / (square * square * along.length())
            }
            Term::CentreAt(spot, centre) => {
                let (one, two, out) = (self.point(spot + 2), self.point(spot + 4), self.between(spot, centre));
                let square = one.dot(one);
                one.cross(two) * one.cross(out) / (square * square) - Number::constant(1.0)
            }
            Term::Forward(heading, from, to) => {
                let way = self.heading(heading);
                way.dot(self.between(from, to)) / way.length()
            }
            Term::Sweep(centre, start, end) => {
                let (from, to) = (self.between(centre, start), self.between(centre, end));
                let mut turn = Pair { x: from.dot(to), y: from.cross(to) }.angle();
                if turn.value <= 0.0 {
                    turn.value += TAU;
                }
                turn
            }
            Term::Bow(centre, start, end) => {
                self.term(Term::Sweep(centre, start, end)) * self.between(centre, start).length()
            }
            Term::Swept { from, to, step, times, less } => {
                self.number(to) - self.number(from) - self.number(step) * times - Number::constant(less)
            }
            Term::Long(slot) => self.point(slot).length(),
            Term::Swung { centre, from, to, step, times, own } => {
                let angle = self.number(step) * times;
                let (out, copy) = (self.between(centre, from), self.between(centre, to));
                let (cos, sin) = (angle.cos(), angle.sin());
                if own == 0 { copy.x - (out.x * cos - out.y * sin) } else { copy.y - (out.x * sin + out.y * cos) }
            }
        }
    }
}

impl Equation {
    fn sum(&self, reader: &mut Reader) -> Number {
        let mut sum = Number::constant(0.0);
        for &(factor, term) in &self.terms {
            sum = sum + reader.term(term) * factor;
        }
        if self.either_sign && sum.value < 0.0 { -sum } else { sum }
    }

    /// By how much the equation is missed.
    pub fn off(&self, view: &View) -> f64 {
        self.sum(&mut Reader::new(view)).value - self.value
    }

    /// The same, and how that changes with each unknown it depends on.
    pub fn miss(&self, view: &View) -> (f64, Vec<(usize, f64)>) {
        let mut reader = Reader::new(view);
        let sum = self.sum(&mut reader);
        (sum.value - self.value, reader.slopes(&sum))
    }

    /// The unknowns that it depends on, also where a small step of them changes nothing just now.
    pub fn unknowns(&self, view: &View) -> Vec<usize> {
        let mut reader = Reader::new(view);
        self.sum(&mut reader);
        let mut unknowns = Vec::new();
        for &column in &reader.columns[..reader.used] {
            if column < BEYOND {
                unknowns.push(column);
            } else {
                let slots = view.known().slots(column);
                unknowns.extend(slots.into_iter().filter_map(|slot| Some(view.column(slot)?.0)));
            }
        }
        unknowns
    }
}
