// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way of a corner between two sides that both move outwards.
//!
//! The corner is where the two sides cross. With u on the side that ends there, v on the one that begins there and the
//! height h it solves two equations in three unknowns, so it runs along a curve through (u, v, h). `Track::moving`
//! follows that curve in steps, as the book of Allgower and Georg on numerical continuation describes it: a step along
//! the tangent, then back to the curve at a right angle. That also works where two sides touch and u and v change much
//! faster than the height.

use super::side::{Kind, Side};
use num::{Vec2, solve};

/// A place on the way: u, v and h.
pub(crate) type Place = [f64; 3];

/// More steps than any way needs that ends.
const MOST: usize = 5000;
/// The largest turn between two steps, as a sine.
const TURN: f64 = 0.12;

#[derive(Clone, Debug)]
pub(crate) enum Track {
    /// The corner keeps its u and its v: the sides pass smoothly into each other, or an open outline ends there.
    Still(Place),
    Moving {
        /// They rise, and between two of them the way is nearly straight.
        places: Vec<Place>,
        /// Above the last place the two sides do not cross.
        lost: bool,
    },
}

/// The equations at a place: what is left of them, and their slopes by u, v and h.
fn equations([a, b]: [&Side; 2], [u, v, h]: Place) -> (Vec2, [Vec2; 3]) {
    let ([p, pu, ph], [q, qv, qh]) = (a.moving(u, h), b.moving(v, h));
    (p - q, [pu, -qv, ph - qh])
}

fn dot(a: Place, b: Place) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn plus(a: Place, b: Place, factor: f64) -> Place {
    [a[0] + b[0] * factor, a[1] + b[1] * factor, a[2] + b[2] * factor]
}

fn unit(a: Place) -> Option<Place> {
    let length = dot(a, a).sqrt();
    (length > 1e-14 && length.is_finite()).then(|| a.map(|x| x / length))
}

/// All lengths here are millimetres: u and v are multiplied with the size of their sides.
struct Pair<'a> {
    sides: [&'a Side; 2],
}

impl Pair<'_> {
    fn sizes(&self) -> Place {
        [self.sides[0].size, self.sides[1].size, 1.0]
    }

    fn real(&self, x: Place) -> Place {
        let [a, b, _] = self.sizes();
        [x[0] / a, x[1] / b, x[2]]
    }

    fn scaled(&self, x: Place) -> Place {
        let [a, b, _] = self.sizes();
        [x[0] * a, x[1] * b, x[2]]
    }

    /// The place on the way in the plane through `x` across `across`, from a place nearby. `x` and the answer are scaled.
    fn settle(&self, x: Place, across: Place, reach: f64) -> Option<Place> {
        let [su, sv, _] = self.sizes();
        let mut now = x;
        let mut last = f64::INFINITY;
        for _ in 0..30 {
            let (rest, [fu, fv, fh]) = equations(self.sides, self.real(now));
            let off = dot(plus(now, x, -1.0), across);
            let matrix = [[fu.x / su, fv.x / sv, fh.x], [fu.y / su, fv.y / sv, fh.y], across];
            let step = solve(matrix, [-rest.x, -rest.y, -off])?;
            let size = dot(step, step).sqrt();
            if !size.is_finite() {
                return None;
            }
            // Rounding decides about the last digits
            if size >= last * 0.5 && last < 1e-9 * (1.0 + reach) {
                return Some(now);
            }
            now = plus(now, step, 1.0);
            let gone = plus(now, x, -1.0);
            if dot(gone, gone).sqrt() > reach {
                return None;
            }
            last = size;
            if size < 1e-15 * (1.0 + dot(now, now).sqrt()) {
                return Some(now);
            }
        }
        (last < 1e-9).then_some(now)
    }

    fn tangent(&self, x: Place) -> Option<Place> {
        let [su, sv, _] = self.sizes();
        let (_, [fu, fv, fh]) = equations(self.sides, self.real(x));
        let (fu, fv) = (fu / su, fv / sv);
        unit([fv.cross(fh), fh.cross(fu), fu.cross(fv)])
    }

    fn is_folded(&self, x: Place) -> bool {
        let [u, v, h] = self.real(x);
        self.sides[0].stretch(u, h) <= 0.0 || self.sides[1].stretch(v, h) <= 0.0
    }
}

