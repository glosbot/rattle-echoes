// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Whether every part is held. Parts that come very near to each other count as joined, and all parts of the car have to
//! hang together. The check for shared space cannot see a part that stands in the air.

use crate::check::in_parts;
use crate::kit::{Car, Stage};
use crate::solids::bounds;
use echoes_kernel::{Body, Error, Result, Vec3};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Parts that are nearer than this are joined, in millimetres. Between curved skins and in holes stays up to half a
/// millimetre of air.
pub const REACH: f64 = 0.6;
/// How many threads work.
const AT_ONCE: usize = 6;
/// So many triangles stay together in the smallest box.
const FEW: usize = 8;

/// Some parts that hang together, but not on the car.
#[derive(Clone, Debug)]
pub struct Loose {
    /// Their numbers in `Car::parts`.
    pub parts: Vec<usize>,
    /// Their names, each with its count.
    pub names: String,
    /// The box around them.
    pub place: (Vec3, Vec3),
}

impl std::fmt::Display for Loose {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (low, high) = self.place;
        let [x, y, z] = [(low.x, high.x), (low.y, high.y), (low.z, high.z)];
        write!(
            f,
            "LOOSE {} at x {:.0} to {:.0}, y {:.0} to {:.0}, z {:.0} to {:.0}",
            self.names, x.0, x.1, y.0, y.1, z.0, z.1
        )
    }
}

type Triangle = [Vec3; 3];

/// A box around some triangles of a body, with two smaller ones in it or, where it is the smallest, with the triangles.
struct Room {
    low: Vec3,
    high: Vec3,
    inside: Inside,
}

enum Inside {
    Rooms(u32, u32),
    /// From this place on in the order of the triangles, and so many.
    Triangles(u32, u32),
}

/// A body with its triangles in boxes. The last room is the one around all of them.
struct House<'a> {
    points: &'a [Vec3],
    triangles: Vec<[u32; 3]>,
    rooms: Vec<Room>,
}

impl<'a> House<'a> {
    fn new(body: &'a Body) -> Self {
        let triangles = body.mesh.triangles.clone();
        let rooms = Vec::with_capacity(4 * triangles.len() / FEW + 1);
        let mut house = House { points: &body.mesh.points, triangles, rooms };
        house.divide(0, house.triangles.len());
        house
    }

    fn triangle(&self, corners: [u32; 3]) -> Triangle {
        corners.map(|i| self.points[i as usize])
    }

    /// The triangles in one of the smallest rooms.
    fn some(&self, from: u32, count: u32) -> impl Iterator<Item = Triangle> + '_ {
        self.triangles[from as usize..(from + count) as usize].iter().map(|corners| self.triangle(*corners))
    }

    /// Adds the rooms for the triangles from one place in their order to another, and answers with the number of the
    /// outer room.
    fn divide(&mut self, from: usize, to: usize) -> u32 {
        let (mut low, mut high) = (Vec3::new(f64::MAX, f64::MAX, f64::MAX), Vec3::new(f64::MIN, f64::MIN, f64::MIN));
        for corner in self.triangles[from..to].as_flattened() {
            let p = self.points[*corner as usize];
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        }
        let inside = if to - from <= FEW {
            Inside::Triangles(from as u32, (to - from) as u32)
        } else {
            let size = high - low;
            let points = self.points;
            let along = |t: &[u32; 3]| {
                let sum = points[t[0] as usize] + points[t[1] as usize] + points[t[2] as usize];
                if size.x >= size.y && size.x >= size.z {
                    sum.x
                } else if size.y >= size.z {
                    sum.y
                } else {
                    sum.z
                }
            };
            let middle = (to - from) / 2;
            self.triangles[from..to].select_nth_unstable_by(middle, |a, b| along(a).total_cmp(&along(b)));
            let first = self.divide(from, from + middle);
            Inside::Rooms(first, self.divide(from + middle, to))
        };
        self.rooms.push(Room { low, high, inside });
        (self.rooms.len() - 1) as u32
    }
}

/// Whether two boxes are nearer than the reach. `by` is the way from the first body to the second.
fn close(one: (Vec3, Vec3), two: (Vec3, Vec3), by: Vec3) -> bool {
    let near = |a: f64, b: f64, c: f64, d: f64, by: f64| a - REACH <= d + by && c + by - REACH <= b;
    near(one.0.x, one.1.x, two.0.x, two.1.x, by.x)
        && near(one.0.y, one.1.y, two.0.y, two.1.y, by.y)
        && near(one.0.z, one.1.z, two.0.z, two.1.z, by.z)
}

/// Whether two bodies come nearer than the reach.
fn joined(one: &House, two: &House, by: Vec3) -> bool {
    let mut open = vec![(one.rooms.len() as u32 - 1, two.rooms.len() as u32 - 1)];
    while let Some((i, j)) = open.pop() {
        let (a, b) = (&one.rooms[i as usize], &two.rooms[j as usize]);
        if !close((a.low, a.high), (b.low, b.high), by) {
            continue;
        }
        match (&a.inside, &b.inside) {
            (Inside::Triangles(a, few), Inside::Triangles(b, more)) => {
                let others: Vec<Triangle> = two.some(*b, *more).map(|t| t.map(|p| p + by)).collect();
                if one.some(*a, *few).any(|a| others.iter().any(|b| near(&a, b))) {
                    return true;
                }
            }
            (Inside::Rooms(first, second), Inside::Triangles(..)) => open.extend([(*first, j), (*second, j)]),
            (Inside::Triangles(..), Inside::Rooms(first, second)) => open.extend([(i, *first), (i, *second)]),
            (Inside::Rooms(a, b), Inside::Rooms(c, d)) => open.extend([(*a, *c), (*a, *d), (*b, *c), (*b, *d)]),
        }
    }
    false
}

