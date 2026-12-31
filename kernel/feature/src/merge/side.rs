// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders of a patch as rows of places with their derivatives, so that the patch ends exactly on them.

use geom::Segment;
use num::{Error, Result, Vec3};

/// Curves that turn by more than this where they meet, in radians, meet in a corner.
const CORNER: f64 = 1e-6;
/// How much steeper than on average a parameter may grow at an end: from 3 on it could run back in between.
const STEEP: f64 = 2.5;

/// A place of a border and how it moves with the parameter of the patch.
pub(super) type Mark = (Vec3, Vec3);

/// Curves that follow each other.
#[derive(Clone, Debug)]
pub(super) struct Chain {
    pub runs: Vec<Segment>,
    /// How long each one is.
    lengths: Vec<f64>,
    /// The last one ends where the first one begins.
    pub closed: bool,
}

impl Chain {
    pub fn new(runs: Vec<Segment>, closed: bool) -> Result<Chain> {
        let lengths: Vec<f64> = runs.iter().map(Segment::length).collect();
        if lengths.is_empty() || !lengths.iter().all(|length| *length > 1e-6 && length.is_finite()) {
            return Err(Error::refused("a border of the faces has an edge without a length"));
        }
        Ok(Chain { runs, lengths, closed })
    }

    pub fn length(&self) -> f64 {
        self.lengths.iter().sum()
    }

    /// Where the curves begin and end, as parts of the whole length, from 0 to 1.
    pub fn stops(&self) -> Vec<f64> {
        let whole = self.length();
        let mut sum = 0.0;
        let inner = self.lengths[..self.lengths.len() - 1].iter().map(|length| {
            sum += length;
            sum / whole
        });
        [0.0].into_iter().chain(inner).chain([1.0]).collect()
    }

    /// The directions in which it comes to a stop and leaves it, where there are both.
    pub fn ways(&self, stop: usize) -> Option<[Vec3; 2]> {
        let count = self.runs.len();
        let (before, after) = match stop {
            0 if self.closed => (count - 1, 0),
            stop if stop == count && self.closed => (count - 1, 0),
            stop if stop > 0 && stop < count => (stop - 1, stop),
            _ => return None,
        };
        let one = way(&self.runs[before], self.runs[before].end).unit()?;
        let two = way(&self.runs[after], self.runs[after].start).unit()?;
        Some([one, two])
    }

    fn is_corner(&self, stop: usize) -> bool {
        self.ways(stop).is_none_or(|[one, two]| one.cross(two).length() > CORNER || one.dot(two) < 0.0)
    }

    /// A place at a part of the whole length, about: within a curve its parameter counts, not its length.
    pub fn point(&self, share: f64) -> Vec3 {
        let (run, x) = self.find(share);
        let own = &self.runs[run];
        own.curve.point(own.start + (own.end - own.start) * x)
    }

    /// The curve at a part of the whole length, and which part of the curve lies before.
    fn find(&self, share: f64) -> (usize, f64) {
        let stops = self.stops();
        let run = stops.partition_point(|stop| *stop <= share).clamp(1, self.runs.len()) - 1;
        (run, ((share - stops[run]) / (stops[run + 1] - stops[run])).clamp(0.0, 1.0))
    }

    /// Places along the curves, no farther than `step` from each other.
    pub fn places(&self, step: f64) -> Vec<Vec3> {
        let of = |(run, length): (&Segment, &f64)| -> Vec<Vec3> {
            let count = (length / step).ceil().clamp(4.0, 2000.0) as usize;
            let share = |k: usize| run.start + (run.end - run.start) * k as f64 / count as f64;
            (0..count).map(|k| run.curve.point(share(k))).collect()
        };
        self.runs.iter().zip(&self.lengths).flat_map(of).collect()
    }

    /// The distance of a place from the curves.
    pub fn distance(&self, p: Vec3) -> f64 {
        self.runs.iter().map(|run| (run.curve.point(run.nearest(p)) - p).length()).fold(f64::INFINITY, f64::min)
    }

    pub fn reversed(&self) -> Chain {
        Chain {
            runs: self.runs.iter().rev().map(Segment::reversed).collect(),
            lengths: self.lengths.iter().rev().copied().collect(),
            closed: self.closed,
        }
    }

    /// The same closed chain, beginning at a part of its length; at a stop when one is as near as `snap`.
    pub fn begun(&self, share: f64, snap: f64) -> Result<Chain> {
        let share = share.rem_euclid(1.0);
        let near = |stop: &f64| (stop - share).abs();
        let stops = self.stops();
        let nearest = (0..stops.len()).min_by(|a, b| near(&stops[*a]).total_cmp(&near(&stops[*b]))).unwrap_or(0);
        let mut runs = self.runs.clone();
        if near(&stops[nearest]) <= snap {
            let count = runs.len();
            runs.rotate_left(nearest % count);
        } else {
            let (run, x) = self.find(share);
            let own = runs[run].clone();
            let middle = own.start + (own.end - own.start) * x;
            // A line and a circle go on beyond their ends: one that is a loop alone only begins elsewhere
            if runs.len() == 1 && own.curve.period().is_some() {
                runs = vec![Segment { curve: own.curve, start: middle, end: middle + own.end - own.start }];
            } else {
                runs[run] = Segment { start: middle, ..own.clone() };
                runs.rotate_left(run);
                runs.push(Segment { end: middle, ..own });
            }
        }
        Chain::new(runs, self.closed)
    }

