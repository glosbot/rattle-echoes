// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which carrier holds a plane, and the normals at which two or three of them hold it at once.

use super::carrier::{Carrier, Limit, Round, Shape};
use super::points::{Corners, corners};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// Carriers that miss a plane by less than this, in millimetres, touch it. A tenth of what counts as one point elsewhere.
pub(super) const TIE: f64 = 1e-7;
/// Places this close together, in millimetres, are one.
pub(super) const PLACE: f64 = 1e-6;
/// Where two carriers are equally far out to so many millimetres, the one of higher rank holds the plane.
const EQUAL: f64 = 1e-11;

/// The carriers of one hull, around the origin.
pub(super) struct Envelope {
    pub carriers: Vec<Carrier>,
    /// The numbers of those that count: the others lie inside of them.
    pub live: Vec<usize>,
}

impl Envelope {
    /// The carrier that holds the plane with this normal, and how far out it is.
    pub fn winner(&self, n: Vec3) -> Result<(usize, f64)> {
        let mut best: Option<(usize, f64)> = None;
        for &i in &self.live {
            let carrier = &self.carriers[i];
            let reach = carrier.reach(n);
            let better = best.is_none_or(|(old, most)| {
                reach > most + EQUAL || reach > most - EQUAL && carrier.rank() > self.carriers[old].rank()
            });
            if better && carrier.holds(n) {
                best = Some((i, reach));
            }
        }
        best.ok_or_else(|| Error::broken("a hull: nothing holds one of its planes"))
    }

    /// How much farther out than carrier `k` the first of a pair is. Without a place on the part of `k` that counts it is
    /// infinitely much.
    pub fn slack(&self, n: Vec3, a: usize, k: usize) -> f64 {
        if self.carriers[k].holds(n) { self.carriers[a].reach(n) - self.carriers[k].reach(n) } else { f64::INFINITY }
    }

    /// From one place to the other where a pair touches.
    pub fn across(&self, n: Vec3, [a, b]: [usize; 2]) -> Vec3 {
        self.carriers[b].place(n) - self.carriers[a].place(n)
    }

    /// How far the place on a circle of a pair turns at most between two normals, in radians.
    pub fn turn(&self, pair: [usize; 2], from: Vec3, to: Vec3) -> f64 {
        let rounds = pair.into_iter().filter_map(|i| self.carriers[i].round());
        rounds.map(|round| between(round.angle(from), round.angle(to)).abs()).fold(0.0, f64::max)
    }

    /// Whether a circle of a pair lies flat on the plane, so that it touches no single place.
    pub fn is_on_axis(&self, pair: [usize; 2], n: Vec3) -> bool {
        pair.into_iter().filter_map(|i| self.carriers[i].round()).any(|round| round.is_flat_on(n))
    }

    /// The nearest normal at which both carriers touch the same plane. Newton's method: how far a carrier reaches changes
    /// with the normal as fast as its place lies from the origin.
    pub fn level(&self, start: Vec3, [a, b]: [usize; 2]) -> Option<Vec3> {
        let mut n = start;
        let mut last = f64::INFINITY;
        for _ in 0..50 {
            let gap = self.carriers[a].reach(n) - self.carriers[b].reach(n);
            let way = self.across(n, [a, b]);
            let way = way - n * way.dot(n);
            let size = way.dot(way);
            if size == 0.0 {
                return (gap.abs() < 1e-12).then_some(n);
            }
            let step = way * (gap / size);
            let length = step.length();
            if length < 1e-16 || length >= last && length < 1e-12 {
                return Some(n);
            }
            last = length;
            // Never a leap to the other side of the ball of normals
            n = (n + step * (0.5 / length).min(1.0)).unit()?;
        }
        (last < 1e-12).then_some(n)
    }