/// Whether two triangles come nearer than the reach: a corner of one to the face of the other, or two edges.
fn near(one: &Triangle, two: &Triangle) -> bool {
    let sides = |t: &Triangle| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
    one.iter().any(|p| above(*p, two))
        || two.iter().any(|p| above(*p, one))
        || sides(one).iter().any(|a| sides(two).iter().any(|b| between(*a, *b) <= REACH))
}

/// Whether a point lies over the inside of a triangle, nearer than the reach.
fn above(point: Vec3, [a, b, c]: &Triangle) -> bool {
    let Some(normal) = (*b - *a).cross(*c - *a).unit() else { return false };
    let within = |from: Vec3, to: Vec3| (to - from).cross(point - from).dot(normal) >= 0.0;
    (point - *a).dot(normal).abs() <= REACH && within(*a, *b) && within(*b, *c) && within(*c, *a)
}

/// The distance of two edges.
fn between((p, q): (Vec3, Vec3), (r, s): (Vec3, Vec3)) -> f64 {
    let (one, two, apart) = (q - p, s - r, p - r);
    let (a, b, e) = (one.dot(one).max(1e-12), one.dot(two), two.dot(two).max(1e-12));
    let (c, f) = (one.dot(apart), two.dot(apart));
    // Where the lines are nearest, then the nearest place on the second edge, and back to the first
    let wide = a * e - b * b;
    let u = if wide > 1e-9 * a * e { ((b * f - c * e) / wide).clamp(0.0, 1.0) } else { 0.0 };
    let v = ((b * u + f) / e).clamp(0.0, 1.0);
    let u = ((b * v - c) / a).clamp(0.0, 1.0);
    (apart + one * u - two * v).length()
}

/// Which parts hang together: each knows another one of its net, and the last one knows itself.
struct Nets(Vec<usize>);

impl Nets {
    fn top(&mut self, mut part: usize) -> usize {
        while self.0[part] != part {
            self.0[part] = self.0[self.0[part]];
            part = self.0[part];
        }
        part
    }
}

/// What does not hang on the largest net of parts, the largest first. The ground does not count.
pub fn loose(car: &Car) -> Result<Vec<Loose>> {
    let stopped = |_| Error::broken("a thread stopped");
    let bodies = in_parts(&car.bodies, |body| Ok(House::new(body)))?;
    let place = |i: usize| {
        let part = &car.parts[i];
        let whole = bodies[part.body].rooms.last();
        whole.map_or((Vec3::ZERO, Vec3::ZERO), |room| (room.low + part.at, room.high + part.at))
    };
    let mut order: Vec<usize> = (0..car.parts.len()).filter(|i| car.parts[*i].tag.stage != Stage::Ground).collect();
    order.sort_by(|a, b| place(*a).0.x.total_cmp(&place(*b).0.x));
    let nets = Mutex::new(Nets((0..car.parts.len()).collect()));
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(a) = order.get(i) else { break };
                    let here = place(*a);
                    for b in &order[i + 1..] {
                        let there = place(*b);
                        if there.0.x > here.1.x + REACH {
                            break;
                        }
                        if !close(here, there, Vec3::ZERO) {
                            continue;
                        }
                        // Two parts of one net need no look
                        let Ok(known) = nets.lock().map(|mut nets| nets.top(*a) == nets.top(*b)) else { return };
                        let (one, two) = (&car.parts[*a], &car.parts[*b]);
                        if known || !joined(&bodies[one.body], &bodies[two.body], two.at - one.at) {
                            continue;
                        }
                        if let Ok(mut nets) = nets.lock() {
                            let (a, b) = (nets.top(*a), nets.top(*b));
                            nets.0[a] = b;
                        }
                    }
                }
            });
        }
    });
    let mut nets = nets.into_inner().map_err(stopped)?;
    let mut found: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for part in order {
        found.entry(nets.top(part)).or_default().push(part);
    }
    let mut found: Vec<Vec<usize>> = found.into_values().collect();
    found.sort_by_key(|parts| std::cmp::Reverse(parts.len()));
    let named = |parts: Vec<usize>| {
        let mut names: BTreeMap<&str, usize> = BTreeMap::new();
        parts.iter().for_each(|part| *names.entry(car.parts[*part].tag.name).or_default() += 1);
        let names: Vec<String> = names.iter().map(|(name, count)| format!("{count} {name}")).collect();
        let corners: Vec<Vec3> = parts.iter().flat_map(|part| <[Vec3; 2]>::from(place(*part))).collect();
        Loose { names: names.join(", "), place: bounds(&corners), parts }
    };
    Ok(found.into_iter().skip(1).map(named).collect())
}
