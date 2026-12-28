// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The net that curves make of the plane: cut where they meet, without what encloses nothing, and walked around.

use crate::boxes::{Box2, Tree};
use crate::flat::{Flat, Moments};
use crate::groups::Groups;
use crate::meet::Meet;
use num::Vec2;
use std::f64::consts::TAU;

/// A piece between two places of the net.
#[derive(Clone, Copy)]
pub struct Piece<'a> {
    pub curve: u32,
    pub flat: Flat<'a>,
    /// The places at its start and its end.
    pub places: [u32; 2],
    pub sides: Sides,
}

/// The curves of closed loops tell their two sides apart: for each of two groups of loops, how many times more they go
/// around what lies to the left of a curve than around what lies to the right.
pub type Sides = [i32; 2];

/// One piece in one direction: twice the number of the piece, plus 1 against its parameter.
pub type Step = u32;

pub struct Net<'a> {
    pub pieces: Vec<Piece<'a>>,
    pub places: usize,
    /// The places of all pieces, also of those that enclose nothing, and whether others lay on them.
    pub all: Vec<([u32; 2], bool)>,
    /// All meetings, and the place of each.
    meetings: Vec<Meeting>,
    place: Vec<u32>,
}

/// A closed walk with the area to the left of it.
pub struct Ring {
    pub steps: Vec<Step>,
    /// Pieces that hang together have the same number here.
    pub part: u32,
    /// Negative when it runs around a part from outside.
    pub area: f64,
    pub length: f64,
}

#[derive(Clone, Copy)]
struct Meeting {
    curve: u32,
    t: f64,
    at: Vec2,
}

impl<'a> Net<'a> {
    /// Points up to `touch` apart count as one, and so do pieces that lie on each other. Of those the piece of the
    /// first curve stays, with the sides of all. `joints` are ends that are one point in any case: twice the number of
    /// the curve, plus 1 for its end.
    pub fn new(curves: &[Flat<'a>], sides: &[Sides], joints: &[[u32; 2]], touch: f64) -> Result<Net<'a>, &'static str> {
        let (meetings, place) = meetings(curves, joints, touch)?;
        let mut pieces = cut(curves, sides, &meetings, &place, touch);
        let is_double = drop_doubles(&mut pieces, touch);
        let all = pieces.iter().map(|piece| piece.places).zip(is_double).collect();
        let mut places = meetings.len();
        let bridges = bridges(places, &pieces);
        remove(&mut pieces, &bridges);

        // In parts that turn by at most a right angle. Along those the distance from the start only grows.
        let mut parts = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let (flat, count) = (piece.flat, piece.flat.turns());
            let at = |i: usize| flat.start + (flat.end - flat.start) * i as f64 / count as f64;
            let mut from = (flat.start, piece.places[0]);
            for i in 1..=count {
                let to = if i == count { (flat.end, piece.places[1]) } else { (at(i), (places + i - 1) as u32) };
                parts.push(Piece { flat: flat.part(from.0, to.0), places: [from.1, to.1], ..piece });
                from = to;
            }
            places += count - 1;
        }
        Ok(Net { pieces: parts, places, all, meetings, place })
    }

    /// The same places with only some of the pieces.
    pub fn with(&self, pieces: Vec<Piece<'a>>) -> Net<'a> {
        let all = pieces.iter().map(|piece| (piece.places, false)).collect();
        Net { pieces, places: self.places, all, meetings: self.meetings.clone(), place: self.place.clone() }
    }

    /// Where each curve begins, meets others and ends, one curve after the other: the curve, the place and the point.
    pub fn stops(&self) -> impl Iterator<Item = (u32, u32, Vec2)> + '_ {
        self.meetings.iter().zip(&self.place).map(|(meeting, &place)| (meeting.curve, place, meeting.at))
    }