    /// The normal near `start` at which a pair touches the same plane as a third carrier, or comes to a limit.
    pub fn stop(&self, start: Vec3, pair: [usize; 2], stop: Stop) -> Option<Vec3> {
        let [a, b] = pair;
        let mut n = start;
        let mut last = f64::INFINITY;
        for _ in 0..60 {
            let own = self.carriers[a].place(n);
            let one = self.carriers[a].reach(n) - self.carriers[b].reach(n);
            let first = own - self.carriers[b].place(n);
            let (two, second) = match stop {
                Stop::Other(k) => {
                    (self.carriers[a].reach(n) - self.carriers[k].reach(n), own - self.carriers[k].place(n))
                }
                Stop::Limit(limit) => (limit.way.dot(n) + limit.rest, limit.way),
            };
            // The step s in the plane across n with first · s = -one and second · s = -two
            let [first, second] = [first, second].map(|way| way - n * way.dot(n));
            let normal = first.cross(second);
            let size = normal.dot(normal);
            if !(size > 1e-30 * first.dot(first) * second.dot(second)) {
                return None;
            }
            let step = second.cross(normal) * (-one / size) + normal.cross(first) * (-two / size);
            let length = step.length();
            if length < 1e-16 || length >= last && length < 1e-11 {
                return Some(n);
            }
            last = length;
            n = (n + step * (0.2 / length).min(1.0)).unit()?;
        }
        (last < 1e-11).then_some(n)
    }

    /// All carriers that touch the plane which the first one of a pair holds.
    pub fn ties(&self, n: Vec3, reach: f64) -> Vec<usize> {
        let touches = |&&i: &&usize| self.carriers[i].holds(n) && reach - self.carriers[i].reach(n) <= TIE;
        self.live.iter().filter(touches).copied().collect()
    }

    /// Finds out which carriers count: a point or a circle that lies on or inside of a whole ball, tube or circle does not,
    /// and of two equal ones only the first does. Those left out would touch every plane that the others touch.
    ///
    /// Of the points only corners of the hull of all points count, and the ends of pieces of circles.
    pub fn choose(&mut self) -> Result<()> {
        let count = self.carriers.len();
        let mut gone = vec![false; count];
        for (i, one) in self.carriers.iter().enumerate() {
            gone[i] = (0..count).any(|j| {
                let other = &self.carriers[j];
                i != j && !gone[j] && !other.limited && other.rank() > 0 && covers(other, one)
                    // Of two that cover each other the first stays
                    && !(i < j && !one.limited && covers(one, other))
            });
        }
        // Points are many, so equal ones are found in order
        let mut order: Vec<(usize, Vec3)> = (0..count)
            .filter(|&i| !gone[i])
            .filter_map(|i| if let Shape::Point(p) = self.carriers[i].shape { Some((i, p)) } else { None })
            .collect();
        order.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.0.cmp(&b.0)));
        for (k, (i, p)) in order.iter().enumerate() {
            for (j, q) in order[k + 1..].iter().take_while(|(_, q)| q.x - p.x < PLACE) {
                gone[*j] |= !gone[*i] && (*p - *q).length() < PLACE;
            }
        }
        let points: Vec<Vec3> = order.iter().filter(|(i, _)| !gone[*i]).map(|(_, p)| *p).collect();
        if let Some(Corners { points: corners, .. }) = corners(&points)? {
            let key = |p: &Vec3| [p.x, p.y, p.z].map(f64::to_bits);
            let corners: BTreeSet<[u64; 3]> = corners.iter().map(key).collect();
            let limited = self.carriers.iter().filter(|carrier| carrier.limited).filter_map(Carrier::round);
            let pieces = limited.filter_map(|round| Some((round, round.range?)));
            let ends: Vec<Vec3> =
                pieces.flat_map(|(round, (from, width))| [from, from + width].map(|t| round.point(t))).collect();
            for (i, p) in &order {
                gone[*i] |= !corners.contains(&key(p)) && ends.iter().all(|end| (*end - *p).length() > PLACE);
            }
        }
        self.live = (0..count).filter(|&i| !gone[i]).collect();
        Ok(())
    }

    /// Whether the way from one normal to a near one, along the shortest line, stays with the carriers of a facet that both
    /// belong to.
    pub fn is_free(&self, from: Vec3, to: Vec3, a: usize) -> bool {
        [0.25, 0.5, 0.75].iter().all(|part| {
            let Some(n) = (from * (1.0 - part) + to * *part).unit() else { return false };
            let reach = self.carriers[a].reach(n);
            self.live.iter().all(|&k| !self.carriers[k].holds(n) || reach - self.carriers[k].reach(n) > -TIE)
        })
    }
}

