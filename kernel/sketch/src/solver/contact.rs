// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places on curves that a constraint looks for: where a point lies, where two curves touch, where a distance is
//! shortest. Each has a parameter that the solver moves like any other number. Here it gets its first value, and here the
//! end of an open curve stops it.

use num::Vec2;
use std::f64::consts::TAU;

use super::equations::{Leg, Radius, Reader, Slot};
use super::sketch::CurveId;
use super::system::{Reason, System, broken};
use super::track::{At, BEYOND, Derived, Track, View, WIDE, What};

/// What a place or a pair of places is there for.
#[derive(Clone, Copy, Debug)]
pub enum Goal {
    /// The other thing, a point, lies there.
    On,
    /// The curve runs along the other thing there: they touch.
    Along,
    /// It crosses the other thing at a right angle.
    Across,
    /// The way from the other thing is as short as possible, or as long as possible when it is `far`.
    Foot { far: bool },
}

/// What the curve has to do with.
#[derive(Clone, Copy, Debug)]
pub enum Other {
    Point(Slot),
    Line(Leg),
    Round(Slot, Radius),
    /// Another curve, whose place is the second of the two.
    Curve,
}

/// The same as numbers.
#[derive(Clone, Copy)]
enum Place {
    Point(Vec2),
    /// A point and the direction.
    Line(Vec2, Vec2),
    Round(Vec2, f64),
    Curve,
}

/// One or two places with a common goal.
#[derive(Debug)]
pub struct Contact {
    /// The slot of each parameter and the curve that it runs on.
    seats: Vec<(Slot, usize)>,
    goal: Goal,
    other: Other,
    /// Where the parameters may start, the best first.
    pub starts: Vec<Vec<f64>>,
}

impl Contact {
    /// The slots of its parameters.
    pub fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        self.seats.iter().map(|seat| seat.0)
    }

    /// Whether it looks for a shortest or a longest way.
    pub fn is_foot(&self) -> bool {
        matches!(self.goal, Goal::Foot { .. })
    }
}

/// The place, the first and the second derivative.
type Spot = [Vec2; 4];

/// How many starts are kept.
const STARTS: usize = 4;

/// The part of `a` along the direction of `b`.
fn along(a: Vec2, b: Vec2) -> f64 {
    a.dot(b) / b.length()
}

fn sine(a: Vec2, b: Vec2) -> f64 {
    a.cross(b) / (a.length() * b.length())
}

fn cosine(a: Vec2, b: Vec2) -> f64 {
    a.dot(b) / (a.length() * b.length())
}

impl Other {
    fn place(self, view: &View) -> Place {
        let mut reader = Reader::new(view);
        let mut at = |slot: Slot| {
            let pair = reader.point(slot);
            Vec2::new(pair.x.value, pair.y.value)
        };
        match self {
            Other::Point(point) => Place::Point(at(point)),
            Other::Line((start, end)) => Place::Line(at(start), at(end) - at(start)),
            Other::Round(centre, radius) => {
                let centre = at(centre);
                Place::Round(centre, reader.term(radius.term()).value)
            }
            Other::Curve => Place::Curve,
        }
    }
}

/// What has to be zero, for the last steps of the search. `size` turns an angle into a length.
fn aim(goal: Goal, other: Place, spots: &[Spot], size: f64) -> [f64; 3] {
    let [place, way, ..] = spots[0];
    if let Goal::On | Goal::Foot { .. } = goal {
        return match other {
            Place::Point(point) | Place::Round(point, _) => [along(place - point, way), 0.0, 0.0],
            Place::Line(_, line) => [size * sine(way, line), 0.0, 0.0],
            Place::Curve => {
                let apart = spots[1][0] - place;
                [along(apart, way), along(apart, spots[1][1]), 0.0]
            }
        };
    }
    let turn = |across: bool, other: Vec2| size * if across { cosine(way, other) } else { sine(way, other) };
    let across = matches!(goal, Goal::Across);
    match other {
        Place::Point(point) => [(place - point).length(), 0.0, 0.0],
        Place::Line(at, line) => [line.cross(place - at) / line.length(), turn(across, line), 0.0],
        Place::Round(centre, radius) => {
            let out = place - centre;
            // The circle runs across its radius.
            [out.length() - radius, turn(!across, out), 0.0]
        }
        Place::Curve => {
            let apart = place - spots[1][0];
            [apart.x, apart.y, turn(across, spots[1][1])]
        }
    }
}