    /// The pieces between some of its stops, in rising order. The last one goes on over the start.
    pub fn split(&self, stops: &[usize]) -> Result<Vec<Chain>> {
        let count = self.runs.len();
        let piece = |k: usize| {
            let from = stops[k];
            let to = if k + 1 < stops.len() { stops[k + 1] } else { stops[0] + count };
            Chain::new((from..to).map(|run| self.runs[run % count].clone()).collect(), false)
        };
        (0..stops.len()).map(piece).collect()
    }

    /// The same with a stop more in the middle of a part of the length.
    pub fn cut(&self, share: f64) -> Result<Chain> {
        let (run, x) = self.find(share);
        let mut runs = self.runs.clone();
        let own = runs[run].clone();
        let middle = own.start + (own.end - own.start) * x;
        runs[run] = Segment { end: middle, ..own.clone() };
        runs.insert(run + 1, Segment { start: middle, ..own });
        Chain::new(runs, self.closed)
    }

    /// How the parameters of the curves grow along the patch when their stops lie at `places` there.
    pub fn laid(&self, places: Vec<f64>) -> Laid<'_> {
        let count = self.runs.len();
        let mean = |run: usize| self.lengths[run] / (places[run + 1] - places[run]);
        // So fast a curve may be at its ends that it does not turn back
        let most = |run: usize, t: f64| {
            let own = &self.runs[run];
            STEEP * ((own.end - own.start) / (places[run + 1] - places[run])).abs() * way(own, t).length()
        };
        let speed = |stop: usize| {
            let around = self.closed && (stop == 0 || stop == count);
            let sides =
                if around { Some((count - 1, 0)) } else { (stop > 0 && stop < count).then(|| (stop - 1, stop)) };
            match sides {
                Some(_) if self.is_corner(stop) => 0.0,
                Some((a, b)) => {
                    let mean = 2.0 * mean(a) * mean(b) / (mean(a) + mean(b));
                    mean.min(most(a, self.runs[a].end)).min(most(b, self.runs[b].start))
                }
                None if stop == 0 => mean(0).min(most(0, self.runs[0].start)),
                None => mean(count - 1).min(most(count - 1, self.runs[count - 1].end)),
            }
        };
        Laid { speeds: (0..=count).map(speed).collect(), chain: self, places }
    }
}

/// How a curve moves at a parameter, in the direction in which it is walked.
fn way(run: &Segment, t: f64) -> Vec3 {
    let way = run.curve.derivatives(t)[1];
    if run.end < run.start { -way } else { way }
}

/// A chain with the places of its stops on the patch.
pub(super) struct Laid<'a> {
    chain: &'a Chain,
    pub places: Vec<f64>,
    speeds: Vec<f64>,
}