    pub fn flat(&self, step: Step) -> Flat<'a> {
        let Flat { shape, start, end } = self.pieces[step as usize / 2].flat;
        if step.is_multiple_of(2) { Flat { shape, start, end } } else { Flat { shape, start: end, end: start } }
    }

    /// The curves that go through a place, with their parameters there. One can come more than once.
    pub fn through(&self, place: u32) -> impl Iterator<Item = (u32, f64)> + '_ {
        self.meetings.iter().zip(&self.place).filter(move |(_, at)| **at == place).map(|(m, _)| (m.curve, m.t))
    }

    pub fn start_of(&self, step: Step) -> u32 {
        self.pieces[step as usize / 2].places[step as usize % 2]
    }

    /// All rings: around each area, and around each part from outside. `None` when the pieces contradict each other,
    /// because some of them cross where nobody noticed it.
    pub fn rings(&self) -> Option<Vec<Ring>> {
        let steps = 2 * self.pieces.len() as Step;
        let mut leaving = vec![Vec::new(); self.places];
        let mut groups = Groups::new(self.places);
        for step in 0..steps {
            leaving[self.start_of(step) as usize].push(step);
            groups.join(self.start_of(step), self.start_of(step ^ 1));
        }
        // Arriving at a place, the next step is the one to the right of the way back.
        let mut next = vec![0; steps as usize];
        // Of each part: rings + pieces' ends - pieces - 2, which is 0 in a plane.
        let mut balance = vec![0i64; self.places];
        for (place, around) in leaving.iter_mut().enumerate().filter(|(_, around)| !around.is_empty()) {
            self.sort_around(around);
            for (i, &step) in around.iter().enumerate() {
                next[(around[(i + 1) % around.len()] ^ 1) as usize] = step;
            }
            let part = groups.of(place as u32) as usize;
            balance[part] += 1 - (around.iter().filter(|&step| step % 2 == 0).count() as i64);
            if part == place {
                balance[part] -= 2;
            }
        }
        let mut rings = Vec::new();
        let mut walked = vec![false; steps as usize];
        for first in 0..steps {
            let mut ring = Vec::new();
            let mut step = first;
            while !std::mem::replace(&mut walked[step as usize], true) {
                ring.push(step);
                step = next[step as usize];
            }
            if !ring.is_empty() {
                let part = groups.of(self.start_of(first));
                balance[part as usize] += 1;
                let area = self.moments(&ring, self.flat(first).ends()[0]).area;
                let length = ring.iter().map(|&step| self.flat(step).length()).sum();
                rings.push(Ring { steps: ring, part, area, length });
            }
        }
        balance.iter().all(|&count| count == 0).then_some(rings)
    }

    /// The area inside a closed walk, with places counted from `about`. Where a step does not begin exactly where the
    /// last one ends, a straight line closes the gap.
    pub fn moments(&self, steps: &[Step], about: Vec2) -> Moments {
        let mut sum = Moments::NOTHING;
        let mut last = self.flat(steps[steps.len() - 1]).ends()[1];
        for &step in steps {
            let flat = self.flat(step);
            let [start, end] = flat.ends();
            sum.add_triangle(last - about, start - about);
            flat.moments(about, &mut sum);
            last = end;
        }
        sum
    }

    /// Sorts the steps that leave one place counter-clockwise.
    fn sort_around(&self, steps: &mut [Step]) {
        if steps.len() < 3 {
            return;
        }
        // Half as far as a step goes, because at its end it may meet another one again.
        let reach: Vec<f64> = steps.iter().map(|&step| self.chord(step) / 2.0).collect();
        let least = reach.iter().copied().fold(f64::INFINITY, f64::min);
        let mut order: Vec<(f64, f64, Step)> =
            steps.iter().zip(reach).map(|(&step, reach)| (self.flat(step).heading(least), reach, step)).collect();
        for (heading, ..) in &mut order {
            *heading = heading.rem_euclid(TAU);
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        // Begin behind the widest gap, so that steps in nearly the same direction follow each other.
        let count = order.len();
        let gap = |i: usize| (order[i].0 - order[(i + count - 1) % count].0).rem_euclid(TAU);
        let widest = (0..count).fold(0, |best, i| if gap(i) > gap(best) { i } else { best });
        order.rotate_left(widest);
        // Those are told apart as far away as possible.
        for i in 1..count {
            for j in (1..=i).rev() {
                let ((one, one_reach, a), (other, other_reach, b)) = (order[j - 1], order[j]);
                if (other - one).rem_euclid(TAU) > 0.01 {
                    break;
                }
                // Not by their directions: they may begin beside each other in the same place.
                let is_in_order = if (one_reach, a / 2) < (other_reach, b / 2) {
                    self.flat(b).side(self.flat(a).away(one_reach)) <= 0.0
                } else {
                    self.flat(a).side(self.flat(b).away(other_reach)) >= 0.0
                };
                if is_in_order {
                    break;
                }
                order.swap(j - 1, j);
            }
        }
        for (step, sorted) in steps.iter_mut().zip(order) {
            *step = sorted.2;
        }
    }

    fn chord(&self, step: Step) -> f64 {
        let [a, b] = self.flat(step).ends();
        (b - a).length()
    }
}