/// How well places fit, the smaller the better.
fn score(goal: Goal, other: Place, spots: &[Spot], size: f64) -> f64 {
    let place = spots[0][0];
    let distance = match other {
        _ if matches!(goal, Goal::Along | Goal::Across) => length(aim(goal, other, spots, size)),
        Place::Point(point) => (place - point).length(),
        Place::Line(at, line) => (line.cross(place - at) / line.length()).abs(),
        Place::Round(centre, radius) => ((place - centre).length() - radius).abs(),
        Place::Curve => (place - spots[1][0]).length(),
    };
    if let Goal::Foot { far: true } = goal { -distance } else { distance }
}

fn length(values: [f64; 3]) -> f64 {
    Vec2::new(Vec2::new(values[0], values[1]).length(), values[2]).length()
}

/// A search for the parameters of one contact in the sketch as it is.
struct Search<'a> {
    view: View<'a>,
    tracks: Vec<usize>,
    domains: Vec<(f64, f64, bool)>,
    goal: Goal,
    other: Place,
    /// The size of the smaller curve, which turns an angle into a length.
    size: f64,
}

impl Search<'_> {
    fn spots(&self, at: &[f64]) -> Vec<Spot> {
        let inside = |t: f64, (from, to, closed): (f64, f64, bool)| {
            if closed { from + (t - from).rem_euclid(to - from) } else { t }
        };
        (0..at.len()).map(|i| self.view.spot(self.tracks[i], inside(at[i], self.domains[i]))).collect()
    }

    fn score(&self, at: &[f64]) -> f64 {
        score(self.goal, self.other, &self.spots(at), self.size)
    }

    fn aim(&self, at: &[f64]) -> [f64; 3] {
        aim(self.goal, self.other, &self.spots(at), self.size)
    }

    fn clamped(&self, at: &[f64]) -> Vec<f64> {
        let clamp = |(&t, &(from, to, closed)): (&f64, &(f64, f64, bool))| if closed { t } else { t.clamp(from, to) };
        at.iter().zip(&self.domains).map(clamp).collect()
    }

    /// Newton's way to the place where the aim is met, or met best. Only seats that are `open` move.
    fn polished(&self, at: Vec<f64>, open: &[bool]) -> Vec<f64> {
        let mut at = at;
        let mut aim = self.aim(&at);
        for _ in 0..60 {
            let slope = |i: usize| {
                let step = 1e-6 * (self.domains[i].1 - self.domains[i].0);
                let moved = |by: f64| {
                    let mut moved = at.clone();
                    moved[i] += by;
                    self.aim(&moved)
                };
                let (up, down) = (moved(step), moved(-step));
                std::array::from_fn(|k| (up[k] - down[k]) / (2.0 * step))
            };
            let columns: Vec<[f64; 3]> = (0..at.len()).map(|i| if open[i] { slope(i) } else { [0.0; 3] }).collect();
            let dot = |a: &[f64; 3], b: &[f64; 3]| -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
            let step = if at.len() == 1 {
                vec![-dot(&columns[0], &aim) / dot(&columns[0], &columns[0]).max(1e-300)]
            } else {
                let [a, b] = [&columns[0], &columns[1]];
                let (aa, bb, ab) = (dot(a, a), dot(b, b), dot(a, b));
                // A little weight on short steps, for curves that run side by side.
                let (aa, bb) = (aa * (1.0 + 1e-12) + 1e-300, bb * (1.0 + 1e-12) + 1e-300);
                let (right, left) = (-dot(a, &aim), -dot(b, &aim));
                let det = aa * bb - ab * ab;
                if det > 0.0 {
                    vec![(right * bb - left * ab) / det, (left * aa - right * ab) / det]
                } else {
                    vec![0.0; 2]
                }
            };
            let mut part = 1.0;
            let better = loop {
                let next: Vec<f64> = at.iter().zip(&step).map(|(t, step)| t + part * step).collect();
                let next = self.clamped(&next);
                let rest = self.aim(&next);
                if length(rest) < length(aim) {
                    break Some((next, rest));
                }
                part *= 0.5;
                if part < 1e-4 {
                    break None;
                }
            };
            let Some(better) = better else { break };
            (at, aim) = better;
        }
        at
    }

    fn samples(&self, seat: usize, each: usize, most: usize, pieces: usize) -> Vec<f64> {
        let (from, to, closed) = self.domains[seat];
        let count = (each * pieces).clamp(48, most);
        let last = if closed { count } else { count - 1 } as f64;
        (0..count).map(|i| from + (to - from) * i as f64 / last).collect()
    }

    /// Whether the curve ends here, and going back into it makes the score no better.
    fn stops(&self, at: &[f64], seat: usize) -> bool {
        let (from, to, closed) = self.domains[seat];
        let inwards = if at[seat] <= from { 1.0 } else { -1.0 };
        let mut inside = at.to_vec();
        inside[seat] += inwards * 1e-6 * (to - from);
        !closed && (at[seat] <= from || at[seat] >= to) && self.score(&inside) >= self.score(at)
    }

    /// All places that may be meant, the best first.
    fn starts(&self, pieces: &[usize]) -> Vec<Vec<f64>> {
        let mut found: Vec<Vec<f64>> = Vec::new();
        let foot = matches!(self.goal, Goal::Foot { .. });
        let value = |spots: &[Spot]| {
            if foot {
                length(aim(self.goal, self.other, spots, self.size))
            } else {
                score(self.goal, self.other, spots, self.size)
            }
        };
        if self.tracks.len() == 1 {
            let places = self.samples(0, 12, 1200, pieces[0]);
            let values: Vec<f64> = places.iter().map(|&t| value(&self.spots(&[t]))).collect();
            let (count, closed) = (places.len(), self.domains[0].2);
            for i in 0..count {
                let before = if i > 0 {
                    values[i - 1]
                } else if closed {
                    values[count - 1]
                } else {
                    f64::INFINITY
                };
                let after = if i + 1 < count {
                    values[i + 1]
                } else if closed {
                    values[0]
                } else {
                    f64::INFINITY
                };
                if values[i] <= before && values[i] <= after {
                    found.push(self.polished(vec![places[i]], &[true]));
                }
            }
        } else {
            let places = [self.samples(0, 6, 160, pieces[0]), self.samples(1, 6, 160, pieces[1])];
            let spots: Vec<Vec<Spot>> =
                (0..2).map(|i| places[i].iter().map(|&t| self.view.spot(self.tracks[i], t)).collect()).collect();
            let values: Vec<Vec<f64>> =
                spots[0].iter().map(|a| spots[1].iter().map(|b| value(&[*a, *b])).collect()).collect();
            let near = |i: usize, seat: usize| -> Vec<usize> {
                let (count, closed) = (places[seat].len(), self.domains[seat].2);
                let before = if i > 0 { Some(i - 1) } else { closed.then_some(count - 1) };
                let after = if i + 1 < count { Some(i + 1) } else { closed.then_some(0) };
                [Some(i), before, after].into_iter().flatten().collect()
            };
            for i in 0..places[0].len() {
                for j in 0..places[1].len() {
                    let own = values[i][j];
                    if own.is_finite() && near(i, 0).iter().all(|&a| near(j, 1).iter().all(|&b| own <= values[a][b])) {
                        found.push(vec![places[0][i], places[1][j]]);
                    }
                }
            }
            found.sort_by(|a, b| self.score(a).total_cmp(&self.score(b)));
            found.truncate(24);
            found = found.into_iter().map(|at| self.polished(at, &[true, true])).collect();
            if foot {
                self.ends_of_two(&places, &mut found);
            }
        }
        if matches!(self.goal, Goal::On | Goal::Foot { .. }) && self.tracks.len() == 1 && !self.domains[0].2 {
            found.extend([vec![self.domains[0].0], vec![self.domains[0].1]]);
        }
        if foot {
            // Only what is really shortest, or stopped by an end, counts.
            found.retain(|at| {
                let aim = self.aim(at);
                (0..at.len()).all(|i| aim[i].abs() <= 1e-7 * self.size.max(1.0) || self.stops(at, i))
            });
        }
        found.retain(|at| self.score(at).is_finite());
        found.sort_by(|a, b| self.score(a).total_cmp(&self.score(b)));
        let apart = |a: &[f64], b: &[f64]| {
            a.iter().zip(b).zip(&self.domains).any(|((a, b), (from, to, closed))| {
                let gap = (a - b).abs() / (to - from);
                (if *closed { (gap - gap.round()).abs() } else { gap }) > 1e-6
            })
        };
        let mut starts: Vec<Vec<f64>> = Vec::new();
        for at in found {
            if starts.len() < STARTS && starts.iter().all(|start| apart(start, &at)) {
                starts.push(at);
            }
        }
        starts
    }

    /// Shortest ways between two curves of which at least one stops at its end.
    fn ends_of_two(&self, places: &[Vec<f64>; 2], found: &mut Vec<Vec<f64>>) {
        for held in 0..2 {
            let (from, to, closed) = self.domains[held];
            for end in if closed { Vec::new() } else { vec![from, to] } {
                let pair = |t: f64| if held == 0 { vec![end, t] } else { vec![t, end] };
                let scores: Vec<f64> = places[1 - held].iter().map(|&t| self.score(&pair(t))).collect();
                let best = (0..scores.len()).min_by(|&a, &b| scores[a].total_cmp(&scores[b]));
                if let Some(best) = best {
                    let start = pair(places[1 - held][best]);
                    // The held seat misses its aim, so the other one is polished as if from a point.
                    let point = self.spots(&start)[held][0];
                    let alone = Search {
                        view: self.view.again(),
                        tracks: vec![self.tracks[1 - held]],
                        domains: vec![self.domains[1 - held]],
                        goal: Goal::On,
                        other: Place::Point(point),
                        size: self.size,
                    };
                    found.push(pair(alone.polished(vec![places[1 - held][best]], &[true])[0]));
                    found.push(start);
                }
            }
        }
    }
}