impl Track {
    /// Follows the corner from a place where the two sides cross or touch up to the height `top`. Where they touch, the
    /// one that ends there gets shorter.
    pub fn moving(sides: [&Side; 2], from: Place, top: f64) -> Track {
        let pair = Pair { sides };
        let mut places = vec![from];
        let mut now = pair.scaled(from);
        if top - from[2] <= 0.0 {
            return Track::Moving { places, lost: false };
        }
        let lost = |places| Track::Moving { places, lost: true };
        let Some(mut way) = pair.tangent(now) else { return lost(places) };
        if way[2].abs() < 1e-7 {
            // The sides touch: the height has its lowest value here
            if way[0] > 0.0 {
                way = way.map(|x| -x);
            }
        } else if way[2] < 0.0 {
            way = way.map(|x| -x);
        }
        let straight = sides.iter().all(|side| side.kind == Kind::Line);
        let round = sides.iter().filter(|side| side.kind != Kind::Line).map(|side| side.size);
        let scale = round.fold(f64::INFINITY, f64::min).min(1e3);
        let mut step = if straight { f64::INFINITY } else { (top - from[2]).min(0.05 * scale) };
        for _ in 0..MOST {
            if straight && way[2] <= 0.0 {
                return lost(places);
            }
            // Not beyond the top
            let rest = top - now[2];
            let ends = way[2] > 0.0 && step * way[2] >= rest;
            let length = if ends { rest / way[2] } else { step };
            let guess = plus(now, way, length);
            let across = if ends { [0.0, 0.0, 1.0] } else { way };
            let next = pair.settle(guess, across, 0.3 * length).filter(|next| !pair.is_folded(*next));
            let next = next.and_then(|next| Some((next, pair.tangent(next)?)));
            let fits = next.filter(|(next, new)| {
                let new = if dot(*new, way) < 0.0 { new.map(|x| -x) } else { *new };
                dot(new, way) > (1.0 - TURN * TURN / 2.0) && next[2] > now[2] - 1e-15
            });
            let Some((next, new)) = fits else {
                step = length / 2.0;
                if step < 1e-9 {
                    return lost(places);
                }
                continue;
            };
            let new = if dot(new, way) < 0.0 { new.map(|x| -x) } else { new };
            if new[2] <= 0.0 {
                // The sides touch between the two places, and above that they do not cross
                let place = |part: f64| pair.settle(plus(now, way, length * part), way, 0.3 * length);
                let rise = |part: f64| {
                    let slope = place(part).and_then(|x| pair.tangent(x)).unwrap_or(new);
                    slope[2] * dot(slope, way).signum()
                };
                if let Some(last) = place(search(rise, 0.0, 1.0)).filter(|last| last[2] > now[2]) {
                    places.push(pair.real(last));
                }
                return lost(places);
            }
            places.push(pair.real(next));
            if ends {
                let last = places.len() - 1;
                places[last][2] = top;
                return Track::Moving { places, lost: false };
            }
            (now, way) = (next, new);
            step = length * 1.6;
        }
        lost(places)
    }