/// Where the curves end and meet, sorted along each curve, and the place of each: the number of the first meeting there.
fn meetings(curves: &[Flat], joints: &[[u32; 2]], touch: f64) -> Result<(Vec<Meeting>, Vec<u32>), &'static str> {
    let mut found: Vec<Meeting> = Vec::new();
    // The meetings begin with the ends of all curves, in the order in which `joints` counts them.
    let mut pairs = joints.to_vec();
    for (i, curve) in curves.iter().enumerate() {
        for t in [curve.start, curve.end] {
            found.push(Meeting { curve: i as u32, t, at: curve.point(t) });
        }
    }
    let bounds: Vec<Box2> = curves.iter().map(Flat::bounds).collect();
    let tree = Tree::new(bounds.clone());
    let mut meet = Meet::new(curves, touch);
    let mut fine = Ok(());
    for (i, one) in curves.iter().enumerate() {
        tree.visit(&bounds[i].wider(touch), &mut |j| {
            if i < j {
                fine = meet.pair(i, j, &mut |t, u| {
                    pairs.push([found.len() as u32, found.len() as u32 + 1]);
                    found.push(Meeting { curve: i as u32, t, at: one.point(t) });
                    found.push(Meeting { curve: j as u32, t: u, at: curves[j].point(u) });
                });
            }
            fine.is_ok()
        });
    }
    fine?;
    // What meets on one curve also meets on every other curve that runs by there: where a curve ends beside another,
    // where many go through one point, and all along curves that lie on each other.
    let mut order = in_order(&found);
    for _ in 0..10 {
        let known = found.len();
        let kept = without_doubles(curves, &found, &order, touch, &mut pairs);
        for &i in &kept {
            let at = found[i as usize].at;
            tree.visit(&Box2::around(&[at]).wider(touch), &mut |j| {
                let u = curves[j].nearest(at);
                let foot = curves[j].point(u);
                if (foot - at).length() <= touch {
                    let next = kept.partition_point(|&k| {
                        let other = &found[k as usize];
                        (other.curve as usize, other.t) < (j, u)
                    });
                    let near = kept[next.saturating_sub(1)..].iter().take(2).map(|&k| &found[k as usize]);
                    if !{ near }.any(|other| other.curve as usize == j && (other.at - at).length() <= touch) {
                        pairs.push([i, found.len() as u32]);
                        found.push(Meeting { curve: j as u32, t: u, at: foot });
                    }
                }
                true
            });
        }
        if found.len() == known {
            break;
        }
        order = in_order(&found);
    }

    let mut groups = Groups::new(found.len());
    let kept = without_doubles(curves, &found, &order, touch, &mut pairs);
    let points = Tree::new(kept.iter().map(|&i| Box2::around(&[found[i as usize].at])).collect());
    for (k, &i) in kept.iter().enumerate() {
        let at = found[i as usize].at;
        points.visit(&Box2::around(&[at]).wider(touch), &mut |l| {
            if l < k && (found[kept[l] as usize].at - at).length() <= touch {
                groups.join(i, kept[l]);
            }
            true
        });
    }
    for [one, other] in pairs {
        groups.join(one, other);
    }
    let mut first = vec![u32::MAX; found.len()];
    for (k, &i) in order.iter().enumerate() {
        let first = &mut first[groups.of(i) as usize];
        *first = (*first).min(k as u32);
    }
    let place = order.iter().map(|&i| first[groups.of(i) as usize]).collect();
    Ok((order.iter().map(|&i| found[i as usize]).collect(), place))
}

/// The numbers of the meetings, sorted along each curve.
fn in_order(found: &[Meeting]) -> Vec<u32> {
    let mut order: Vec<u32> = (0..found.len() as u32).collect();
    order.sort_unstable_by(|&a, &b| {
        let (one, other) = (&found[a as usize], &found[b as usize]);
        one.curve.cmp(&other.curve).then(one.t.total_cmp(&other.t)).then(a.cmp(&b))
    });
    order
}

/// Where many curves go through one point, each meets all others there. One meeting of each curve is enough; the others
/// become pairs with it.
fn without_doubles(
    curves: &[Flat],
    found: &[Meeting],
    order: &[u32],
    touch: f64,
    pairs: &mut Vec<[u32; 2]>,
) -> Vec<u32> {
    let mut kept: Vec<u32> = Vec::new();
    for &i in order {
        let meeting = &found[i as usize];
        if let Some(&last) = kept.last() {
            let before = &found[last as usize];
            let way = curves[meeting.curve as usize].part(before.t, meeting.t);
            if before.curve == meeting.curve && way.length() <= touch / 1000.0 {
                pairs.push([last, i]);
                continue;
            }
        }
        kept.push(i);
    }
    kept
}