impl Laid<'_> {
    /// The border at a parameter of the patch. Beside a corner it slows down until it stands still there.
    pub fn mark(&self, at: f64) -> Mark {
        let run = self.places.partition_point(|place| *place <= at).clamp(1, self.chain.runs.len()) - 1;
        self.mark_of(run, at).0
    }

    /// The same as a place of one of the curves, and how much that bends there, as one over a radius.
    fn mark_of(&self, run: usize, at: f64) -> (Mark, f64) {
        let own = &self.chain.runs[run];
        let (from, to) = (self.places[run], self.places[run + 1]);
        let wide = to - from;
        let x = ((at - from) / wide).clamp(0.0, 1.0);
        let slope = |t: f64, speed: f64| {
            let long = own.curve.derivatives(t)[1].length();
            if long > 0.0 { (speed / long).copysign(own.end - own.start) } else { 0.0 }
        };
        let [a, b] = [slope(own.start, self.speeds[run]), slope(own.end, self.speeds[run + 1])];
        let whole = own.end - own.start;
        let shares = shares(x, wide);
        // The start is added last, so that no digits are lost at the ends
        let t = own.start + (a * shares[0][1] + whole * shares[0][2] + b * shares[0][3]);
        let grows = a * shares[1][1] + whole * shares[1][2] + b * shares[1][3];
        let [point, along, more] = own.curve.derivatives(t);
        let long = along.length();
        let bend = if long > 0.0 { along.cross(more).length() / long.powi(3) } else { 0.0 };
        ((point, along * grows), bend)
    }

    /// The border at rising parameters, among them all stops, as the ends of cubics. A cubic follows an arc over the
    /// angle a best when its speed at both ends is a little more than that on the arc, by the part a² / 48.
    pub fn marks(&self, nodes: &[f64]) -> Vec<Mark> {
        let last = nodes.len() - 1;
        let runs = self.chain.runs.len();
        // The angle over a cell that ends or begins at a node
        let turn = |run: usize, at: f64, cell: f64| {
            let ((_, way), bend) = self.mark_of(run, at);
            bend * way.length() * cell
        };
        let before = |i: usize| {
            let run = self.places.partition_point(|place| *place < nodes[i]).clamp(1, runs) - 1;
            turn(run, nodes[i], nodes[i] - nodes[i - 1])
        };
        let behind = |i: usize| {
            let run = self.places.partition_point(|place| *place <= nodes[i]).clamp(1, runs) - 1;
            turn(run, nodes[i], nodes[i + 1] - nodes[i])
        };
        let mark = |(i, &at): (usize, &f64)| {
            let angle = match i {
                // Of a closed border the start and the end are one place
                _ if self.chain.closed && (i == 0 || i == last) => before(last).max(behind(0)),
                0 => behind(0),
                _ if i == last => before(last),
                _ => before(i).max(behind(i)),
            };
            let (place, way) = self.mark(at);
            (place, way * (1.0 + angle * angle / 48.0))
        };
        nodes.iter().enumerate().map(mark).collect()
    }

    /// How far cubics through these marks lie beside the curves, at most, for the pieces from `first` to `last`.
    pub fn misses(&self, nodes: &[f64], marks: &[Mark], [first, last]: [usize; 2]) -> f64 {
        let mut most = 0.0f64;
        for k in first..last {
            let wide = nodes[k + 1] - nodes[k];
            let ends = [marks[k], marks[k + 1]];
            for x in [0.15, 0.3, 0.5, 0.7, 0.85] {
                let row = shares(x, wide)[0];
                let p = ends[0].0 * row[0] + ends[0].1 * row[1] + ends[1].0 * row[2] + ends[1].1 * row[3];
                // The nearest place of the curve lies a little beside the same parameter
                let mut at = nodes[k] + wide * x;
                let mut aside = f64::INFINITY;
                for _ in 0..3 {
                    let (exact, way) = self.mark(at);
                    let off = p - exact;
                    aside = off.length();
                    let speed = way.dot(way);
                    if speed > 0.0 {
                        at = (at + off.dot(way) / speed).clamp(nodes[k], nodes[k + 1].next_down());
                    }
                }
                most = most.max(aside);
            }
        }
        most
    }
}

/// The four cubics of a piece of the width `wide` at the part `x` of it: for the value and the slope at its start, then for
/// those at its end. After them their derivatives, up to the second.
pub(super) fn shares(x: f64, wide: f64) -> [[f64; 4]; 3] {
    let rest = 1.0 - x;
    [
        [rest * rest * (1.0 + 2.0 * x), wide * x * rest * rest, x * x * (3.0 - 2.0 * x), -wide * x * x * rest],
        [-6.0 * x * rest / wide, rest * (1.0 - 3.0 * x), 6.0 * x * rest / wide, x * (3.0 * x - 2.0)],
        [
            (12.0 * x - 6.0) / (wide * wide),
            (6.0 * x - 4.0) / wide,
            (6.0 - 12.0 * x) / (wide * wide),
            (6.0 * x - 2.0) / wide,
        ],
    ]
}

/// The stops of two sides that lie opposite each other, brought together: the places on the patch from 0 to 1, and which
/// of them belong to each side. Stops that lie nearly opposite get one place.
pub(super) fn common(one: &[f64], two: &[f64]) -> (Vec<f64>, [Vec<usize>; 2]) {
    let room = |all: &[f64], at: usize| (all[at] - all[at - 1]).min(all[at + 1] - all[at]);
    let (mut places, mut own) = (vec![0.0], [vec![0], vec![0]]);
    let (mut a, mut b) = (1, 1);
    while a + 1 < one.len() || b + 1 < two.len() {
        let number = places.len();
        let (has_one, has_two) = (a + 1 < one.len(), b + 1 < two.len());
        if has_one && has_two && (one[a] - two[b]).abs() <= 0.25 * room(one, a).min(room(two, b)) {
            places.push((one[a] + two[b]) * 0.5);
            own[0].push(number);
            own[1].push(number);
            (a, b) = (a + 1, b + 1);
        } else if has_one && (!has_two || one[a] < two[b]) {
            places.push(one[a]);
            own[0].push(number);
            a += 1;
        } else {
            places.push(two[b]);
            own[1].push(number);
            b += 1;
        }
    }
    let last = places.len();
    places.push(1.0);
    own.iter_mut().for_each(|own| own.push(last));
    (places, own)
}