    /// Follows the corner that is left when the smooth end of a side folds: from there the two sides cross.
    /// `folds` says which of the two folds at `from`.
    pub fn opening(sides: [&Side; 2], from: Place, folds: [bool; 2], top: f64) -> Track {
        let pair = Pair { sides };
        let start = pair.scaled(from);
        let ends = [sides[0].span[1] - sides[0].span[0], sides[1].span[1] - sides[1].span[0]];
        let reach = (ends[0] * sides[0].size).min(ends[1] * sides[1].size).min(1e3);
        let mut first = Vec::new();
        // The nearer the place, the less do the equations settle it: so from far to near, and only as far as it goes
        let mut guess: Option<Place> = None;
        for k in 1..18 {
            let s = reach * 0.25 * 0.6f64.powi(k);
            let across = if folds[0] { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            let place = match guess {
                // The two parameters go like the way from the fold, the height like its square
                Some(old) => {
                    let part = plus(old, start, -1.0);
                    let square = if folds[0] && folds[1] { 0.36 } else { 0.6 };
                    [start[0] + part[0] * 0.6, start[1] + part[1] * 0.6, start[2] + part[2] * square]
                }
                None => {
                    let other = if folds[0] && folds[1] { s } else { 0.0 };
                    let [a, b] = if folds[0] { [s, other] } else { [other, s] };
                    [start[0] - a, start[1] + b, start[2]]
                }
            };
            let found = pair.settle(place, across, 4.0 * s).filter(|x| {
                !pair.is_folded(*x) && x[2] > start[2] && x[0] <= start[0] + 1e-9 && x[1] >= start[1] - 1e-9
            });
            match found {
                Some(x) => {
                    guess = Some(x);
                    if x[2] <= top {
                        first.push(x);
                    }
                }
                // Far away nothing need be found yet
                None if guess.is_some() => break,
                None => {}
            }
        }
        first.reverse();
        let Some(last) = first.last().copied() else { return Track::Moving { places: vec![from], lost: true } };
        let mut places = vec![from];
        places.extend(first.iter().map(|x| pair.real(*x)));
        if last[2] >= top {
            return Track::Moving { places, lost: false };
        }
        places.pop();
        let Track::Moving { places: rest, lost } = Track::moving(sides, pair.real(last), top) else {
            return Track::Still(from);
        };
        places.extend(rest);
        Track::Moving { places, lost }
    }

    /// The place at a part from 0 to 1 of the way between two neighbours in the list.
    pub fn between(sides: [&Side; 2], ends: [Place; 2], part: f64) -> Place {
        let pair = Pair { sides };
        let [a, b] = ends.map(|end| pair.scaled(end));
        let guess = plus(a, plus(b, a, -1.0), part);
        if part <= 0.0 || part >= 1.0 || sides.iter().all(|side| side.kind == Kind::Line) {
            return if part >= 1.0 { ends[1] } else { pair.real(guess) };
        }
        let way = plus(b, a, -1.0);
        let settled = unit(way).and_then(|across| pair.settle(guess, across, dot(way, way).sqrt()));
        pair.real(settled.unwrap_or(guess))
    }

    /// The corner at a height, between the first and the last one that it has. `sides` are those it was made with.
    pub fn at(&self, sides: [&Side; 2], h: f64) -> Place {
        let places = match self {
            Track::Still([u, v, _]) => return [*u, *v, h],
            Track::Moving { places, .. } => places,
        };
        let next = places.partition_point(|place| place[2] < h);
        if next == 0 {
            return places[0];
        }
        if next == places.len() {
            return places[next - 1];
        }
        let ends = [places[next - 1], places[next]];
        let find = |value: f64| (value - ends[0][2]) / (ends[1][2] - ends[0][2]);
        if sides.iter().all(|side| side.kind == Kind::Line) {
            let [u, v, _] = Track::between(sides, ends, find(h));
            return [u, v, h];
        }
        let place = search(|part| Track::between(sides, ends, part)[2] - h, 0.0, 1.0);
        let [u, v, _] = Track::between(sides, ends, place);
        [u, v, h]
    }

    /// Up to where it is known.
    pub fn end(&self) -> f64 {
        match self {
            Track::Still(_) => f64::INFINITY,
            Track::Moving { places, .. } => places[places.len() - 1][2],
        }
    }

    pub fn is_lost(&self) -> bool {
        matches!(self, Track::Moving { lost: true, .. })
    }
}

/// Where a function that changes its sign between two places is zero: the secant, held inside as Brent does it, with
/// halving where it is slow.
pub(crate) fn search(function: impl Fn(f64) -> f64, low: f64, high: f64) -> f64 {
    let (mut a, mut b) = (low, high);
    let (mut fa, mut fb) = (function(a), function(b));
    if fa == 0.0 {
        return a;
    }
    if fb == 0.0 || (fa < 0.0) == (fb < 0.0) {
        return b;
    }
    for round in 0..200 {
        let width = b - a;
        if width.abs() <= 4.0 * f64::EPSILON * (a.abs() + b.abs()) {
            break;
        }
        let guess = if round % 3 == 2 { (a + b) / 2.0 } else { a - fa * width / (fb - fa) };
        let least = width.abs() * 1e-3;
        let guess = if round % 3 == 1 {
            // A little beyond the last guess, so that both ends come closer
            if (guess - a).abs() < (b - guess).abs() {
                guess + least * width.signum()
            } else {
                guess - least * width.signum()
            }
        } else {
            guess
        };
        let guess = if (guess - a) * (guess - b) < 0.0 { guess } else { (a + b) / 2.0 };
        let f = function(guess);
        if f == 0.0 {
            return guess;
        }
        if (f < 0.0) == (fa < 0.0) { (a, fa) = (guess, f) } else { (b, fb) = (guess, f) }
    }
    if fa.abs() < fb.abs() { a } else { b }
}