/// The pieces of the curves between the places.
fn cut<'a>(curves: &[Flat<'a>], sides: &[Sides], meetings: &[Meeting], place: &[u32], touch: f64) -> Vec<Piece<'a>> {
    let mut pieces = Vec::new();
    let mut last: Option<(f64, u32)> = None;
    let mut first = 0;
    while first < meetings.len() {
        // The meetings that follow each other in one place.
        let number = meetings[first].curve;
        let curve = &curves[number as usize];
        let mut end = first + 1;
        while end < meetings.len() && meetings[end].curve == number && place[end] == place[first] {
            // Unless the curve goes a long way in between and comes back.
            let way = curve.part(meetings[end - 1].t, meetings[end].t);
            if way.length() > 3.0 * (meetings[end].at - meetings[end - 1].at).length() + 10.0 * touch {
                break;
            }
            end += 1;
        }
        let (low, high) = (meetings[first].t, meetings[end - 1].t);
        let ends = end == meetings.len() || meetings[end].curve != number;
        let t = match last {
            None => curve.start,
            Some(_) if ends => curve.end,
            Some(_) => (low + high) / 2.0,
        };
        if let Some((from, at)) = last {
            let (flat, places) = (curve.part(from, t), [at, place[first]]);
            pieces.push(Piece { curve: number, flat, places, sides: sides[number as usize] });
        }
        last = if ends { None } else { Some((t, place[first])) };
        first = end;
    }
    pieces
}

/// Where pieces lie on each other, the one of the first curve stays, with the sides of all. Says for each that stays
/// whether others lay on it.
fn drop_doubles(pieces: &mut Vec<Piece>, touch: f64) -> Vec<bool> {
    let ends = |piece: &Piece| (piece.places[0].min(piece.places[1]), piece.places[0].max(piece.places[1]));
    let along = |one: &Flat, other: &Flat| {
        [0.25, 0.5, 0.75].iter().all(|part| {
            let p = one.point(one.start + (one.end - one.start) * part);
            other.distance(p) <= 2.0 * touch
        })
    };
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_unstable_by_key(|&i| (ends(&pieces[i]), i));
    let (mut double, mut covered) = (vec![false; pieces.len()], vec![false; pieces.len()]);
    for (k, &i) in order.iter().enumerate() {
        for &j in order[..k].iter().rev().take_while(|&&j| ends(&pieces[j]) == ends(&pieces[i])) {
            if !double[j] && along(&pieces[i].flat, &pieces[j].flat) && along(&pieces[j].flat, &pieces[i].flat) {
                (double[i], covered[j]) = (true, true);
                let [one, other] = [pieces[i].flat, pieces[j].flat];
                let [before, after] =
                    [0.25, 0.75].map(|part| other.nearest(one.point(one.start + (one.end - one.start) * part)));
                let way = if before < after { 1 } else { -1 };
                let sides = pieces[i].sides;
                pieces[j].sides.iter_mut().zip(sides).for_each(|(sum, side)| *sum += way * side);
                break;
            }
        }
    }
    remove(pieces, &double);
    covered.into_iter().zip(double).filter(|(_, is_out)| !is_out).map(|(is_covered, _)| is_covered).collect()
}

fn remove(pieces: &mut Vec<Piece>, is_out: &[bool]) {
    let mut place = 0;
    pieces.retain(|_| {
        place += 1;
        !is_out[place - 1]
    });
}

/// The pieces without which the net would fall apart. They have the same area on both sides: loose ends, and lines that
/// hold two parts together. (Tarjan: a depth first walk that remembers how far back each place can still get.)
fn bridges(places: usize, pieces: &[Piece]) -> Vec<bool> {
    let mut leaving: Vec<Vec<(u32, u32)>> = vec![Vec::new(); places];
    for (i, piece) in pieces.iter().enumerate() {
        let [a, b] = piece.places;
        leaving[a as usize].push((i as u32, b));
        leaving[b as usize].push((i as u32, a));
    }
    let mut bridge = vec![false; pieces.len()];
    // When each place was reached, 0 for never, and the earliest one that can be reached from it another way.
    let (mut reached, mut back, mut time) = (vec![0u32; places], vec![0u32; places], 0);
    let mut path: Vec<(u32, u32, usize)> = Vec::new();
    for root in 0..places as u32 {
        if reached[root as usize] > 0 {
            continue;
        }
        path.push((root, u32::MAX, 0));
        time += 1;
        (reached[root as usize], back[root as usize]) = (time, time);
        while let Some(&mut (place, by, ref mut tried)) = path.last_mut() {
            let here = place as usize;
            if let Some(&(piece, to)) = leaving[here].get(*tried) {
                *tried += 1;
                let there = to as usize;
                if piece == by {
                    continue;
                }
                if reached[there] > 0 {
                    back[here] = back[here].min(reached[there]);
                } else {
                    time += 1;
                    (reached[there], back[there]) = (time, time);
                    path.push((to, piece, 0));
                }
            } else {
                path.pop();
                if let Some(&(before, ..)) = path.last() {
                    let before = before as usize;
                    back[before] = back[before].min(back[here]);
                    bridge[by as usize] = back[here] > reached[before];
                }
            }
        }
    }
    bridge
}