impl System<'_> {
    /// Names numbers that are worked out from a curve, by the first of them.
    pub fn derive(&mut self, curve: CurveId, what: What) -> Result<Slot, Reason> {
        let track = self.track(curve)?;
        self.known.derived.push(Derived { track, what });
        Ok(BEYOND + WIDE * (self.known.derived.len() - 1))
    }

    /// Looks for a place on each of these curves, one or two, and gives their numbers as in `What::Spot`, together with
    /// the slots of their parameters.
    pub fn contact(&mut self, curves: &[CurveId], goal: Goal, other: Other) -> Result<Vec<(Slot, Slot)>, Reason> {
        let mut spots = Vec::new();
        let mut seats = Vec::new();
        for &curve in curves {
            let track = self.track(curve)?;
            let parameter = self.start.len();
            self.number(0.0, true, 1.0, true);
            spots.push((self.derive(curve, What::Spot(At::Own(parameter)))?, parameter));
            seats.push((parameter, track));
        }
        self.contacts.push(Contact { seats, goal, other, starts: Vec::new() });
        self.place(self.contacts.len() - 1)?;
        Ok(spots)
    }

    fn search<'a>(&'a self, contact: usize, numbers: &'a [f64]) -> (Search<'a>, Vec<usize>) {
        let Contact { seats, goal, other, .. } = &self.contacts[contact];
        let tracks: Vec<usize> = seats.iter().map(|seat| seat.1).collect();
        let domains = tracks.iter().map(|&t| self.known.tracks[t].domain(&self.known).unwrap_or((0.0, 1.0, false)));
        let view = View::of(&self.known, numbers);
        let mut search =
            Search { other: other.place(&view), view, domains: domains.collect(), tracks, goal: *goal, size: 0.0 };
        search.size = search.tracks.iter().map(|&track| search.view.size(track)).fold(f64::INFINITY, f64::min);
        let pieces = search.tracks.iter().map(|&t| self.known.tracks[t].pieces(&self.known)).collect();
        (search, pieces)
    }

    /// Looks for the starts of a contact in the sketch as it is now, and takes the best.
    pub fn place(&mut self, contact: usize) -> Result<(), Reason> {
        let starts = {
            let (search, pieces) = self.search(contact, &self.start);
            search.starts(&pieces)
        };
        if starts.is_empty() {
            return Err(
                "it finds no place on the curve; a curve through points needs points apart from each other".into()
            );
        }
        self.contacts[contact].starts = starts;
        self.begin(contact, 0);
        Ok(())
    }

    /// Lets a contact begin at one of its starts, or at the last one when there are fewer.
    pub fn begin(&mut self, contact: usize, rank: usize) {
        let Contact { seats, goal, starts, .. } = &self.contacts[contact];
        let at = &starts[rank.min(starts.len() - 1)];
        let mut news = Vec::new();
        let view = View::of(&self.known, &self.start);
        for (&(slot, track), &t) in seats.iter().zip(at) {
            let speed = view.spot(track, t)[1].length();
            let held = matches!(goal, Goal::Foot { .. })
                && matches!(self.known.tracks[track].domain(&self.known), Some((a, b, false)) if t <= a || t >= b);
            news.push((slot, t, if speed > 1e-9 { 1.0 / speed } else { 1.0 }, held));
        }
        for (slot, t, weight, held) in news {
            (self.start[slot], self.weights[slot], self.free[slot]) = (t, weight, !held);
        }
    }

    /// Stops parameters that ran off the end of an open curve, and lets go a shortest way that no longer ends there.
    /// Whether anything changed: then the part has to be solved again.
    pub fn stop_at_ends(&mut self, contacts: &[usize], numbers: &[f64]) -> bool {
        let mut changes = Vec::new();
        let view = View::of(&self.known, numbers);
        for contact in contacts.iter().map(|&contact| &self.contacts[contact]) {
            for (seat, &(slot, track)) in contact.seats.iter().enumerate() {
                let Some((from, to, false)) = self.known.tracks[track].domain(&self.known) else { continue };
                let t = numbers[slot];
                if self.free[slot] {
                    let slack = 1e-12 * (to - from);
                    if t < from - slack || t > to + slack {
                        changes.push((slot, t.clamp(from, to), false));
                    }
                } else if matches!(contact.goal, Goal::Foot { .. }) {
                    let inwards = if t <= from { 1e-6 } else { -1e-6 } * (to - from);
                    let distance = |by: f64| {
                        let at = |(other, &(s, t)): (usize, &(Slot, usize))| {
                            view.spot(t, numbers[s] + if other == seat { by } else { 0.0 })
                        };
                        let spots: Vec<Spot> = contact.seats.iter().enumerate().map(at).collect();
                        score(contact.goal, contact.other.place(&view), &spots, 1.0)
                    };
                    if distance(inwards) < distance(0.0) {
                        changes.push((slot, t, true));
                    }
                }
            }
        }
        for &(slot, t, free) in &changes {
            (self.start[slot], self.free[slot]) = (t, free);
        }
        !changes.is_empty()
    }

    /// The contacts with a parameter among these numbers.
    pub fn contacts_of(&self, slots: &[Slot]) -> Vec<usize> {
        let own = |&i: &usize| self.contacts[i].slots().any(|slot| slots.contains(&slot));
        (0..self.contacts.len()).filter(own).collect()
    }

    /// Whether every shortest way that was looked for among these contacts is shorter than its neighbours, and every
    /// longest one longer. The equations alone hold at each of them.
    pub fn has_feet(&self, contacts: &[usize], numbers: &[f64]) -> bool {
        let view = View::of(&self.known, numbers);
        contacts.iter().map(|&contact| &self.contacts[contact]).all(|contact| {
            if !contact.is_foot() {
                return true;
            }
            let other = contact.other.place(&view);
            let score = |ways: [f64; 2]| {
                let at = |((slot, track), way): (&(Slot, usize), f64)| {
                    let (from, to, closed) = self.known.tracks[*track].domain(&self.known).unwrap_or((0.0, 1.0, false));
                    let t = numbers[*slot] + 1e-4 * way * (to - from);
                    view.spot(*track, if closed { from + (t - from).rem_euclid(to - from) } else { t.clamp(from, to) })
                };
                score(contact.goal, other, &contact.seats.iter().zip(ways).map(at).collect::<Vec<Spot>>(), 1.0)
            };
            let own = score([0.0, 0.0]);
            let around =
                [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)];
            let ways = &around[..if contact.seats.len() == 1 { 2 } else { 8 }];
            ways.iter().all(|&(a, b)| score([a, b]) >= own - 1e-9)
        })
    }

    /// Looks again for the shortest and longest ways in a solved sketch. Where there is a better one than was found, the
    /// contact begins there next time. Whether there was one.
    pub fn better_feet(&mut self, contacts: &[usize], numbers: &[f64]) -> bool {
        let mut better = Vec::new();
        for &id in contacts {
            let Contact { seats, goal, .. } = &self.contacts[id];
            if !matches!(goal, Goal::Foot { .. }) {
                continue;
            }
            let own: Vec<f64> = seats.iter().map(|&(slot, _)| numbers[slot]).collect();
            let (search, pieces) = self.search(id, numbers);
            if let Some(best) = search.starts(&pieces).first()
                && search.score(best) < search.score(&own) - 1e-9
            {
                better.push((id, best.clone()));
            }
        }
        for (id, best) in &better {
            self.contacts[*id].starts[0] = best.clone();
            self.begin(*id, 0);
        }
        !better.is_empty()
    }

    /// How far a number may go in one step: a fifth of the way along the curve whose parameter it is.
    pub fn stride(&self, slot: Slot) -> f64 {
        let mut seats = self.contacts.iter().flat_map(|contact| &contact.seats);
        let domain = seats.find(|seat| seat.0 == slot).and_then(|seat| self.known.tracks[seat.1].domain(&self.known));
        domain.map_or(f64::INFINITY, |(from, to, _)| 0.2 * (to - from))
    }

    /// Whether this is a parameter of an open curve beyond its end.
    pub fn is_outside(&self, slot: Slot, t: f64) -> bool {
        let seats = self.contacts.iter().flat_map(|contact| &contact.seats);
        seats.filter(|seat| seat.0 == slot).any(|&(_, track)| {
            matches!(self.known.tracks[track].domain(&self.known), Some((from, to, false)) if (t - t.clamp(from, to)).abs() > 1e-12 * (to - from))
        })
    }

    /// Lets every parameter move again that is only stopped, not held by a shortest way: the point may go back.
    pub fn let_go(&mut self) {
        for contact in &self.contacts {
            if !contact.is_foot() {
                for &(slot, _) in &contact.seats {
                    self.free[slot] = true;
                }
            }
        }
    }

    /// The place of a curve among those that are followed by a parameter.
    pub fn track(&mut self, curve: CurveId) -> Result<usize, Reason> {
        match self.tracked.get(curve) {
            Some(Some(track)) => return Ok(*track),
            Some(None) => {}
            None => return broken("it refers to a curve that does not exist"),
        }
        let track: Track = self.follow(curve)?;
        self.known.tracks.push(track);
        self.tracked[curve] = Some(self.known.tracks.len() - 1);
        Ok(self.known.tracks.len() - 1)
    }
}

impl System<'_> {
    /// The size of a curve as it is.
    pub fn size_of(&self, track: usize) -> f64 {
        View::of(&self.known, &self.start).size(track)
    }

    /// Lets the last contact begin inside a piece of a curve: where it was found, or in the middle of the piece.
    pub fn begin_inside(&mut self, from: At, to: At) -> Result<(), Reason> {
        let Some(contact) = self.contacts.len().checked_sub(1) else { return Ok(()) };
        let (_, track) = self.contacts[contact].seats[0];
        let (from, to) = View::of(&self.known, &self.start).limits(track, from, to);
        let turn = |t: f64| {
            if matches!(self.known.tracks[track], Track::Oval(_)) { (t - from).rem_euclid(TAU) } else { t - from }
        };
        let inside = |start: &Vec<f64>| {
            let t = turn(start[0]);
            (t > 1e-6 * (to - from) && t < (1.0 - 1e-6) * (to - from)).then(|| vec![from + t])
        };
        let mut starts: Vec<Vec<f64>> = self.contacts[contact].starts.iter().filter_map(inside).collect();
        starts.push(vec![0.5 * (from + to)]);
        self.contacts[contact].starts = starts;
        self.begin(contact, 0);
        Ok(())
    }
}