/// Where a pair ends: at a third carrier, or at the end of the part that one of the two has.
#[derive(Clone, Copy, Debug)]
pub(super) enum Stop {
    Other(usize),
    Limit(Limit),
}

/// Whether a whole ball, tube or curve holds every plane that another carrier holds. It may say no although it does.
fn covers(one: &Carrier, other: &Carrier) -> bool {
    match (&one.shape, &other.shape) {
        (Shape::Ball { centre, radius }, other) => in_ball(*centre, *radius, other),
        (Shape::Round(ring), Shape::Ball { centre, radius }) => {
            ring.is_circle() && (nearest(ring, *centre) - *centre).length() + radius <= ring.tube + ON
        }
        (Shape::Round(ring), Shape::Point(p)) => {
            let local = ring.frame.local(*p);
            let share = (local.x / ring.radii[0]).hypot(local.y / ring.radii[1]);
            let inside = local.z.abs() <= ring.tube + ON && (share - 1.0) * ring.largest() <= ON;
            inside || ring.is_circle() && (nearest(ring, *p) - *p).length() <= ring.tube + ON
        }
        (Shape::Round(ring), Shape::Round(round)) => {
            let local = ring.frame.local(round.frame.origin);
            let parallel = ring.frame.z.cross(round.frame.z).length() * round.largest() <= ON;
            let aside = local.x.hypot(local.y);
            if !(ring.is_circle() && round.is_circle()) {
                // The same ellipse a second time
                let turned = ring.frame.x.cross(round.frame.x).length() * round.largest() <= ON;
                let alike = [0, 1].iter().all(|&i| (ring.radii[i] - round.radii[i]).abs() <= ON);
                return parallel && turned && alike && round.tube == ring.tube && aside.hypot(local.z) <= ON;
            }
            let flat = parallel && {
                // Around the same axis, or beside it: how far out the farther side lies
                let out = (aside + round.radii[0] - ring.radii[0]).max(0.0);
                out.hypot(local.z) + round.tube <= ring.tube + ON
            };
            flat || in_ball(nearest(ring, round.frame.origin), ring.tube, &other.shape)
        }
        _ => false,
    }
}

/// What lies this little beside a ball or a curve, in millimetres, lies on it.
const ON: f64 = 1e-8;

fn in_ball(centre: Vec3, radius: f64, other: &Shape) -> bool {
    let farthest = match other {
        Shape::Point(p) => (*p - centre).length(),
        Shape::Ball { centre: own, radius } => (*own - centre).length() + radius,
        Shape::Round(round) => {
            let local = round.frame.local(centre);
            (local.x.hypot(local.y) + round.largest()).hypot(local.z) + round.tube
        }
    };
    farthest <= radius + ON
}

/// The nearest point of a circle.
fn nearest(ring: &Round, p: Vec3) -> Vec3 {
    let local = ring.frame.local(p);
    ring.point(local.y.atan2(local.x))
}

/// The angle between two normals.
pub(super) fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// The normal that a turn by an angle in a direction across it gives.
pub(super) fn turned(n: Vec3, way: Vec3, by: f64) -> Vec3 {
    let (sin, cos) = by.sin_cos();
    let next = n * cos + way * sin;
    next.unit().unwrap_or(n)
}

/// The difference of two angles, from -π to π.
pub(super) fn between(from: f64, to: f64) -> f64 {
    let d = (to - from) % (2.0 * PI);
    if d > PI {
        d - 2.0 * PI
    } else if d < -PI {
        d + 2.0 * PI
    } else {
        d
    }
}
